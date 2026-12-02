//! The calendar loop, like weather's: network work runs in spawned
//! tasks that report over a channel, one per account at a time; the loop
//! waits on the bus, that channel and a 60 s wall-clock tick.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local, NaiveDate};
use spectra_calendar_core::model::{CalendarEvent, CalendarEvents, CalendarInfo};
use spectra_rt::sync::mpsc;

use crate::cache::CalFile;
use crate::config::{Account, Config};
use crate::dav::DavError;
use crate::http::Transport;
use crate::secret::{PasswordError, SecretStore};
use crate::shown::Shown;
use crate::sync::{Synced, Window};
use crate::writes::{CacheOp, PendingDelete};

mod event_loop;
mod holds;
mod info;
mod requests;
mod sync;
mod visible;
mod write;

pub use event_loop::run;

const TICK: Duration = Duration::from_secs(60);
const RETRY_FIRST_S: u64 = 30;
const RETRY_MAX_S: u64 = 300;

/// Unix seconds.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

pub struct Deps {
    pub transport: Transport,
    pub secrets: Arc<dyn SecretStore>,
    pub clock: Clock,
}

pub fn system_clock() -> Clock {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    })
}

/// Why a sync failed: kinds only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    Password(PasswordError),
    Dav(DavError),
}

impl Fail {
    pub fn kind(&self) -> &'static str {
        match self {
            Fail::Password(p) => p.kind(),
            Fail::Dav(d) => d.kind(),
        }
    }

    /// Worth retrying soon: the server was unreachable or had a hiccup.
    /// Refusals (401, 403, a missing password) wait for the next refresh, so
    /// a wrong password never hammers the server's brute-force protection.
    fn transient(&self) -> bool {
        match self {
            Fail::Dav(d) => d.offline() || matches!(d, DavError::Status(500..=599)),
            Fail::Password(_) => false,
        }
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fail::Password(p) => p.fmt(f),
            Fail::Dav(d) => d.fmt(f),
        }
    }
}

enum Msg {
    Synced(usize, Box<Result<Synced, Fail>>),
    Retry(usize),
    /// A write finished: `id` pairs the bus reply.
    Wrote {
        id: u64,
        req: String,
        r: Result<(Vec<CacheOp>, Option<String>), &'static str>,
    },
    /// A held delete's undo window is over.
    HoldDue(u64),
    /// A held (or left over) delete was sent.
    Deleted(PendingDelete, Result<(), &'static str>),
}

/// A delete waiting out its undo window.
struct Hold {
    key: u64,
    req: String,
    /// The instance the client deleted, for the undo reply.
    event: String,
    del: PendingDelete,
}

struct Acct {
    cfg: Account,
    home: Option<crate::dav::Home>,
    busy: bool,
    /// A sync was asked for (start, `spectra calendar sync`, a new window).
    want: bool,
    next_at: u64,
    failures: u32,
    waiting: bool,
    status: &'static str,
    error: Option<&'static str>,
    offline_since: Option<u64>,
    last_sync: Option<u64>,
}

impl Acct {
    fn new(cfg: Account) -> Self {
        Self {
            cfg,
            home: None,
            busy: false,
            want: true,
            next_at: 0,
            failures: 0,
            waiting: false,
            status: "never",
            error: None,
            offline_since: None,
            last_sync: None,
        }
    }

    fn next_delay(&mut self) -> Duration {
        let secs = (RETRY_FIRST_S << self.failures.min(4)).min(RETRY_MAX_S);
        self.failures += 1;
        self.waiting = true;
        Duration::from_secs(secs)
    }
}

fn today(now: u64) -> NaiveDate {
    DateTime::from_timestamp(now as i64, 0)
        .unwrap_or_default()
        .with_timezone(&Local)
        .date_naive()
}

struct Worker {
    cfg: Config,
    deps: Deps,
    dir: PathBuf,
    accts: Vec<Acct>,
    files: Vec<CalFile>,
    window: Window,
    all: Vec<CalendarEvent>,
    /// A host says a screen is shared (`host`).
    sharing: bool,
    tx: mpsc::UnboundedSender<Msg>,
    last_info: CalendarInfo,
    shown: Shown,
    last_events: CalendarEvents,
    holds: Vec<Hold>,
    next_key: u64,
    /// Deletes sent and not answered yet (also kept in pending.json).
    sending: Vec<PendingDelete>,
    last_flush_hold: bool,
}

#[cfg(test)]
mod tests;

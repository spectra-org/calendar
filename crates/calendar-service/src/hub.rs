//! The service's own bus (090, as music's 083): what the calendar loop
//! (`run`) hears and says. The socket server (`service`) turns client lines
//! into these and the answers back into lines; a host's privacy comes in as
//! `Sharing`. Broadcast, capacity 256 (as Spectra's bus).

use std::sync::Arc;

use spectra_calendar_core::model::{CalendarEvents, CalendarInfo, CalendarOp, CalendarReply};
use spectra_rt::sync::broadcast;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A host (Spectra) says a screen is shared (share hold or sharing
    /// mode): `[modes] sharing` applies.
    Sharing(bool),
    /// Configuration, accounts, sync status, privacy (never events).
    CalendarInfoChanged(Arc<CalendarInfo>),
    /// The accounts side's part of the state (106): accounts with their
    /// source, lock and sign-in, the running sign-in and test.
    AccountsChanged(Arc<crate::accounts::AccountsState>),
    /// Every known instance, privacy applied.
    CalendarEventsChanged(Arc<CalendarEvents>),
    /// Sync every account now.
    CalendarSync,
    CalendarShow {
        account: Option<String>,
        calendar: String,
        shown: bool,
    },
    /// A client asks; `id` pairs the reply.
    CalendarRequest {
        id: u64,
        req: String,
        op: Box<CalendarOp>,
    },
    CalendarReply {
        id: u64,
        reply: Arc<CalendarReply>,
    },
    /// Send held deletes now (stopping or reloading).
    Flush,
    /// Something is held (true) or nothing is any more (false).
    FlushHold(bool),
}

#[derive(Clone)]
pub struct Bus {
    tx: broadcast::Sender<Event>,
}

impl Bus {
    pub fn new() -> Bus {
        let (tx, _) = broadcast::channel(256);
        Bus { tx }
    }

    /// Publishing with no subscribers is not an error.
    pub fn publish(&self, event: Event) {
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }
}

impl Default for Bus {
    fn default() -> Self {
        Self::new()
    }
}

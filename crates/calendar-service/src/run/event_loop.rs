//! The loop: the bus, the jobs' reports and the tick.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use spectra_calendar_core::model::{CalendarEvents, CalendarInfo, CalendarWriteResult};
use spectra_rt::sync::broadcast::error::RecvError;
use spectra_rt::sync::mpsc;
use spectra_rt::time::MissedTickBehavior;

use super::{Acct, Deps, Fail, Msg, TICK, Worker, today};
use crate::cache;
use crate::config::Config;
use crate::hub::{Bus, Event};
use crate::shown::{self as cache_shown, Shown};
use crate::sync::Window;
use crate::writes::{self, CacheOp};

impl Worker {
    pub(super) fn on_msg(&mut self, msg: Msg, bus: &Bus) {
        let now = (self.deps.clock)();
        match msg {
            Msg::Retry(i) => self.accts[i].waiting = false,
            Msg::Wrote { id, req, r } => {
                let w = match r {
                    Ok((ops, new_id)) => {
                        self.apply_ops(ops);
                        CalendarWriteResult {
                            req,
                            ok: true,
                            id: new_id,
                            ..Default::default()
                        }
                    }
                    Err(e) => CalendarWriteResult {
                        req,
                        ok: false,
                        error: Some(e.into()),
                        ..Default::default()
                    },
                };
                // The views first, then the answer.
                self.publish(bus);
                Self::write_reply(bus, id, w);
            }
            Msg::HoldDue(key) => {
                if let Some(i) = self.holds.iter().position(|h| h.key == key) {
                    let h = self.holds.remove(i);
                    self.spawn_delete(h.del);
                    self.save_pending();
                }
            }
            Msg::Deleted(d, r) => {
                if let Some(i) = self.sending.iter().position(|x| *x == d) {
                    self.sending.remove(i);
                }
                self.save_pending();
                match r {
                    Ok(()) => self.apply_ops(vec![CacheOp::Remove {
                        account: d.account,
                        calendar: d.calendar,
                        href: d.href,
                    }]),
                    // The event shows again; the next sync tells the truth.
                    Err(_) => {
                        if let Some(a) = self.accts.iter_mut().find(|a| a.cfg.name == d.account) {
                            a.want = true;
                        }
                    }
                }
            }
            Msg::Synced(i, r) => match *r {
                Ok(s) => self.synced(i, s, now),
                Err(Fail::Password(p)) if p.locked() => self.keyring_locked(i),
                Err(e) => {
                    let refresh = u64::from(self.cfg.refresh_min) * 60;
                    let a = &mut self.accts[i];
                    a.busy = false;
                    if a.offline_since.is_none() {
                        eprintln!("calendar: {}: sync failed: {e}", a.cfg.name);
                    }
                    a.offline_since.get_or_insert(now);
                    a.status = if matches!(&e, Fail::Dav(d) if d.offline()) {
                        "offline"
                    } else {
                        "error"
                    };
                    a.error = Some(e.kind());
                    if e.transient() {
                        let d = a.next_delay();
                        self.retry_after(i, d);
                    } else {
                        a.failures = 0;
                        a.next_at = now + refresh;
                    }
                }
            },
        }
    }

    pub(super) fn on_tick(&mut self) {
        let w = Window::around(today((self.deps.clock)()));
        if w != self.window {
            self.window = w;
            self.expand();
            self.sync_all();
        }
    }
}

/// Subscribes synchronously, so no event is missed once the future is created.
pub fn run(
    bus: Bus,
    cfg: Config,
    deps: Deps,
    dir: PathBuf,
) -> impl Future<Output = anyhow::Result<()>> {
    let mut rx = bus.subscribe();
    async move {
        let (tx, mut jobs) = mpsc::unbounded_channel();
        let window = Window::around(today((deps.clock)()));
        let files = if cfg.enable {
            let names: Vec<&str> = cfg.accounts.iter().map(|a| a.name.as_str()).collect();
            cache::load_all(&dir)
                .into_iter()
                .filter(|f| names.contains(&f.account.as_str()))
                .collect()
        } else {
            Vec::new()
        };
        let synced = if cfg.enable {
            cache::load_synced(&dir)
        } else {
            BTreeMap::new()
        };
        let shown = if cfg.enable {
            cache_shown::load(&dir)
        } else {
            Shown::default()
        };
        let accts = cfg
            .accounts
            .iter()
            .cloned()
            .map(|c| {
                let last = synced.get(&c.name).copied();
                let mut a = Acct::new(c);
                a.last_sync = last;
                a
            })
            .collect();
        let mut w = Worker {
            cfg,
            deps,
            dir,
            accts,
            files,
            window,
            all: Vec::new(),
            sharing: false,
            tx,
            last_info: CalendarInfo::default(),
            last_events: CalendarEvents::default(),
            shown,
            holds: Vec::new(),
            next_key: 0,
            sending: Vec::new(),
            last_flush_hold: false,
        };
        // Before any network: the cache shows at once.
        w.expand();
        w.last_info = w.info();
        w.last_events = w.events();
        bus.publish(Event::CalendarInfoChanged(Arc::new(w.last_info.clone())));
        bus.publish(Event::CalendarEventsChanged(Arc::new(
            w.last_events.clone(),
        )));
        // Deletes held when the daemon last stopped go out now.
        if w.cfg.enable {
            let left = writes::load_pending(&w.dir);
            if !left.is_empty() {
                eprintln!(
                    "calendar: sending {} delete(s) held at the last stop",
                    left.len()
                );
            }
            for d in left {
                w.spawn_delete(d);
            }
            w.save_pending();
        }
        let mut tick = spectra_rt::time::interval(TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            w.step();
            w.publish(&bus);
            spectra_rt::select! {
                ev = rx.recv() => match ev {
                    Ok(Event::Sharing(b)) => w.sharing = b,
                    Ok(Event::CalendarSync) => w.sync_all(),
                    Ok(Event::CalendarShow { account, calendar, shown }) => {
                        w.show(account.as_deref(), &calendar, shown);
                    }
                    Ok(Event::CalendarRequest { id, req, op }) => w.on_request(&bus, id, req, *op),
                    Ok(Event::Flush) => {
                        w.flush();
                        // Nothing held: say so at once (the daemon waits for it).
                        if w.holds.is_empty() && w.sending.is_empty() {
                            bus.publish(Event::FlushHold(false));
                        }
                    }
                    Ok(_) => continue,
                    Err(RecvError::Lagged(n)) => eprintln!("calendar: bus lagged, skipped {n} events"),
                    Err(RecvError::Closed) => return Ok(()),
                },
                Some(msg) = jobs.recv() => w.on_msg(msg, &bus),
                _ = tick.tick() => w.on_tick(),
            }
        }
    }
}

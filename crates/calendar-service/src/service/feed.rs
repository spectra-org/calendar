//! The bus's state into watches the clients read (090): the state (the
//! calendar loop's with the accounts side's part, 106), the events, and
//! whether deletes are held.

use std::sync::Arc;

use spectra_calendar_core::model::{CalendarEvents, CalendarInfo};
use spectra_rt::sync::broadcast::error::RecvError;
use spectra_rt::sync::watch as wch;

use crate::accounts::{AccountsState, compose};
use crate::hub::{Bus, Event};

pub type Feed = (
    wch::Receiver<CalendarInfo>,
    wch::Receiver<Arc<CalendarEvents>>,
    wch::Receiver<bool>,
);

/// Only a change reaches the clients.
fn put(tx: &wch::Sender<CalendarInfo>, i: CalendarInfo) {
    tx.send_if_modified(|old| {
        let changed = *old != i;
        if changed {
            *old = i;
        }
        changed
    });
}

pub fn feed(bus: &Bus) -> Feed {
    let mut rx = bus.subscribe();
    let (info_tx, info) = wch::channel(CalendarInfo::default());
    let (ev_tx, events) = wch::channel(Arc::new(CalendarEvents::default()));
    let (hold_tx, hold) = wch::channel(false);
    spectra_rt::spawn(async move {
        let mut loop_info = CalendarInfo::default();
        let mut acc = Arc::new(AccountsState::default());
        loop {
            match rx.recv().await {
                Ok(Event::CalendarInfoChanged(i)) => {
                    loop_info = (*i).clone();
                    put(&info_tx, compose(&loop_info, &acc));
                }
                Ok(Event::AccountsChanged(a)) => {
                    acc = a;
                    put(&info_tx, compose(&loop_info, &acc));
                }
                Ok(Event::CalendarEventsChanged(e)) => {
                    ev_tx.send_replace(e);
                }
                Ok(Event::FlushHold(b)) => {
                    hold_tx.send_replace(b);
                }
                Ok(_) => {}
                Err(RecvError::Lagged(n)) => eprintln!("calendar: feed lagged, skipped {n}"),
                Err(RecvError::Closed) => return,
            }
        }
    });
    (info, events, hold)
}

//! Writes and parses (069): asked on the bus, answered to the asker alone,
//! later, so the client's other messages go on meanwhile.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use spectra_calendar_core::model::{CalendarOp, CalendarReply, CalendarWriteResult};
use spectra_calendar_core::protocol::ServerMsg;
use spectra_rt::sync::broadcast::error::RecvError;
use spectra_rt::sync::mpsc::UnboundedSender;

use crate::hub::{Bus, Event};

static IDS: AtomicU64 = AtomicU64::new(1);

/// How long a write may take: the password, a PUT (30 s at most) and, for a
/// move, a DELETE.
pub const WAIT: Duration = Duration::from_secs(75);

/// Asks the calendar loop and waits for its answer (`WAIT` at most).
pub async fn ask(bus: &Bus, req: String, op: CalendarOp) -> ServerMsg {
    let id = IDS.fetch_add(1, Ordering::Relaxed);
    let parse = matches!(op, CalendarOp::Parse { .. });
    let mut rx = bus.subscribe();
    bus.publish(Event::CalendarRequest {
        id,
        req: req.clone(),
        op: Box::new(op),
    });
    let wait = async {
        loop {
            match rx.recv().await {
                Ok(Event::CalendarReply { id: got, reply }) if got == id => return Some(reply),
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return None,
            }
        }
    };
    match spectra_rt::time::timeout(WAIT, wait).await {
        Ok(Some(r)) => match (*r).clone() {
            CalendarReply::Write(w) => ServerMsg::CalendarWrite(w),
            CalendarReply::Parsed(p) => ServerMsg::CalendarParsed(p),
        },
        _ if parse => ServerMsg::Error {
            message: "calendar: no answer".into(),
        },
        _ => ServerMsg::CalendarWrite(CalendarWriteResult {
            req,
            ok: false,
            error: Some("server".into()),
            ..Default::default()
        }),
    }
}

/// `ask` in its own task; the answer goes to `out`.
pub fn later(bus: &Bus, out: &UnboundedSender<ServerMsg>, req: String, op: CalendarOp) {
    let (bus, out) = (bus.clone(), out.clone());
    spectra_rt::spawn(async move {
        let _ = out.send(ask(&bus, req, op).await);
    });
}

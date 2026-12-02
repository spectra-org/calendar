//! The service's clients (090): the shell, the Spectra daemon, the CLI.
//! Each gets `hello` and the state, then every state change. A client that
//! asked for a range gets its events and a push whenever that range's
//! result changes (as the daemon did, 067); writes and parses are answered
//! to the asker alone. A host's `host` and `quit` go to the service loop.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use spectra_calendar_core::model::{CalendarEvents, CalendarInfo, CalendarOp, CalendarRange};
use spectra_calendar_core::protocol::{ClientMsg, ServerMsg, line};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
use spectra_rt::net::{UnixListener, UnixStream};
use spectra_rt::sync::mpsc::{self, UnboundedSender};
use spectra_rt::sync::watch;

use super::ask;
use crate::hub::{Bus, Event};

/// For the service loop.
pub enum Control {
    Host(bool),
    Quit,
    /// accounts.json was written by the service (106): reload now.
    Accounts,
}

pub struct Ctx {
    pub bus: Bus,
    pub info: watch::Receiver<CalendarInfo>,
    pub events: watch::Receiver<Arc<CalendarEvents>>,
    pub bye: watch::Receiver<bool>,
    pub control: UnboundedSender<Control>,
    /// The accounts side (106): the `account_*` requests go there.
    pub accounts: crate::accounts::Handle,
    pub hello: String,
    pub clients: AtomicUsize,
    /// The service stops: new clients are closed at once, without `hello`
    /// or `bye` (a `bye` is only for those there when it was quit, so a
    /// client coming late still starts a new service).
    pub closing: AtomicBool,
}

/// Accepts clients until the task is aborted.
pub async fn serve(listener: UnixListener, ctx: Arc<Ctx>) {
    let mut conns = spectra_rt::JoinSet::new();
    loop {
        spectra_rt::select! {
            a = listener.accept() => match a {
                Ok((s, _)) => { conns.spawn(client(s, ctx.clone())); },
                Err(_) => spectra_rt::time::sleep(Duration::from_millis(100)).await,
            },
            Some(_) = conns.join_next() => {},
        }
    }
}

fn state(i: &CalendarInfo) -> String {
    line(&ServerMsg::State {
        calendar: Box::new(i.clone()),
    })
}

/// One line from the client: handled here, or an answer for the writer.
fn on_line(l: &str, ctx: &Ctx, out: &UnboundedSender<ServerMsg>) {
    let m = match serde_json::from_str::<ClientMsg>(l) {
        Ok(m) => m,
        Err(_) => {
            eprintln!("calendar: a client sent a line it should not");
            return;
        }
    };
    let bus = &ctx.bus;
    match m {
        ClientMsg::Hello { client } => eprintln!("calendar: client {client:?}"),
        ClientMsg::Host { sharing } => {
            let _ = ctx.control.send(Control::Host(sharing));
        }
        ClientMsg::Quit => {
            let _ = ctx.control.send(Control::Quit);
        }
        ClientMsg::Calendar { from, to } => {
            // Checked here; the writer fills in the events as they are now.
            let _ = out.send(match crate::cut(&CalendarEvents::default(), &from, &to) {
                Ok(r) => ServerMsg::Calendar(r),
                Err(message) => ServerMsg::Error { message },
            });
        }
        ClientMsg::CalendarSync => bus.publish(Event::CalendarSync),
        ClientMsg::CalendarShow {
            account,
            calendar,
            shown,
        } => bus.publish(Event::CalendarShow {
            account,
            calendar,
            shown,
        }),
        ClientMsg::CalendarCreate {
            req,
            account,
            calendar,
            event,
        } => ask::later(
            bus,
            out,
            req,
            CalendarOp::Create {
                account,
                calendar,
                event,
            },
        ),
        ClientMsg::CalendarUpdate {
            req,
            id,
            event,
            force,
        } => ask::later(bus, out, req, CalendarOp::Update { id, event, force }),
        ClientMsg::CalendarDelete { req, id, series } => {
            ask::later(bus, out, req, CalendarOp::Delete { id, series })
        }
        ClientMsg::CalendarUndo { req } => ask::later(bus, out, req, CalendarOp::Undo),
        ClientMsg::CalendarParse { req, text } => {
            ask::later(bus, out, req, CalendarOp::Parse { text })
        }
        // The accounts page (106): answered by the accounts side.
        msg @ (ClientMsg::AccountAdd { .. }
        | ClientMsg::AccountTest { .. }
        | ClientMsg::AccountLogin { .. }
        | ClientMsg::AccountAnswer { .. }
        | ClientMsg::AccountCancel { .. }
        | ClientMsg::AccountLogout { .. }
        | ClientMsg::AccountRemove { .. }) => ctx.accounts.send(crate::accounts::Msg::Request {
            msg,
            out: out.clone(),
        }),
        // Answered at once from the published events (103).
        ClientMsg::CalendarSearch { req, text, limit } => {
            let private = ctx.info.borrow().private.clone();
            let ev = ctx.events.borrow().clone();
            let found = crate::view::search::search(&ev, &private, req, text, limit);
            let _ = out.send(ServerMsg::CalendarFound(found));
        }
    }
}

async fn client(s: UnixStream, ctx: Arc<Ctx>) {
    if ctx.closing.load(Ordering::Relaxed) {
        return;
    }
    ctx.clients.fetch_add(1, Ordering::Relaxed);
    let mut lines = BufReader::new(s.clone()).lines();
    let mut w = s;
    let mut st = ctx.info.clone();
    let mut ev = ctx.events.clone();
    ev.mark_unchanged();
    let mut bye = ctx.bye.clone();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<ServerMsg>();
    // The range this client last asked for, and what it was sent (067).
    let mut sent: Option<CalendarRange> = None;
    let first = format!("{}{}", ctx.hello, state(&st.borrow_and_update()));
    if w.write_all(first.as_bytes()).await.is_ok() {
        loop {
            let out = spectra_rt::select! {
                l = lines.next_line() => match l {
                    Ok(Some(l)) => {
                        if !l.trim().is_empty() {
                            on_line(&l, &ctx, &out_tx);
                        }
                        continue;
                    }
                    _ => break,
                },
                c = st.changed() => match c {
                    Ok(()) => state(&st.borrow_and_update()),
                    Err(_) => break,
                },
                c = ev.changed() => {
                    if c.is_err() { break; }
                    let all = ev.borrow_and_update().clone();
                    // Only when the asked range's result changed (067).
                    let Some(asked) = &sent else { continue };
                    match crate::cut(&all, &asked.from, &asked.to) {
                        Ok(r) if sent.as_ref() != Some(&r) => {
                            sent = Some(r.clone());
                            line(&ServerMsg::Calendar(r))
                        }
                        _ => continue,
                    }
                },
                m = out_rx.recv() => match m {
                    // With the events as they are now, so it can't land
                    // after (and undo) a newer push.
                    Some(ServerMsg::Calendar(asked)) => {
                        let all = ev.borrow_and_update().clone();
                        let r = crate::cut(&all, &asked.from, &asked.to).unwrap_or(asked);
                        sent = Some(r.clone());
                        line(&ServerMsg::Calendar(r))
                    }
                    Some(m) => line(&m),
                    None => continue,
                },
                b = bye.changed() => match b {
                    Ok(()) if *bye.borrow() => line(&ServerMsg::Bye),
                    _ => continue,
                },
            };
            if w.write_all(out.as_bytes()).await.is_err() {
                break;
            }
        }
    }
    ctx.clients.fetch_sub(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests;

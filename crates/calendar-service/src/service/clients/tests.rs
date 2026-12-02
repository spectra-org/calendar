//! The client side of the socket (090; these were the daemon's server tests
//! of 067 and 069): a range and its push, errors, sync and show reach the
//! loop, writes and parses answer the asker alone and never hold each other
//! up. The calendar loop is played here.

use std::sync::Arc;
use std::time::Duration;

use spectra_calendar_core::model::{
    CalendarEvent, CalendarEvents, CalendarOp, CalendarParsed, CalendarReply, CalendarWriteResult,
};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines, NextLine};
use spectra_rt::net::{UnixListener, UnixStream};
use spectra_rt::sync::{broadcast, mpsc, watch};
use spectra_rt::time::timeout;

use super::{Ctx, serve};
use crate::hub::{Bus, Event};

type Reader = Lines<BufReader<UnixStream>>;

async fn start() -> (tempfile::TempDir, std::path::PathBuf, Bus) {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("c.sock");
    let bus = Bus::new();
    let (info, events, _hold) = crate::service::feed(&bus);
    let (_bye_tx, bye) = watch::channel(false);
    let (control, _rx) = mpsc::unbounded_channel();
    let ctx = Arc::new(Ctx {
        bus: bus.clone(),
        info,
        events,
        bye,
        control,
        accounts: crate::accounts::Handle {
            tx: mpsc::unbounded_channel().0,
        },
        hello: "{\"type\":\"hello\",\"version\":1,\"pid\":1,\"build\":\"\"}\n".into(),
        clients: Default::default(),
        closing: Default::default(),
    });
    // Leaked on purpose: they live as long as the test.
    std::mem::forget((_bye_tx, _rx));
    spectra_rt::spawn(serve(UnixListener::bind(&p).unwrap(), ctx));
    (d, p, bus)
}

async fn connect(p: &std::path::Path) -> (Reader, UnixStream) {
    let s = UnixStream::connect(p).await.unwrap();
    (BufReader::new(s.clone()).lines(), s)
}

async fn next(r: &mut Reader) -> String {
    timeout(Duration::from_secs(2), r.next_line())
        .await
        .expect("timeout")
        .unwrap()
        .expect("eof")
}

async fn expect_event(sub: &mut broadcast::Receiver<Event>, want: Event) {
    loop {
        let ev = timeout(Duration::from_secs(2), sub.recv())
            .await
            .unwrap()
            .unwrap();
        if ev == want {
            return;
        }
    }
}

fn cal_event(id: &str, title: &str, start_ts: i64) -> CalendarEvent {
    CalendarEvent {
        id: id.into(),
        account: "cloud".into(),
        calendar: "personal".into(),
        start: "2026-11-20T14:00:00+01:00".into(),
        end: "2026-11-20T15:00:00+01:00".into(),
        title: title.into(),
        color: "blue".into(),
        start_ts,
        end_ts: start_ts + 3600,
        ..Default::default()
    }
}

fn cal_events(v: Vec<CalendarEvent>) -> Event {
    Event::CalendarEventsChanged(Arc::new(CalendarEvents {
        events: v,
        hidden: false,
    }))
}

#[spectra_rt::test]
async fn calendar_range_request_and_push() {
    let (_d, p, bus) = start().await;
    let (mut r, mut w) = connect(&p).await;
    assert!(next(&mut r).await.starts_with(r#"{"type":"hello""#));
    assert!(next(&mut r).await.starts_with(r#"{"type":"state""#));
    // 2026-11-20 12:00 UTC is on the 20th in every zone from -11 to +11.
    let noon = 1_795_176_000;
    bus.publish(cal_events(vec![cal_event("a", "Fake", noon)]));
    spectra_rt::time::sleep(Duration::from_millis(50)).await;
    w.write_all(b"{\"type\":\"calendar\",\"from\":\"2026-11-20\",\"to\":\"2026-11-21\"}\n")
        .await
        .unwrap();
    let got = next(&mut r).await;
    assert!(
        got.starts_with(r#"{"type":"calendar","from":"2026-11-20","to":"2026-11-21","hidden":false,"events":[{"id":"a","account":"cloud""#),
        "{got}"
    );
    assert!(!got.contains("start_ts"));
    // Outside the asked range: no push.
    bus.publish(cal_events(vec![
        cal_event("a", "Fake", noon),
        cal_event("b", "Later", noon + 10 * 86400),
    ]));
    // Inside it: pushed.
    bus.publish(cal_events(vec![
        cal_event("a", "Fake renamed", noon),
        cal_event("b", "Later", noon + 10 * 86400),
    ]));
    let got = next(&mut r).await;
    assert!(
        got.contains("Fake renamed") && !got.contains("Later"),
        "{got}"
    );
    // A bad range is an error, the connection stays.
    w.write_all(b"{\"type\":\"calendar\",\"from\":\"2026-11-21\",\"to\":\"2026-11-20\"}\n")
        .await
        .unwrap();
    assert!(
        next(&mut r)
            .await
            .starts_with(r#"{"type":"error","message":"calendar: "#)
    );
    let mut sub = bus.subscribe();
    w.write_all(b"{\"type\":\"calendar_sync\"}\n")
        .await
        .unwrap();
    expect_event(&mut sub, Event::CalendarSync).await;
    w.write_all(b"{\"type\":\"calendar_show\",\"calendar\":\"work\",\"shown\":false}\n")
        .await
        .unwrap();
    expect_event(
        &mut sub,
        Event::CalendarShow {
            account: None,
            calendar: "work".into(),
            shown: false,
        },
    )
    .await;
}

/// Plays the calendar loop: a delete answers after 300 ms, parse at once.
fn fake_loop(bus: &Bus) {
    let mut rx = bus.subscribe();
    let b = bus.clone();
    spectra_rt::spawn(async move {
        while let Ok(e) = rx.recv().await {
            let Event::CalendarRequest { id, req, op } = e else {
                continue;
            };
            let b = b.clone();
            spectra_rt::spawn(async move {
                let reply = match *op {
                    CalendarOp::Parse { text } => CalendarReply::Parsed(CalendarParsed {
                        req,
                        title: text,
                        ..Default::default()
                    }),
                    CalendarOp::Delete { id: ev, series } => {
                        spectra_rt::time::sleep(Duration::from_millis(300)).await;
                        CalendarReply::Write(CalendarWriteResult {
                            req,
                            ok: !series,
                            id: Some(ev),
                            undo_until: Some(7),
                            ..Default::default()
                        })
                    }
                    _ => CalendarReply::Write(CalendarWriteResult {
                        req,
                        ok: false,
                        error: Some("disabled".into()),
                        ..Default::default()
                    }),
                };
                b.publish(Event::CalendarReply {
                    id,
                    reply: Arc::new(reply),
                });
            });
        }
    });
}

#[spectra_rt::test]
async fn calendar_requests_reply_to_the_asker_only() {
    let (_d, p, bus) = start().await;
    fake_loop(&bus);
    let (mut r, mut w) = connect(&p).await;
    let (mut other, _ow) = connect(&p).await;
    for _ in 0..2 {
        next(&mut r).await;
        next(&mut other).await;
    }
    w.write_all(b"{\"type\":\"calendar_delete\",\"req\":\"d1\",\"id\":\"x\"}\n{\"type\":\"calendar_parse\",\"req\":\"p1\",\"text\":\"Lunch\"}\n")
        .await
        .unwrap();
    // The slow delete does not hold up the parse.
    let first: serde_json::Value = serde_json::from_str(&next(&mut r).await).unwrap();
    assert_eq!(first["type"], "calendar_parsed");
    assert_eq!(first["req"], "p1");
    assert_eq!(first["title"], "Lunch");
    assert_eq!(
        next(&mut r).await,
        r#"{"type":"calendar_write","req":"d1","ok":true,"error":null,"id":"x","undo_until":7}"#
    );
    w.write_all(b"{\"type\":\"calendar_undo\",\"req\":\"d1\"}\n")
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(&next(&mut r).await).unwrap();
    assert_eq!(v["error"], "disabled");
    // Nothing reached the other client.
    assert!(
        timeout(Duration::from_millis(200), other.next_line())
            .await
            .is_err()
    );
}

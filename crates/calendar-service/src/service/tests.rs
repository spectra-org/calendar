//! The service over its socket (090), against the fake CalDAV server: the
//! state, a range and its push, the host's privacy, a parse, held deletes
//! on quit, `bye`, a search (103).

use std::sync::Arc;
use std::time::Duration;

use spectra_calendar_core::config::Source;
use spectra_calendar_core::model::{CalendarFound, CalendarInfo};
use spectra_calendar_core::protocol::{ClientMsg, ServerMsg, line};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines, NextLine};
use spectra_rt::net::UnixStream;

use super::{Opts, serve};
use crate::dav::fake::*;
use crate::secret::FakeStore;

// 2026-11-20 12:00 UTC.
const T0: u64 = 1_795_176_000;

struct Client {
    lines: Lines<BufReader<UnixStream>>,
    w: UnixStream,
}

impl Client {
    async fn connect(sock: &std::path::Path) -> Client {
        for _ in 0..100 {
            if let Ok(s) = UnixStream::connect(sock).await {
                return Client {
                    lines: BufReader::new(s.clone()).lines(),
                    w: s,
                };
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("no service on {}", sock.display());
    }

    async fn send(&mut self, m: &ClientMsg) {
        self.w.write_all(line(m).as_bytes()).await.unwrap();
    }

    /// The next message that `want` takes (10 s at most).
    async fn until<T>(&mut self, mut want: impl FnMut(ServerMsg) -> Option<T>) -> T {
        let wait = async {
            loop {
                let l = self.lines.next_line().await.unwrap().expect("closed");
                if let Some(t) = want(serde_json::from_str(&l).unwrap()) {
                    return t;
                }
            }
        };
        spectra_rt::time::timeout(Duration::from_secs(10), wait)
            .await
            .expect("no such message")
    }

    async fn state(&mut self, want: impl Fn(&CalendarInfo) -> bool) -> CalendarInfo {
        self.until(|m| match m {
            ServerMsg::State { calendar } if want(&calendar) => Some(*calendar),
            _ => None,
        })
        .await
    }
}

fn server() -> Arc<Server> {
    let s = nextcloud();
    s.route(
        "REPORT",
        "/remote.php/dav/calendars/me/personal/",
        207,
        &report(&[(
            "/remote.php/dav/calendars/me/personal/u1.ics",
            "\"e1\"",
            &event("u1", "20261120T130000Z", "20261120T140000Z", "Fake dentist"),
        )]),
    );
    s
}

#[spectra_rt::test]
async fn serves_ranges_privacy_parse_and_quit() {
    let t = tempfile::tempdir().unwrap();
    let sock = t.path().join("s-calendar");
    let conf = t.path().join("calendar.toml");
    std::fs::write(
        &conf,
        format!("[[accounts]]\nname = \"cloud\"\nurl = \"{BASE}\"\nusername = \"me\"\n"),
    )
    .unwrap();
    let store = FakeStore::default();
    store
        .items
        .lock()
        .unwrap()
        .insert("cloud".into(), "fake-pw".into());
    let secrets: Arc<dyn crate::SecretStore> = Arc::new(store);
    let dav = server();
    let src = Source::App(conf.clone());
    let service = serve(Opts {
        socket: sock.clone(),
        deps: Box::new(move || crate::Deps {
            transport: dav.transport(),
            secrets: secrets.clone(),
            clock: Arc::new(|| T0),
        }),
        source: Box::new(move || src.clone()),
        dir: t.path().join("state"),
        shutdown: Box::pin(std::future::pending()),
    });
    // The service runs beside the client (its shutdown is not Send).
    let (served, ()) = spectra_rt::future::zip(service, client(&sock)).await;
    served.unwrap();
    assert!(!sock.exists(), "socket removed");
}

async fn client(sock: &std::path::Path) {
    let mut c = Client::connect(sock).await;
    c.until(|m| matches!(m, ServerMsg::Hello { version: 1, .. }).then_some(()))
        .await;
    let info = c
        .state(|i| i.accounts.first().is_some_and(|a| a.status == "ok"))
        .await;
    assert!(info.enable, "calendar.toml: on by default");
    // Monitors are the host's to fill in.
    assert!(info.widget.monitors.is_empty() && info.widget.follow_targets.is_empty());

    c.send(&ClientMsg::Calendar {
        from: "2026-11-16".into(),
        to: "2026-11-23".into(),
    })
    .await;
    let r = c
        .until(|m| match m {
            ServerMsg::Calendar(r) if !r.events.is_empty() => Some(r),
            _ => None,
        })
        .await;
    assert_eq!(r.events[0].title, "Fake dentist");
    let f = search(&mut c, "s1", "DENTIST").await;
    assert_eq!((f.req.as_str(), f.hidden), ("s1", false));
    assert_eq!(f.events.len(), 1);
    assert_eq!(f.events[0].title, "Fake dentist");
    assert!(search(&mut c, "s2", "lunch").await.events.is_empty());

    // A host shares a screen: busy, and the range is pushed without text.
    c.send(&ClientMsg::Host { sharing: true }).await;
    // The state and the push come in either order.
    let (mut busy, mut pushed) = (false, false);
    c.until(|m| {
        match m {
            ServerMsg::State { calendar } if calendar.private == "busy" => busy = true,
            ServerMsg::Calendar(r) => {
                assert!(r.events.iter().all(|e| e.title.is_empty()));
                pushed = true;
            }
            _ => {}
        }
        (busy && pushed).then_some(())
    })
    .await;
    // No search while sharing (103).
    let f = search(&mut c, "s3", "dentist").await;
    assert!(f.hidden && f.events.is_empty());
    c.send(&ClientMsg::Host { sharing: false }).await;
    c.state(|i| i.private == "none").await;

    c.send(&ClientMsg::CalendarParse {
        req: "r1".into(),
        text: "Lunch tomorrow 13:00".into(),
    })
    .await;
    let p = c
        .until(|m| match m {
            ServerMsg::CalendarParsed(p) => Some(p),
            _ => None,
        })
        .await;
    assert_eq!((p.req.as_str(), p.title.as_str()), ("r1", "Lunch"));

    c.send(&ClientMsg::Calendar {
        from: "2026-11-20".into(),
        to: "2026-11-01".into(),
    })
    .await;
    c.until(|m| match m {
        ServerMsg::Error { message } => message.starts_with("calendar: ").then_some(()),
        _ => None,
    })
    .await;

    c.send(&ClientMsg::Quit).await;
    c.until(|m| (m == ServerMsg::Bye).then_some(())).await;
    late_client_gets_no_bye(sock).await;
}

/// Asks `calendar_search` and waits for its answer (103).
async fn search(c: &mut Client, req: &str, text: &str) -> CalendarFound {
    c.send(&ClientMsg::CalendarSearch {
        req: req.into(),
        text: text.into(),
        limit: None,
    })
    .await;
    c.until(|m| match m {
        ServerMsg::CalendarFound(f) if f.req == req => Some(f),
        _ => None,
    })
    .await
}

/// A client that comes while the service stops (spectra-org/shell/tools/dev's new daemon
/// right after `quit`, 2026-11-22) is not told `bye`: that is for the ones
/// there when it was quit, and would keep it from starting a new service.
async fn late_client_gets_no_bye(sock: &std::path::Path) {
    let Ok(s) = UnixStream::connect(sock).await else {
        panic!("the test wants the window while the service stops");
    };
    let mut lines = BufReader::new(s).lines();
    let read = async {
        while let Ok(Some(l)) = lines.next_line().await {
            assert_ne!(
                serde_json::from_str::<ServerMsg>(&l).ok(),
                Some(ServerMsg::Bye),
                "a late client got bye"
            );
        }
    };
    spectra_rt::time::timeout(Duration::from_secs(5), read)
        .await
        .expect("closed");
}

#[spectra_rt::test]
async fn a_second_service_leaves_the_first() {
    let t = tempfile::tempdir().unwrap();
    let sock = t.path().join("s-calendar");
    let first = super::claim(&sock).await.unwrap();
    assert!(first.is_some());
    let opts = Opts {
        socket: sock.clone(),
        deps: Box::new(|| crate::Deps {
            transport: nextcloud().transport(),
            secrets: Arc::new(FakeStore::default()),
            clock: Arc::new(|| T0),
        }),
        source: Box::new(|| Source::Default),
        dir: t.path().join("state"),
        shutdown: Box::pin(std::future::pending()),
    };
    // Returns at once: one is there.
    spectra_rt::time::timeout(Duration::from_secs(5), serve(opts))
        .await
        .expect("returned")
        .unwrap();
}

mod accounts;
mod auto_shared;
mod shared;

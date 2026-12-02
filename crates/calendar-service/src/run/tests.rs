//! The module loop against the fake CalDAV server.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::hub::{Bus, Event};
use spectra_calendar_core::model::{CalendarEvents, CalendarInfo};
use spectra_rt::sync::broadcast;

use crate::cache::{self, CalFile};
use crate::dav::Item;
use crate::dav::fake::*;
use crate::secret::FakeStore;
use crate::sync::Window;
use crate::{Config, Deps, run};

// 2026-11-20 12:00 UTC.
const T0: u64 = 1_795_176_000;

fn cfg(extra: &str) -> Config {
    let c: Config = toml::from_str(&format!(
        "enable = true\n[[accounts]]\nname = \"cloud\"\nurl = \"{BASE}\"\nusername = \"me\"\n{extra}"
    ))
    .unwrap();
    c.validate().unwrap();
    c
}

struct Rig {
    bus: Bus,
    rx: broadcast::Receiver<Event>,
    server: Arc<Server>,
    clock: Arc<AtomicU64>,
    dir: tempfile::TempDir,
    /// The last info and events seen by any wait, so a wait for one never
    /// misses what an earlier wait read past.
    seen_info: Option<CalendarInfo>,
    seen_events: Option<CalendarEvents>,
    seen_hold: Option<bool>,
}

fn rig(server: Arc<Server>, password: Option<&str>) -> (Rig, Deps) {
    let store = FakeStore::default();
    if let Some(p) = password {
        store.items.lock().unwrap().insert("cloud".into(), p.into());
    }
    let clock = Arc::new(AtomicU64::new(T0));
    let c = clock.clone();
    let deps = Deps {
        transport: server.transport(),
        secrets: Arc::new(store),
        clock: Arc::new(move || c.load(Ordering::SeqCst)),
    };
    let bus = Bus::new();
    let rx = bus.subscribe();
    (
        Rig {
            bus,
            rx,
            server,
            clock,
            dir: tempfile::tempdir().unwrap(),
            seen_info: None,
            seen_events: None,
            seen_hold: None,
        },
        deps,
    )
}

impl Rig {
    fn start(&self, cfg: Config, deps: Deps) {
        spectra_rt::spawn(run(
            self.bus.clone(),
            cfg,
            deps,
            self.dir.path().to_path_buf(),
        ));
    }

    async fn next(&mut self) -> Option<Event> {
        let e = self.rx.recv().await.ok()?;
        match &e {
            Event::CalendarInfoChanged(i) => self.seen_info = Some((**i).clone()),
            Event::CalendarEventsChanged(x) => self.seen_events = Some((**x).clone()),
            Event::FlushHold(b) => self.seen_hold = Some(*b),
            _ => {}
        }
        Some(e)
    }

    async fn info(&mut self, want: impl Fn(&CalendarInfo) -> bool) -> CalendarInfo {
        if let Some(i) = self.seen_info.clone()
            && want(&i)
        {
            return i;
        }
        spectra_rt::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(Event::CalendarInfoChanged(i)) = self.next().await
                    && want(&i)
                {
                    return (*i).clone();
                }
            }
        })
        .await
        .expect("calendar info")
    }

    async fn events(&mut self, want: impl Fn(&CalendarEvents) -> bool) -> CalendarEvents {
        if let Some(e) = self.seen_events.clone()
            && want(&e)
        {
            return e;
        }
        spectra_rt::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(Event::CalendarEventsChanged(e)) = self.next().await
                    && want(&e)
                {
                    return (*e).clone();
                }
            }
        })
        .await
        .expect("calendar events")
    }
}

fn with_events(s: &Server) {
    s.route(
        "REPORT",
        "/remote.php/dav/calendars/me/personal/",
        207,
        &report(&[
            (
                "/remote.php/dav/calendars/me/personal/u1.ics",
                "\"e1\"",
                &event("u1", "20261120T130000Z", "20261120T140000Z", "Fake dentist"),
            ),
            (
                "/remote.php/dav/calendars/me/personal/u2.ics",
                "\"e2\"",
                "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:u2\r\nDTSTART;VALUE=DATE:20261121\r\nRRULE:FREQ=WEEKLY;COUNT=2\r\nSUMMARY:Fake hike\r\nLOCATION:Hill\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            ),
        ]),
    );
}

#[spectra_rt::test]
async fn syncs_publishes_and_caches() {
    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, Some("fake-pw"));
    r.start(cfg(""), deps);
    let info = r
        .info(|i| i.accounts.first().is_some_and(|a| a.status == "ok"))
        .await;
    let a = &info.accounts[0];
    assert_eq!(a.last_sync, Some(T0));
    assert_eq!(a.error, None);
    // A plain-http CalDAV url (the fake server): no default web link.
    assert_eq!(a.web_url, None);
    assert_eq!(a.calendars.len(), 1);
    assert_eq!(a.calendars[0].id, "personal");
    assert_eq!(a.calendars[0].color, "#0082c9");
    assert_eq!(info.private, "none");
    assert_eq!(info.from, "2026-09-01");
    let ev = r.events(|e| e.events.len() == 3).await;
    // Sorted by start; which comes first depends on the local zone.
    let dentist = ev
        .events
        .iter()
        .find(|e| e.title == "Fake dentist")
        .unwrap();
    assert_eq!(dentist.calendar, "personal");
    assert_eq!(dentist.color, "#0082c9");
    assert!(!dentist.all_day && !dentist.recurring);
    let hikes: Vec<_> = ev
        .events
        .iter()
        .filter(|e| e.title == "Fake hike")
        .collect();
    assert!(
        hikes
            .iter()
            .all(|h| h.all_day && h.recurring && h.location == "Hill")
    );
    assert_eq!(hikes[0].start, "2026-11-21");
    assert_eq!(hikes[0].end, "2026-11-22");
    assert_eq!(hikes[1].start, "2026-11-28");
    let files = cache::load_all(r.dir.path());
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].items.len(), 2);
    assert_eq!(files[0].ctag.as_deref(), Some("c1"));
    assert_eq!(cache::load_synced(r.dir.path()).get("cloud"), Some(&T0));
    // The basic auth went with the configured user.
    let log = r.server.log.lock().unwrap();
    assert!(log.iter().all(|q| q.auth.as_ref().unwrap().user == "me"));
}

#[spectra_rt::test]
async fn cache_shows_first_and_offline_keeps_it() {
    let s = nextcloud();
    *s.offline.lock().unwrap() = true;
    let (mut r, deps) = rig(s, Some("fake-pw"));
    let w = Window::around(chrono::NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());
    cache::save(
        r.dir.path(),
        &CalFile {
            account: "cloud".into(),
            id: "personal".into(),
            url: format!("{BASE}/remote.php/dav/calendars/me/personal/"),
            pos: 0,
            name: Some("Personal".into()),
            color: None,
            ctag: Some("c0".into()),
            sync_token: None,
            window: w.key(),
            items: vec![Item {
                href: "/x.ics".into(),
                etag: None,
                ics: event("c", "20261122T090000Z", "20261122T100000Z", "Cached fake"),
            }],
            writable: true,
            shared: None,
        },
    );
    // Another account's file is not shown.
    cache::save(
        r.dir.path(),
        &CalFile {
            account: "old".into(),
            id: "x".into(),
            url: String::new(),
            pos: 0,
            name: None,
            color: None,
            ctag: None,
            sync_token: None,
            window: w.key(),
            items: vec![Item {
                href: "/y.ics".into(),
                etag: None,
                ics: event("o", "20261122T090000Z", "20261122T100000Z", "Other"),
            }],
            writable: true,
            shared: None,
        },
    );
    let mut synced = std::collections::BTreeMap::new();
    synced.insert("cloud".to_string(), T0 - 600);
    cache::save_synced(r.dir.path(), &synced);
    r.start(cfg(""), deps);
    let ev = r.events(|e| !e.events.is_empty()).await;
    assert_eq!(ev.events.len(), 1);
    assert_eq!(ev.events[0].title, "Cached fake");
    // No colour from the server: the first palette role.
    assert_eq!(ev.events[0].color, "blue");
    let info = r.info(|i| i.accounts[0].status == "offline").await;
    assert_eq!(info.accounts[0].offline_since, Some(T0));
    assert_eq!(
        info.accounts[0].last_sync,
        Some(T0 - 600),
        "from before the restart"
    );
    assert_eq!(info.accounts[0].error.as_deref(), Some("network"));
    assert_eq!(info.accounts[0].calendars[0].name, "Personal");
}

#[spectra_rt::test]
async fn sharing_strips_text_or_hides() {
    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, Some("fake-pw"));
    r.start(cfg(""), deps);
    r.events(|e| e.events.len() == 3).await;
    r.bus.publish(Event::Sharing(true));
    // The module publishes the info before the events.
    let info = r.info(|i| i.private == "busy").await;
    assert_eq!(info.sharing, "busy");
    let busy = r
        .events(|e| e.events.iter().all(|x| x.title.is_empty()))
        .await;
    assert_eq!(busy.events.len(), 3);
    for e in &busy.events {
        assert!(e.location.is_empty() && e.notes.is_empty() && e.color.is_empty());
        assert!(e.calendar.is_empty() && e.account.is_empty());
        assert!(!e.start.is_empty());
    }
    r.bus.publish(Event::Sharing(false));
    r.events(|e| e.events.iter().all(|x| !x.title.is_empty()))
        .await;

    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, Some("fake-pw"));
    r.start(cfg("[modes]\nsharing = \"hidden\""), deps);
    r.events(|e| e.events.len() == 3).await;
    r.bus.publish(Event::Sharing(true));
    let hidden = r.events(|e| e.hidden).await;
    assert!(hidden.events.is_empty());
}

#[spectra_rt::test(paused)]
async fn refused_login_waits_for_the_next_refresh() {
    let s = nextcloud();
    let (mut r, deps) = rig(s, Some("wrong"));
    r.start(cfg(""), deps);
    let info = r.info(|i| i.accounts[0].status == "error").await;
    assert_eq!(info.accounts[0].error.as_deref(), Some("auth"));
    let n = r.server.requests().len();
    spectra_rt::time::sleep(Duration::from_secs(10 * 60)).await;
    r.clock.fetch_add(10 * 60, Ordering::SeqCst);
    spectra_rt::time::sleep(Duration::from_secs(61)).await;
    assert_eq!(r.server.requests().len(), n, "no retry before refresh_min");
    r.clock.fetch_add(6 * 60, Ordering::SeqCst);
    spectra_rt::time::sleep(Duration::from_secs(61)).await;
    assert!(r.server.requests().len() > n);
}

/// An autologin's keyring is locked until the lock screen unlocks it.
/// No prompt, no error: "keyring", then a sync by itself once unlocked.
#[spectra_rt::test]
async fn a_locked_keyring_waits_then_syncs_by_itself() {
    let s = nextcloud();
    with_events(&s);
    let (mut r, mut deps) = rig(s, None);
    let store = Arc::new(FakeStore::locked());
    store
        .items
        .lock()
        .unwrap()
        .insert("cloud".into(), "fake-pw".into());
    deps.secrets = store.clone();
    r.start(cfg(""), deps);
    let info = r.info(|i| i.accounts[0].status == "keyring").await;
    assert_eq!(info.accounts[0].error, None);
    assert!(r.server.requests().is_empty());
    assert_eq!(store.prompts(), 0);
    store.unlock_now();
    spectra_rt::time::timeout(
        Duration::from_secs(1),
        r.info(|i| i.accounts[0].status == "ok"),
    )
    .await
    .expect("synced within 1 s of the unlock");
    assert_eq!(store.prompts(), 0);
}

#[spectra_rt::test]
async fn sync_request_runs_now_and_missing_password_says_so() {
    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, None);
    r.start(cfg(""), deps);
    let info = r.info(|i| i.accounts[0].status == "error").await;
    assert_eq!(info.accounts[0].error.as_deref(), Some("no_password"));
    assert!(r.server.requests().is_empty());
    r.bus.publish(Event::CalendarSync);
    r.info(|i| i.accounts[0].status == "syncing").await;
}

#[spectra_rt::test]
async fn disabled_does_nothing_and_ignores_the_cache() {
    let s = nextcloud();
    let (mut r, deps) = rig(s, Some("fake-pw"));
    let mut c = cfg("");
    c.enable = false;
    r.start(c, deps);
    let info = r.info(|_| true).await;
    assert!(!info.enable);
    assert!(info.accounts.is_empty());
    assert_eq!(info.from, "");
    spectra_rt::time::sleep(Duration::from_millis(50)).await;
    assert!(r.server.requests().is_empty());
}

#[spectra_rt::test]
async fn calendars_switched_off_or_recoloured() {
    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, Some("fake-pw"));
    r.start(
        cfg("[accounts.calendars]\npersonal = { color = \"mauve\", name = \"Mine\" }"),
        deps,
    );
    let info = r.info(|i| i.accounts[0].status == "ok").await;
    assert_eq!(info.accounts[0].calendars[0].name, "Mine");
    assert_eq!(info.widget.height, None);
    let ev = r.events(|e| e.events.len() == 3).await;
    assert!(ev.events.iter().all(|e| e.color == "mauve"));

    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, Some("fake-pw"));
    r.start(
        cfg("[accounts.calendars]\npersonal = { enable = false }"),
        deps,
    );
    let info = r.info(|i| i.accounts[0].status == "ok").await;
    assert!(!info.accounts[0].calendars[0].enable);
    assert_eq!(r.server.count("REPORT"), 0);
}

#[test]
fn cut_takes_overlapping_instances() {
    use spectra_calendar_core::model::CalendarEvent;
    let at = |d: &str| {
        crate::sync::midnight_utc(chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap())
            .timestamp()
    };
    let ev = |id: &str, s: i64, e: i64| CalendarEvent {
        id: id.into(),
        account: String::new(),
        calendar: String::new(),
        start: String::new(),
        end: String::new(),
        all_day: false,
        title: String::new(),
        location: String::new(),
        notes: String::new(),
        recurring: false,
        color: String::new(),
        start_ts: s,
        end_ts: e,
        ..Default::default()
    };
    let day = at("2026-11-21");
    let all = CalendarEvents {
        events: vec![
            ev("before", day - 7200, day - 3600),
            ev("across", day - 3600, day + 3600),
            ev("inside", day + 3600, day + 7200),
            ev("zero", day, day),
            ev("after", at("2026-11-22"), at("2026-11-22") + 60),
        ],
        hidden: false,
    };
    let r = crate::cut(&all, "2026-11-21", "2026-11-22").unwrap();
    let ids: Vec<&str> = r.events.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, vec!["across", "inside", "zero"]);
    assert!(crate::cut(&all, "2026-11-22", "2026-11-21").is_err());
    assert!(crate::cut(&all, "2026-1-1", "2026-11-21").is_err());
    assert!(crate::cut(&all, "2026-01-01", "2027-12-31").is_err());
}

#[spectra_rt::test]
async fn widget_height_is_published() {
    let s = nextcloud();
    let (mut r, deps) = rig(s, Some("fake-pw"));
    r.start(cfg("[widget]\nheight = 600"), deps);
    let info = r.info(|_| true).await;
    assert_eq!(info.widget.height, Some(600));
}

#[spectra_rt::test]
async fn hiding_a_calendar_filters_its_events_and_is_remembered() {
    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, Some("fake-pw"));
    r.start(cfg(""), deps);
    let info = r.info(|i| i.accounts[0].status == "ok").await;
    assert!(info.accounts[0].calendars[0].shown);
    r.events(|e| e.events.len() == 3).await;
    // Another account's calendar of that id: nothing changes.
    r.bus.publish(Event::CalendarShow {
        account: Some("other".into()),
        calendar: "personal".into(),
        shown: false,
    });
    r.bus.publish(Event::CalendarShow {
        account: None,
        calendar: "personal".into(),
        shown: false,
    });
    let info = r.info(|i| !i.accounts[0].calendars[0].shown).await;
    assert!(info.accounts[0].calendars[0].enable, "still synced");
    r.events(|e| e.events.is_empty()).await;
    assert_eq!(
        crate::shown::load(r.dir.path()).get("cloud", "personal"),
        Some(false)
    );
    r.bus.publish(Event::CalendarShow {
        account: Some("cloud".into()),
        calendar: "personal".into(),
        shown: true,
    });
    r.info(|i| i.accounts[0].calendars[0].shown).await;
    r.events(|e| e.events.len() == 3).await;
}

#[spectra_rt::test]
async fn a_remembered_choice_wins_over_the_default_but_not_over_enable_false() {
    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, Some("fake-pw"));
    let mut m = crate::shown::Shown::default();
    m.set("cloud", "personal", false);
    crate::shown::save(r.dir.path(), &m);
    r.start(cfg(""), deps);
    let info = r.info(|i| i.accounts[0].status == "ok").await;
    assert!(!info.accounts[0].calendars[0].shown);
    assert_eq!(r.server.count("REPORT"), 1, "a hidden calendar still syncs");
    spectra_rt::time::sleep(Duration::from_millis(50)).await;
    assert!(cache::load_all(r.dir.path())[0].items.len() == 2);

    let s = nextcloud();
    with_events(&s);
    let (mut r, deps) = rig(s, Some("fake-pw"));
    let mut m = crate::shown::Shown::default();
    m.set("cloud", "personal", true);
    crate::shown::save(r.dir.path(), &m);
    r.start(
        cfg("[accounts.calendars]\npersonal = { enable = false }"),
        deps,
    );
    let info = r.info(|i| i.accounts[0].status == "ok").await;
    assert!(!info.accounts[0].calendars[0].shown);
    assert_eq!(info.widget.toggles, "sheet");
    assert_eq!(info.widget.month, "split");
}

#[spectra_rt::test]
async fn publishes_the_web_url() {
    let s = nextcloud();
    let (mut r, deps) = rig(s, Some("fake-pw"));
    r.start(
        cfg("web_url = \"https://cloud.example.invalid/apps/calendar/\""),
        deps,
    );
    let info = r.info(|i| !i.accounts.is_empty()).await;
    assert_eq!(
        info.accounts[0].web_url.as_deref(),
        Some("https://cloud.example.invalid/apps/calendar/")
    );
}

// ---- Writes ----

use spectra_calendar_core::model::{
    CalendarEventInput, CalendarOp, CalendarReply, CalendarWriteResult,
};

const PERSONAL: &str = "/remote.php/dav/calendars/me/personal/";
const WORK: &str = "/remote.php/dav/calendars/me/work/";
const SHARED: &str = "/remote.php/dav/calendars/me/shared/";

/// Top-level `[calendar]` keys in `top`.
fn wcfg(top: &str) -> Config {
    let c: Config = toml::from_str(&format!(
        "enable = true\n{top}\n[[accounts]]\nname = \"cloud\"\nurl = \"{BASE}\"\nusername = \"me\"\n"
    ))
    .unwrap();
    c.validate().unwrap();
    c
}

/// personal and work (writable), shared (read-only), with u1 (a timed
/// event) and r1 (repeating) in personal.
fn writable_server() -> Arc<Server> {
    let s = nextcloud();
    s.route(
        "PROPFIND",
        "/remote.php/dav/calendars/me/",
        207,
        &calendars_privs(
            "/remote.php/dav/calendars/me/",
            &[
                (
                    PERSONAL,
                    "Personal",
                    "#0082c9",
                    "c1",
                    "VEVENT",
                    "read,write",
                ),
                (WORK, "Work", "#ff0000", "c2", "VEVENT", ""),
                (SHARED, "Shared", "#00ff00", "c3", "VEVENT", "read"),
            ],
        ),
    );
    s.put_object(
        &format!("{PERSONAL}u1.ics"),
        "\"e1\"",
        &event("u1", "20261120T130000Z", "20261120T140000Z", "Fake dentist"),
    );
    s.put_object(
        &format!("{PERSONAL}r1.ics"),
        "\"e2\"",
        "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:r1\r\nDTSTART;VALUE=DATE:20261121\r\nRRULE:FREQ=WEEKLY;COUNT=2\r\nSUMMARY:Fake hike\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
    );
    s.put_object(
        &format!("{SHARED}s1.ics"),
        "\"e3\"",
        &event("s1", "20261122T130000Z", "20261122T140000Z", "Fake shared"),
    );
    s
}

static REQ: AtomicU64 = AtomicU64::new(1);

impl Rig {
    async fn ask(&mut self, req: &str, op: CalendarOp) -> CalendarReply {
        let id = REQ.fetch_add(1, Ordering::SeqCst);
        self.bus.publish(Event::CalendarRequest {
            id,
            req: req.into(),
            op: Box::new(op),
        });
        spectra_rt::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(Event::CalendarReply { id: got, reply }) = self.next().await
                    && got == id
                {
                    return (*reply).clone();
                }
            }
        })
        .await
        .expect("calendar reply")
    }

    async fn write(&mut self, req: &str, op: CalendarOp) -> CalendarWriteResult {
        match self.ask(req, op).await {
            CalendarReply::Write(w) => {
                assert_eq!(w.req, req);
                w
            }
            r => panic!("{r:?}"),
        }
    }

    async fn flush_hold(&mut self, want: bool) {
        if self.seen_hold == Some(want) {
            return;
        }
        spectra_rt::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(Event::FlushHold(b)) = self.next().await
                    && b == want
                {
                    return;
                }
            }
        })
        .await
        .expect("flush hold");
    }

    /// Started, synced, the three events of `writable_server` known.
    async fn ready(
        &mut self,
        c: Config,
        deps: Deps,
    ) -> Vec<spectra_calendar_core::model::CalendarEvent> {
        self.start(c, deps);
        self.info(|i| i.accounts.first().is_some_and(|a| a.status == "ok"))
            .await;
        self.events(|e| e.events.len() == 4).await.events
    }
}

fn input(title: &str, start: &str, end: &str) -> CalendarEventInput {
    CalendarEventInput {
        title: title.into(),
        start: start.into(),
        end: end.into(),
        ..Default::default()
    }
}

fn find<'a>(
    ev: &'a [spectra_calendar_core::model::CalendarEvent],
    title: &str,
) -> &'a spectra_calendar_core::model::CalendarEvent {
    ev.iter().find(|e| e.title == title).expect(title)
}

#[spectra_rt::test]
async fn state_says_what_can_be_written() {
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    let ev = r.ready(wcfg(""), deps).await;
    let info = r.info(|i| i.default.is_some()).await;
    assert!(info.edit);
    assert_eq!(info.undo_sec, 6);
    let d = info.default.unwrap();
    assert_eq!(
        (d.account.as_str(), d.calendar.as_str()),
        ("cloud", "personal")
    );
    let w: Vec<bool> = info.accounts[0]
        .calendars
        .iter()
        .map(|c| c.writable)
        .collect();
    assert_eq!(w, vec![true, true, false]);
    assert!(find(&ev, "Fake dentist").editable);
    assert!(!find(&ev, "Fake hike").editable, "repeating");
    assert!(!find(&ev, "Fake shared").editable, "read-only");

    // The configured default, if writable; edit = false: nothing editable.
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    r.start(
        wcfg("edit = false\ndefault_calendar = \"cloud/work\""),
        deps,
    );
    let info = r.info(|i| i.default.is_some()).await;
    assert_eq!(info.default.unwrap().calendar, "work");
    assert!(!info.edit);
    let ev = r.events(|e| e.events.len() == 4).await;
    assert!(ev.events.iter().all(|e| !e.editable));
    // A read-only default falls back.
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    r.start(wcfg("default_calendar = \"cloud/shared\""), deps);
    let info = r.info(|i| i.default.is_some()).await;
    assert_eq!(info.default.unwrap().calendar, "personal");
}

#[spectra_rt::test]
async fn create_update_and_conflict() {
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    r.ready(wcfg(""), deps).await;
    let w = r
        .write(
            "r1",
            CalendarOp::Create {
                account: "cloud".into(),
                calendar: "personal".into(),
                event: input(
                    "Fake lunch",
                    "2026-11-21T13:00:00+01:00",
                    "2026-11-21T14:00:00+01:00",
                ),
            },
        )
        .await;
    assert!(w.ok, "{w:?}");
    let new_id = w.id.unwrap();
    let ev = r.events(|e| e.events.iter().any(|x| x.id == new_id)).await;
    let lunch = find(&ev.events, "Fake lunch");
    assert!(lunch.editable && !lunch.all_day);
    {
        let log = r.server.log.lock().unwrap();
        let put = log.iter().find(|q| q.method == "PUT").unwrap();
        assert!(put.if_none_match && put.if_match.is_none());
        assert!(put.url.starts_with(&format!("{BASE}{PERSONAL}")) && put.url.ends_with(".ics"));
    }
    // Update the dentist: If-Match with its ETag, only the title changes.
    let dentist = find(&ev.events, "Fake dentist").clone();
    let mut e = input("Fake dentist moved", &dentist.start, &dentist.end);
    e.location = "Room 2".into();
    let w = r
        .write(
            "r2",
            CalendarOp::Update {
                id: dentist.id.clone(),
                event: e.clone(),
                force: false,
            },
        )
        .await;
    assert!(w.ok, "{w:?}");
    assert_eq!(
        w.id.as_deref(),
        Some(dentist.id.as_str()),
        "same start, same id"
    );
    let (_, ics) = r.server.object(&format!("{PERSONAL}u1.ics")).unwrap();
    assert!(ics.contains("SUMMARY:Fake dentist moved\r\n"));
    assert!(ics.contains("LOCATION:Room 2\r\n"));
    assert!(ics.contains("SEQUENCE:1\r\n"));
    assert!(
        ics.contains("DTSTART:20261120T130000Z\r\n"),
        "times untouched"
    );
    assert_eq!(
        r.server
            .log
            .lock()
            .unwrap()
            .iter()
            .rfind(|q| q.method == "PUT")
            .unwrap()
            .if_match
            .as_deref(),
        Some("\"e1\"")
    );
    r.events(|e| e.events.iter().any(|x| x.title == "Fake dentist moved"))
        .await;
    // Let the sync after the write settle, then change it behind our back.
    spectra_rt::time::sleep(Duration::from_millis(300)).await;
    r.server.put_object(
        &format!("{PERSONAL}u1.ics"),
        "\"other\"",
        &event(
            "u1",
            "20261120T130000Z",
            "20261120T140000Z",
            "Changed elsewhere",
        ),
    );
    e.title = "Mine".into();
    let w = r
        .write(
            "r3",
            CalendarOp::Update {
                id: dentist.id.clone(),
                event: e.clone(),
                force: false,
            },
        )
        .await;
    assert_eq!(w.error.as_deref(), Some("conflict"));
    assert!(!w.ok);
    let w = r
        .write(
            "r4",
            CalendarOp::Update {
                id: dentist.id.clone(),
                event: e,
                force: true,
            },
        )
        .await;
    assert!(w.ok, "{w:?}");
    // A new start: a new instance id.
    let w = r
        .write(
            "r5",
            CalendarOp::Update {
                id: dentist.id.clone(),
                event: input("Mine", "2026-11-25", "2026-11-26").all_day(),
                force: true,
            },
        )
        .await;
    assert!(w.ok, "{w:?}");
    assert_ne!(w.id.as_deref(), Some(dentist.id.as_str()));
    let ev = r
        .events(|e| e.events.iter().any(|x| x.title == "Mine" && x.all_day))
        .await;
    assert_eq!(find(&ev.events, "Mine").start, "2026-11-25");
}

trait AllDay {
    fn all_day(self) -> Self;
}

impl AllDay for CalendarEventInput {
    fn all_day(mut self) -> Self {
        self.all_day = true;
        self
    }
}

#[spectra_rt::test]
async fn move_to_another_calendar() {
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    let ev = r.ready(wcfg(""), deps).await;
    let d = find(&ev, "Fake dentist").clone();
    let mut e = input("Fake dentist", &d.start, &d.end);
    e.calendar = Some("work".into());
    let w = r
        .write(
            "m",
            CalendarOp::Update {
                id: d.id.clone(),
                event: e,
                force: false,
            },
        )
        .await;
    assert!(w.ok, "{w:?}");
    assert!(r.server.object(&format!("{PERSONAL}u1.ics")).is_none());
    let (_, ics) = r.server.object(&format!("{WORK}u1.ics")).unwrap();
    assert!(ics.contains("UID:u1\r\n"));
    let ev = r
        .events(|e| e.events.iter().any(|x| x.calendar == "work"))
        .await;
    let moved = find(&ev.events, "Fake dentist");
    assert_eq!(moved.calendar, "work");
    assert_eq!(w.id.as_deref(), Some(moved.id.as_str()));
    // Into a read-only calendar: refused.
    let mut e = input("Fake dentist", &d.start, &d.end);
    e.calendar = Some("shared".into());
    let w = r
        .write(
            "m2",
            CalendarOp::Update {
                id: moved.id.clone(),
                event: e,
                force: false,
            },
        )
        .await;
    assert_eq!(w.error.as_deref(), Some("read_only"));
}

#[spectra_rt::test]
async fn refusals() {
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    let ev = r.ready(wcfg(""), deps).await;
    let hike = find(&ev, "Fake hike").clone();
    let shared = find(&ev, "Fake shared").clone();
    let ok = input(
        "x",
        "2026-11-21T13:00:00+01:00",
        "2026-11-21T14:00:00+01:00",
    );
    let create = |cal: &str, e: CalendarEventInput| CalendarOp::Create {
        account: "cloud".into(),
        calendar: cal.into(),
        event: e,
    };
    let cases = [
        (create("shared", ok.clone()), "read_only"),
        (create("nope", ok.clone()), "not_found"),
        (
            create(
                "personal",
                input("x", "2026-11-21T13:00", "2026-11-21T14:00"),
            ),
            "bad_request",
        ),
        (
            CalendarOp::Update {
                id: hike.id.clone(),
                event: ok.clone(),
                force: false,
            },
            "recurring",
        ),
        (
            CalendarOp::Delete {
                id: hike.id.clone(),
                series: false,
            },
            "recurring",
        ),
        (
            CalendarOp::Delete {
                id: shared.id.clone(),
                series: false,
            },
            "read_only",
        ),
        (
            CalendarOp::Delete {
                id: "nope".into(),
                series: false,
            },
            "not_found",
        ),
        (CalendarOp::Undo, "not_found"),
    ];
    for (op, want) in cases {
        let w = r.write("x", op.clone()).await;
        assert_eq!(w.error.as_deref(), Some(want), "{op:?}");
        assert!(!w.ok);
    }
    assert_eq!(r.server.count("PUT") + r.server.count("DELETE"), 0);
    // While sharing: refused, whatever it is.
    r.bus.publish(Event::Sharing(true));
    r.info(|i| i.private == "busy").await;
    let w = r.write("p", create("personal", ok.clone())).await;
    assert_eq!(w.error.as_deref(), Some("private"));
    let busy = r
        .events(|e| e.events.iter().all(|x| x.title.is_empty()))
        .await;
    assert!(busy.events.iter().all(|e| !e.editable));
    r.bus.publish(Event::Sharing(false));
    r.info(|i| i.private == "none").await;
    // The whole series may go.
    let w = r
        .write(
            "s",
            CalendarOp::Delete {
                id: hike.id,
                series: true,
            },
        )
        .await;
    assert!(w.ok);

    // edit = false.
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    r.ready(wcfg("edit = false"), deps).await;
    let w = r.write("d", create("personal", ok)).await;
    assert_eq!(w.error.as_deref(), Some("disabled"));
}

#[spectra_rt::test]
async fn delete_is_held_then_sent_and_undo_brings_it_back() {
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    let ev = r.ready(wcfg("undo_sec = 1"), deps).await;
    let d = find(&ev, "Fake dentist").clone();
    let del = |id: &str| CalendarOp::Delete {
        id: id.into(),
        series: false,
    };
    let w = r.write("r1", del(&d.id)).await;
    assert!(w.ok);
    assert_eq!(w.undo_until, Some(T0 + 1));
    // Gone from the views at once, still on the server, held on disk.
    let ev = r.events(|e| e.events.len() == 3).await;
    assert!(ev.events.iter().all(|e| e.id != d.id));
    assert!(r.server.object(&format!("{PERSONAL}u1.ics")).is_some());
    let pending = crate::writes::load_pending(r.dir.path());
    assert_eq!(pending.len(), 1);
    assert!(pending[0].href.ends_with("/personal/u1.ics"));
    // Gone twice is not found.
    let w = r.write("r1b", del(&d.id)).await;
    assert_eq!(w.error.as_deref(), Some("not_found"));
    let w = r.write("r1", CalendarOp::Undo).await;
    assert!(w.ok);
    assert_eq!(w.id.as_deref(), Some(d.id.as_str()));
    r.events(|e| e.events.len() == 4).await;
    assert!(crate::writes::load_pending(r.dir.path()).is_empty());
    spectra_rt::time::sleep(Duration::from_millis(1500)).await;
    assert!(
        r.server.object(&format!("{PERSONAL}u1.ics")).is_some(),
        "undone: never sent"
    );
    // Not undone: sent with If-Match after the window.
    let w = r.write("r2", del(&d.id)).await;
    assert!(w.ok);
    r.flush_hold(false).await;
    assert!(r.server.object(&format!("{PERSONAL}u1.ics")).is_none());
    let sent = r
        .server
        .log
        .lock()
        .unwrap()
        .iter()
        .find(|q| q.method == "DELETE")
        .map(|q| q.if_match.clone());
    assert_eq!(sent, Some(Some("\"e1\"".to_string())));
    assert!(crate::writes::load_pending(r.dir.path()).is_empty());
    let w = r.write("r3", CalendarOp::Undo).await;
    assert_eq!(w.error.as_deref(), Some("not_found"), "too late");
}

#[spectra_rt::test]
async fn flush_sends_held_deletes_and_a_restart_sends_leftovers() {
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    let ev = r.ready(wcfg("undo_sec = 30"), deps).await;
    let d = find(&ev, "Fake dentist").clone();
    let w = r
        .write(
            "r1",
            CalendarOp::Delete {
                id: d.id,
                series: false,
            },
        )
        .await;
    assert!(w.ok);
    r.flush_hold(true).await;
    r.bus.publish(Event::Flush);
    r.flush_hold(false).await;
    assert!(r.server.object(&format!("{PERSONAL}u1.ics")).is_none());

    // Left in pending.json by a crash: sent at the next start.
    let s = writable_server();
    let (mut r, deps) = rig(s, Some("fake-pw"));
    crate::writes::save_pending(
        r.dir.path(),
        &[crate::writes::PendingDelete {
            account: "cloud".into(),
            calendar: "personal".into(),
            href: format!("{BASE}{PERSONAL}u1.ics"),
            etag: Some("\"e1\"".into()),
        }],
    );
    r.start(wcfg(""), deps);
    r.flush_hold(false).await;
    assert!(r.server.object(&format!("{PERSONAL}u1.ics")).is_none());
    assert!(crate::writes::load_pending(r.dir.path()).is_empty());
    // Nothing held: Flush answers at once.
    r.bus.publish(Event::Flush);
    r.flush_hold(false).await;
}

#[spectra_rt::test]
async fn offline_writes_fail_visibly() {
    let s = writable_server();
    let (mut r, deps) = rig(s, Some("fake-pw"));
    let ev = r.ready(wcfg("undo_sec = 0"), deps).await;
    *r.server.offline.lock().unwrap() = true;
    let d = find(&ev, "Fake dentist").clone();
    let w = r
        .write(
            "o",
            CalendarOp::Delete {
                id: d.id.clone(),
                series: false,
            },
        )
        .await;
    assert_eq!(w.error.as_deref(), Some("offline"));
    *r.server.offline.lock().unwrap() = false;
    // undo_sec = 0: sent before the answer.
    let w = r
        .write(
            "o2",
            CalendarOp::Delete {
                id: d.id,
                series: false,
            },
        )
        .await;
    assert!(w.ok && w.undo_until.is_none());
    assert!(r.server.object(&format!("{PERSONAL}u1.ics")).is_none());
}

#[spectra_rt::test]
async fn parse_reads_quick_add() {
    let (mut r, deps) = rig(writable_server(), Some("fake-pw"));
    r.ready(wcfg(""), deps).await;
    let CalendarReply::Parsed(p) = r
        .ask(
            "q",
            CalendarOp::Parse {
                text: "Lunch with Anna tomorrow 13:00 @Café Central #work".into(),
            },
        )
        .await
    else {
        panic!("parsed")
    };
    assert_eq!(p.req, "q");
    assert_eq!(p.title, "Lunch with Anna");
    assert_eq!(p.location, "Café Central");
    assert!(!p.all_day);
    assert!(p.start.contains("T13:00:00"), "{}", p.start);
    assert!(p.end.contains("T14:00:00"), "{}", p.end);
    assert_eq!(p.account.as_deref(), Some("cloud"));
    assert_eq!(p.calendar.as_deref(), Some("work"));
    // Read-only calendars are not offered.
    let CalendarReply::Parsed(p) = r
        .ask(
            "q2",
            CalendarOp::Parse {
                text: "x #shared".into(),
            },
        )
        .await
    else {
        panic!("parsed")
    };
    assert_eq!(p.calendar, None);
    assert_eq!(p.title, "x #shared");
    assert!(p.all_day);
}

// ---- Shared calendars ----

#[spectra_rt::test]
async fn shared_calendars_are_marked_except_while_private() {
    let (mut r, deps) = rig(nextcloud_shared(), Some("fake-pw"));
    r.start(cfg("[widget]\nshared_mark = \"off\""), deps);
    let info = r
        .info(|i| i.accounts.first().is_some_and(|a| a.calendars.len() == 5))
        .await;
    assert_eq!(info.widget.shared_mark, "off");
    let shared: Vec<(&str, Option<String>)> = info.accounts[0]
        .calendars
        .iter()
        .map(|c| {
            (
                c.id.as_str(),
                c.shared
                    .as_ref()
                    .map(|s| format!("{} {:?} {:?}", s.by, s.owner, s.with)),
            )
        })
        .collect();
    assert_eq!(
        shared,
        vec![
            ("personal", None),
            (
                "family_shared_by_anna",
                Some("other Some(\"Anna\") None".into())
            ),
            ("team", Some("you None Some(2)".into())),
            ("public", Some("you None None".into())),
            (
                "club_shared_by_dan",
                Some("other Some(\"Dan D.\") None".into())
            ),
        ]
    );
    r.bus.publish(Event::Sharing(true));
    let busy = r.info(|i| i.private == "busy").await;
    assert!(
        busy.accounts[0]
            .calendars
            .iter()
            .all(|c| c.shared.is_none()),
        "no marks while sharing"
    );
    r.bus.publish(Event::Sharing(false));
    r.info(|i| i.private == "none" && i.accounts[0].calendars[1].shared.is_some())
        .await;
    // Kept in the cache with the owner's name.
    let files = cache::load_all(r.dir.path());
    let family = files
        .iter()
        .find(|f| f.id == "family_shared_by_anna")
        .expect("cached");
    assert_eq!(
        family.shared.as_ref().unwrap().owner_name.as_deref(),
        Some("Anna")
    );
}

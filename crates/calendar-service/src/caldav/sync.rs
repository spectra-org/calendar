//! One account's sync: discovery (once per run, again on a 404), the
//! calendar list with ctags, and a REPORT only for calendars whose ctag or
//! window changed. Calendars switched off in config are listed, not fetched.

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Local, Months, NaiveDate, Utc};

use crate::cache::CalFile;
use crate::config::Account;
use crate::dav::{Dav, DavError, Home, Item, RemoteCal};
use crate::share::{Share, shares};

/// The local dates events are fetched and expanded for: from the first of
/// the month two months back to the first of the month 13 months ahead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl Window {
    pub fn around(today: NaiveDate) -> Self {
        let first = today.with_day(1).expect("day 1");
        Self {
            from: first - Months::new(2),
            to: first + Months::new(13),
        }
    }

    pub fn key(&self) -> String {
        format!("{}..{}", self.from, self.to)
    }

    pub fn bounds(&self) -> (DateTime<Utc>, DateTime<Utc>) {
        (midnight_utc(self.from), midnight_utc(self.to))
    }

    fn query(&self) -> (String, String) {
        let (a, b) = self.bounds();
        let f = |d: DateTime<Utc>| d.format("%Y%m%dT%H%M%SZ").to_string();
        (f(a), f(b))
    }
}

/// Local midnight of `d` as an instant (a DST gap moves it an hour on).
pub fn midnight_utc(d: NaiveDate) -> DateTime<Utc> {
    let n = d.and_hms_opt(0, 0, 0).expect("midnight");
    n.and_local_timezone(Local)
        .earliest()
        .or_else(|| {
            (n + chrono::Duration::hours(1))
                .and_local_timezone(Local)
                .earliest()
        })
        .map_or_else(|| n.and_utc(), |t| t.with_timezone(&Utc))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetched {
    /// Same ctag and window: the cached items stand.
    Unchanged,
    /// Switched off in config: no items kept.
    Off,
    Items(Vec<Item>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Synced {
    pub home: Home,
    /// Each calendar, what was fetched, and how it is shared.
    pub calendars: Vec<(RemoteCal, Fetched, Option<Share>)>,
}

pub fn enabled(a: &Account, id: &str) -> bool {
    a.calendars.get(id).is_none_or(|o| o.enable)
}

/// `known`: this account's cached calendars by id.
pub async fn sync_account(
    dav: &Dav,
    a: &Account,
    home: Option<Home>,
    known: &BTreeMap<String, CalFile>,
    window: Window,
) -> Result<Synced, DavError> {
    let (home, cals) = match home {
        Some(h) => match dav.calendars(&h.home).await {
            Err(DavError::NotFound) => {
                let h = dav.discover(&a.url).await?;
                let c = dav.calendars(&h.home).await?;
                (h, c)
            }
            r => (h, r?),
        },
        None => {
            let h = dav.discover(&a.url).await?;
            let c = dav.calendars(&h.home).await?;
            (h, c)
        }
    };
    let shared = shares(dav, &home.principal, &cals, known).await;
    let (start, end) = window.query();
    let key = window.key();
    let mut out = Vec::new();
    for (c, share) in cals.into_iter().zip(shared) {
        let fetched = if !enabled(a, &c.id) {
            Fetched::Off
        } else if c.ctag.is_some()
            && known
                .get(&c.id)
                .is_some_and(|k| k.ctag == c.ctag && k.window == key && !k.url.is_empty())
        {
            Fetched::Unchanged
        } else {
            match dav.events(&c.url, &start, &end).await {
                Ok(items) => Fetched::Items(items),
                // Deleted between the list and the report.
                Err(DavError::NotFound) => continue,
                Err(e) => return Err(e),
            }
        };
        out.push((c, fetched, share));
    }
    Ok(Synced {
        home,
        calendars: out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dav::fake::*;
    use crate::http::Auth;

    fn account(extra: &str) -> Account {
        toml::from_str(&format!("name = \"cloud\"\nurl = \"{BASE}\"\n{extra}")).unwrap()
    }

    fn dav(s: &std::sync::Arc<Server>) -> Dav {
        Dav::new(
            s.transport(),
            Some(Auth {
                user: "me".into(),
                password: "fake-pw".into(),
            }),
        )
    }

    fn win() -> Window {
        Window::around(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap())
    }

    fn with_report(s: &Server) {
        s.route(
            "REPORT",
            "/remote.php/dav/calendars/me/personal/",
            207,
            &report(&[(
                "/remote.php/dav/calendars/me/personal/u1.ics",
                "\"e1\"",
                &event("u1", "20261120T130000Z", "20261120T140000Z", "Fake"),
            )]),
        );
    }

    #[test]
    fn window_spans_two_months_back_and_a_year_ahead() {
        let w = win();
        assert_eq!(w.key(), "2026-09-01..2027-12-01");
        let w = Window::around(NaiveDate::from_ymd_opt(2027, 1, 31).unwrap());
        assert_eq!(w.key(), "2026-11-01..2028-02-01");
    }

    #[spectra_rt::test]
    async fn first_sync_discovers_and_fetches() {
        let s = nextcloud();
        with_report(&s);
        let got = sync_account(&dav(&s), &account(""), None, &BTreeMap::new(), win())
            .await
            .unwrap();
        assert!(got.home.home.ends_with("/calendars/me/"));
        assert_eq!(got.calendars.len(), 1);
        let Fetched::Items(items) = &got.calendars[0].1 else {
            panic!("fetched")
        };
        assert_eq!(items[0].etag.as_deref(), Some("\"e1\""));
        assert_eq!(s.count("REPORT"), 1);
    }

    #[spectra_rt::test]
    async fn same_ctag_and_window_skips_the_report() {
        let s = nextcloud();
        with_report(&s);
        let first = sync_account(&dav(&s), &account(""), None, &BTreeMap::new(), win())
            .await
            .unwrap();
        let c = &first.calendars[0].0;
        let mut known = BTreeMap::new();
        let file = CalFile {
            account: "cloud".into(),
            id: c.id.clone(),
            url: c.url.clone(),
            pos: 0,
            name: None,
            color: None,
            ctag: c.ctag.clone(),
            sync_token: None,
            window: win().key(),
            items: vec![],
            writable: true,
            shared: None,
        };
        known.insert(c.id.clone(), file.clone());
        let again = sync_account(
            &dav(&s),
            &account(""),
            Some(first.home.clone()),
            &known,
            win(),
        )
        .await
        .unwrap();
        assert_eq!(again.calendars[0].1, Fetched::Unchanged);
        assert_eq!(s.count("REPORT"), 1);
        // Discovery took 4 (root, well-known, its redirect, principal) plus
        // the list; the second sync only lists.
        assert_eq!(s.count("PROPFIND"), 6, "no discovery the second time");
        // A new window refetches.
        let next = Window::around(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        let moved = sync_account(&dav(&s), &account(""), Some(first.home), &known, next)
            .await
            .unwrap();
        assert!(matches!(moved.calendars[0].1, Fetched::Items(_)));
    }

    #[spectra_rt::test]
    async fn switched_off_calendars_are_listed_not_fetched() {
        let s = nextcloud();
        with_report(&s);
        let a = account("[calendars]\npersonal = { enable = false }");
        let got = sync_account(&dav(&s), &a, None, &BTreeMap::new(), win())
            .await
            .unwrap();
        assert_eq!(got.calendars[0].1, Fetched::Off);
        assert_eq!(s.count("REPORT"), 0);
    }

    #[spectra_rt::test]
    async fn a_moved_home_is_found_again() {
        let s = nextcloud();
        with_report(&s);
        let got = sync_account(
            &dav(&s),
            &account(""),
            Some(Home {
                principal: format!("{BASE}/remote.php/dav/principals/users/me/"),
                home: format!("{BASE}/old/home/"),
            }),
            &BTreeMap::new(),
            win(),
        )
        .await
        .unwrap();
        assert!(got.home.home.ends_with("/calendars/me/"));
    }

    fn anna_lookups(s: &Server) -> usize {
        s.requests()
            .iter()
            .filter(|(m, u)| m == "PROPFIND" && u.ends_with("/principals/users/anna/"))
            .count()
    }

    #[spectra_rt::test]
    async fn shares_are_classified_and_owner_names_cached() {
        let s = nextcloud_shared();
        let first = sync_account(&dav(&s), &account(""), None, &BTreeMap::new(), win())
            .await
            .unwrap();
        let got: Vec<(&str, Option<crate::share::Share>)> = first
            .calendars
            .iter()
            .map(|(c, _, sh)| (c.id.as_str(), sh.clone()))
            .collect();
        let share = |mine, owner: Option<&str>, name: Option<&str>, with| {
            Some(crate::share::Share {
                mine,
                owner: owner.map(Into::into),
                owner_name: name.map(Into::into),
                with,
            })
        };
        assert_eq!(
            got,
            vec![
                ("personal", None),
                (
                    "family_shared_by_anna",
                    share(false, Some("principals/users/anna"), Some("Anna"), None)
                ),
                ("team", share(true, None, None, Some(2))),
                ("public", share(true, None, None, None)),
                (
                    "club_shared_by_dan",
                    share(false, Some("principals/users/dan"), Some("Dan D."), None)
                ),
            ]
        );
        assert_eq!(anna_lookups(&s), 1, "one look-up per owner");
        // The cache knows Anna's name: no look-up the next time.
        let known: BTreeMap<String, CalFile> = first
            .calendars
            .iter()
            .map(|(c, _, sh)| {
                let f = CalFile {
                    account: "cloud".into(),
                    id: c.id.clone(),
                    url: c.url.clone(),
                    pos: 0,
                    name: None,
                    color: None,
                    ctag: None,
                    sync_token: None,
                    window: String::new(),
                    items: vec![],
                    writable: true,
                    shared: sh.clone(),
                };
                (c.id.clone(), f)
            })
            .collect();
        let again = sync_account(&dav(&s), &account(""), Some(first.home), &known, win())
            .await
            .unwrap();
        assert_eq!(anna_lookups(&s), 1);
        assert_eq!(again.calendars[1].2, got[1].1);
    }

    #[spectra_rt::test]
    async fn a_failed_owner_look_up_leaves_the_name_out() {
        let s = nextcloud_shared();
        s.routes.lock().unwrap().remove(&(
            "PROPFIND".into(),
            "/remote.php/dav/principals/users/anna/".into(),
        ));
        let got = sync_account(&dav(&s), &account(""), None, &BTreeMap::new(), win())
            .await
            .unwrap();
        let sh = got.calendars[1].2.clone().unwrap();
        assert!(!sh.mine);
        assert_eq!(sh.owner_name, None);
        assert_eq!(sh.info().by, "other");
    }
}

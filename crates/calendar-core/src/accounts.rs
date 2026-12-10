//! The calendar's accounts: those added in the app live in
//! `<state>/calendar/accounts.json` (the accounts kit's store), those in
//! `[[calendar.accounts]]` are managed by the config (their fields locked).
//! An app account may use the shared Nextcloud account
//! (`<state>/spectra/accounts.json`, [`resolve`]) instead of its own login.
//! `effective` is the config the calendar runs with: both, merged.

use std::path::{Path, PathBuf};

use spectra_accounts::shared::{self, SharedFile};
use spectra_accounts::{Declared, SHARED, Store, merge, store};

use crate::config::{Account, Config, Source, check_url, valid_name};

/// The app's name for the kit (log lines).
pub const APP: &str = "calendar";
/// The shared accounts' kind calendar can use.
pub const SHARED_KIND: &str = "nextcloud";

pub fn file(dir: &Path) -> PathBuf {
    dir.join(store::FILE)
}

/// The shared accounts file beside the calendar's state dir.
pub fn shared_file(dir: &Path) -> PathBuf {
    shared::beside(dir)
}

/// A Nextcloud's DAV address from its base address.
pub fn dav_url(base: &str) -> String {
    format!("{}/remote.php/dav", base.trim_end_matches('/'))
}

/// Why a merged account can't run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unusable {
    /// Not a valid calendar account (a hand-edited file).
    Invalid,
    /// It uses a shared account that is gone (signed out everywhere).
    SharedGone(String),
}

/// A merged account as the calendar runs it. One that uses a shared
/// account takes that one's server (its DAV address), user and secret; its
/// own fields for those never apply.
pub fn resolve(a: &spectra_accounts::Account, sf: &SharedFile) -> Result<Account, Unusable> {
    let Some(n) = a.shared() else {
        return a.to::<Account>().map_err(|_| Unusable::Invalid);
    };
    let sh = sf
        .find(n)
        .filter(|s| s.kind == SHARED_KIND)
        .ok_or_else(|| Unusable::SharedGone(n.into()))?;
    let mut a = a.clone();
    for k in [SHARED, "password_file", "password_command"] {
        a.fields.remove(k);
    }
    a.fields.insert("url".into(), dav_url(&sh.url).into());
    a.fields.insert("username".into(), sh.user.clone().into());
    let mut x: Account = a.to().map_err(|_| Unusable::Invalid)?;
    x.shared = Some(sh.clone());
    Ok(x)
}

/// The config's accounts as the kit sees them.
pub fn declared(c: &Config) -> Vec<Declared> {
    c.accounts
        .iter()
        .filter_map(|a| Declared::from_entry(a, "caldav"))
        .collect()
}

/// Every account, merged (config first, locked; then the app's).
pub fn merged(c: &Config, s: &Store) -> Vec<spectra_accounts::Account> {
    merge(&declared(c), s)
}

/// The config with the app's accounts merged in, those using a shared
/// account resolved against `sf`. An app account that is not a valid
/// calendar account (a hand-edited file), or whose shared account is gone,
/// is left out with a log line. Accounts added in the app turn the
/// calendar on unless the config says `enable` itself.
pub fn effective(c: &Config, s: &Store, sf: &SharedFile) -> Config {
    let mut out = c.clone();
    out.accounts = merged(c, s)
        .iter()
        .filter_map(|a| match resolve(a, sf) {
            Ok(x) if valid_name(&x.name) && check_url(&x.url).is_ok() => Some(x),
            Err(Unusable::SharedGone(n)) => {
                eprintln!(
                    "calendar: account {:?} uses the shared account {n:?}, which is gone; left out",
                    a.name
                );
                None
            }
            Ok(_) | Err(Unusable::Invalid) => {
                eprintln!(
                    "calendar: account {:?} in accounts.json is not valid; left out",
                    a.name
                );
                None
            }
        })
        .collect();
    if !c.enable_set && !s.added.is_empty() {
        out.enable = true;
    }
    out
}

/// `effective` with the app's accounts and the shared ones read from the
/// state dir (no dir, a missing or broken file: the config's alone, no
/// shared accounts), for a client (Spectra's daemon) that asks whether the
/// calendar is wanted.
pub fn effective_in(c: &Config, dir: Option<&Path>) -> Config {
    match dir {
        Some(d) => effective(
            c,
            &store::read(&file(d)).unwrap_or_default(),
            &shared::read(&shared_file(d)).unwrap_or_default(),
        ),
        None => c.clone(),
    }
}

/// The file that manages config accounts, for the lock's words.
pub fn managed_by(src: &Source) -> String {
    match src {
        Source::App(p) => p
            .file_name()
            .map_or("calendar.toml".into(), |n| n.to_string_lossy().into_owned()),
        Source::Spectra(_) => "config.toml".into(),
        Source::Default => String::new(),
    }
}

/// A Nextcloud address (its DAV root): signs in with Login Flow v2.
pub fn is_nextcloud(url: &str) -> bool {
    url.contains("/remote.php/dav")
}

/// The kind the accounts page shows: `nextcloud` or `caldav`.
pub fn kind_of(a: &Account) -> &'static str {
    if a.shared.is_some() || is_nextcloud(&a.url) {
        "nextcloud"
    } else {
        "caldav"
    }
}

/// How it signs in: `shared` (the shared account's login), `file` (a
/// password file or command: not from the app), `device` (Nextcloud's
/// login flow) or `password`.
pub fn auth_of(a: &Account) -> &'static str {
    if a.shared.is_some() {
        "shared"
    } else if a.password_file.is_some() || a.password_command.is_some() {
        "file"
    } else if is_nextcloud(&a.url) {
        "device"
    } else {
        "password"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::file::{parse_calendar_toml, parse_spectra_toml};
    use spectra_accounts::{Source as From, Stored};

    fn app(name: &str, url: &str) -> Stored {
        let mut fields = spectra_accounts::Fields::new();
        fields.insert("url".into(), url.into());
        fields.insert("username".into(), "me".into());
        Stored {
            name: name.into(),
            kind: "caldav".into(),
            adopted: false,
            fields,
        }
    }

    #[test]
    fn config_accounts_are_locked_app_ones_follow() {
        let c = parse_calendar_toml(
            "[[accounts]]\nname = \"cloud\"\nurl = \"https://c.example/remote.php/dav\"\nusername = \"me\"\n",
        )
        .unwrap();
        let mut s = Store::default();
        s.add(app("work", "https://w.example/dav")).unwrap();
        let m = merged(&c, &s);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].source, From::Config);
        assert!(m[0].is_locked("url") && m[0].is_locked("username"));
        assert!(!m[0].is_locked("password_file"));
        assert_eq!(m[1].source, From::App);
        let e = effective(&c, &s, &SharedFile::default());
        let names: Vec<_> = e.accounts.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["cloud", "work"]);
        assert_eq!(kind_of(&e.accounts[0]), "nextcloud");
        assert_eq!(auth_of(&e.accounts[0]), "device");
        assert_eq!(auth_of(&e.accounts[1]), "password");
    }

    #[test]
    fn app_accounts_turn_it_on_unless_the_config_says() {
        let mut s = Store::default();
        s.add(app("work", "https://w.example/dav")).unwrap();
        // No [calendar] at all, or no `enable` in it: on.
        assert!(effective(&Config::default(), &s, &SharedFile::default()).enable);
        assert!(
            effective(
                &parse_spectra_toml("[calendar]\nrefresh_min = 30\n").unwrap(),
                &s,
                &SharedFile::default()
            )
            .enable
        );
        // Said: kept.
        let off = parse_spectra_toml("[calendar]\nenable = false\n").unwrap();
        assert!(!effective(&off, &s, &SharedFile::default()).enable);
        assert!(!effective(&off, &Store::default(), &SharedFile::default()).enable);
        assert!(
            !effective(
                &Config::default(),
                &Store::default(),
                &SharedFile::default()
            )
            .enable
        );
    }

    #[test]
    fn a_bad_app_account_is_left_out() {
        let mut s = Store::default();
        s.add(app("plain", "http://w.example/dav")).unwrap();
        assert!(
            effective(&Config::default(), &s, &SharedFile::default())
                .accounts
                .is_empty()
        );
    }

    fn shared_nc() -> SharedFile {
        let mut f = SharedFile::default();
        f.put(spectra_accounts::Shared::new(
            "nextcloud",
            "nextcloud",
            "https://c.example/",
            "alice",
        ))
        .unwrap();
        f
    }

    #[test]
    fn an_account_using_the_shared_one_takes_its_server_and_user() {
        let mut s = Store::default();
        let mut a = Stored::using_shared("alice", "caldav", "nextcloud");
        // Its own leftovers never apply.
        a.fields.insert("url".into(), "https://old.example".into());
        a.fields.insert("password_file".into(), "/x".into());
        s.add(a).unwrap();
        s.add(app("work", "https://w.example/dav")).unwrap();
        let e = effective(&Config::default(), &s, &shared_nc());
        assert_eq!(e.accounts.len(), 2);
        let a = &e.accounts[0];
        assert_eq!(a.url, "https://c.example/remote.php/dav");
        assert_eq!(a.username.as_deref(), Some("alice"));
        assert_eq!(a.password_file, None);
        assert_eq!(a.shared.as_ref().unwrap().secret, "spectra/nextcloud");
        assert_eq!(auth_of(a), "shared");
        assert_eq!(kind_of(a), "nextcloud");
        // The plain CalDAV one beside it is untouched.
        assert_eq!(e.accounts[1].shared, None);
        assert_eq!(auth_of(&e.accounts[1]), "password");
    }

    #[test]
    fn a_gone_shared_account_leaves_only_its_users_out() {
        let mut s = Store::default();
        s.add(Stored::using_shared("alice", "caldav", "nextcloud"))
            .unwrap();
        s.add(app("work", "https://w.example/dav")).unwrap();
        let e = effective(&Config::default(), &s, &SharedFile::default());
        let names: Vec<_> = e.accounts.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["work"]);
        let m = merged(&Config::default(), &s);
        assert_eq!(
            resolve(&m[0], &SharedFile::default()),
            Err(Unusable::SharedGone("nextcloud".into()))
        );
    }

    #[test]
    fn effective_in_reads_the_shared_file_beside_the_state_dir() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("spectra").join("calendar");
        std::fs::create_dir_all(&dir).unwrap();
        store::edit(&file(&dir), |s| {
            s.add(Stored::using_shared("alice", "caldav", "nextcloud"))
        })
        .unwrap()
        .unwrap();
        assert!(
            effective_in(&Config::default(), Some(&dir))
                .accounts
                .is_empty()
        );
        shared::edit(&shared_file(&dir), |f| *f = shared_nc()).unwrap();
        assert_eq!(t.path().join("spectra/accounts.json"), shared_file(&dir));
        let e = effective_in(&Config::default(), Some(&dir));
        assert_eq!(e.accounts[0].url, "https://c.example/remote.php/dav");
        assert!(e.enable);
    }

    #[test]
    fn dav_urls() {
        assert_eq!(
            dav_url("https://c.example/nc/"),
            "https://c.example/nc/remote.php/dav"
        );
    }

    #[test]
    fn managed_by_names_the_file() {
        assert_eq!(
            managed_by(&Source::App("/x/calendar.toml".into())),
            "calendar.toml"
        );
        assert_eq!(
            managed_by(&Source::Spectra("/x/c.toml".into())),
            "config.toml"
        );
    }
}

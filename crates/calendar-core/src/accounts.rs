//! The calendar's accounts: those added in the app live in
//! `<state>/calendar/accounts.json` (the accounts kit's store), those in
//! `[[calendar.accounts]]` are managed by the config (their fields locked).
//! `effective` is the config the calendar runs with: both, merged.

use std::path::{Path, PathBuf};

use spectra_accounts::{Declared, Store, merge, store};

use crate::config::{Account, Config, Source, check_url, valid_name};

/// The app's name for the kit (log lines).
pub const APP: &str = "calendar";

pub fn file(dir: &Path) -> PathBuf {
    dir.join(store::FILE)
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

/// The config with the app's accounts merged in. An app account that is
/// not a valid calendar account (a hand-edited file) is left out with a
/// log line. Accounts added in the app turn the calendar on unless the
/// config says `enable` itself.
pub fn effective(c: &Config, s: &Store) -> Config {
    let mut out = c.clone();
    out.accounts = merged(c, s)
        .iter()
        .filter_map(|a| match a.to::<Account>() {
            Ok(x) if valid_name(&x.name) && check_url(&x.url).is_ok() => Some(x),
            Ok(_) | Err(_) => {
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

/// `effective` with the app's accounts read from the state dir (no dir, a
/// missing or broken file: the config's alone), for a client (Spectra's
/// daemon) that asks whether the calendar is wanted.
pub fn effective_in(c: &Config, dir: Option<&Path>) -> Config {
    match dir.map(file) {
        Some(f) => effective(c, &store::read(&f).unwrap_or_default()),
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
    if is_nextcloud(&a.url) {
        "nextcloud"
    } else {
        "caldav"
    }
}

/// How it signs in: `file` (a password file or command: not from the
/// app), `device` (Nextcloud's login flow) or `password`.
pub fn auth_of(a: &Account) -> &'static str {
    if a.password_file.is_some() || a.password_command.is_some() {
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
        let e = effective(&c, &s);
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
        assert!(effective(&Config::default(), &s).enable);
        assert!(
            effective(
                &parse_spectra_toml("[calendar]\nrefresh_min = 30\n").unwrap(),
                &s
            )
            .enable
        );
        // Said: kept.
        let off = parse_spectra_toml("[calendar]\nenable = false\n").unwrap();
        assert!(!effective(&off, &s).enable);
        assert!(!effective(&off, &Store::default()).enable);
        assert!(!effective(&Config::default(), &Store::default()).enable);
    }

    #[test]
    fn a_bad_app_account_is_left_out() {
        let mut s = Store::default();
        s.add(app("plain", "http://w.example/dav")).unwrap();
        assert!(effective(&Config::default(), &s).accounts.is_empty());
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

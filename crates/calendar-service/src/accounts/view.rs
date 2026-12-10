//! `state.calendar` with the accounts page's part: the calendar
//! loop's accounts (sync state, calendars) with what the accounts side
//! knows (source, lock, sign-in), every account listed even while the
//! calendar is off, and the running sign-in and test. While a privacy is
//! in force no server address goes out.

use spectra_calendar_core::model::{
    CalendarAccountInfo, CalendarCheck, CalendarInfo, CalendarSignIn,
};

/// What the accounts side publishes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountsState {
    /// In order (config first); the page's fields filled, no sync state.
    pub accounts: Vec<CalendarAccountInfo>,
    pub signin: Option<CalendarSignIn>,
    pub check: Option<CalendarCheck>,
}

/// The sign-in state an account's last sync says, else `known`.
fn login(a: &CalendarAccountInfo, known: &str) -> String {
    match a.error.as_deref() {
        Some("auth") => "expired",
        Some("no_password") => "needed",
        _ if known.is_empty() => "ok",
        _ => known,
    }
    .into()
}

pub fn compose(info: &CalendarInfo, acc: &AccountsState) -> CalendarInfo {
    let mut out = info.clone();
    let mut list: Vec<CalendarAccountInfo> = Vec::new();
    for m in &acc.accounts {
        let mut a = info
            .accounts
            .iter()
            .find(|a| a.name == m.name)
            .cloned()
            .unwrap_or_else(|| CalendarAccountInfo {
                name: m.name.clone(),
                status: if info.enable { "never" } else { "off" }.into(),
                web_url: m.web_url.clone(),
                ..Default::default()
            });
        a.kind = m.kind.clone();
        a.url = m.url.clone();
        a.host = m.host.clone();
        a.auth = m.auth.clone();
        a.shared = m.shared.clone();
        a.source = m.source.clone();
        a.locked = m.locked.clone();
        a.managed_by = m.managed_by.clone();
        a.adopted = m.adopted;
        a.login = login(&a, &m.login);
        list.push(a);
    }
    // One the loop knows and the list not yet (a reload under way).
    for a in &info.accounts {
        if !list.iter().any(|x| x.name == a.name) {
            let mut a = a.clone();
            a.login = login(&a, "");
            list.push(a);
        }
    }
    out.accounts = list;
    out.signin = acc.signin.clone();
    out.check = acc.check.clone();
    if out.private != "none" {
        for a in &mut out.accounts {
            a.url.clear();
            a.host.clear();
        }
        if let Some(s) = &mut out.signin {
            s.url = None;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(name: &str, login: &str) -> CalendarAccountInfo {
        CalendarAccountInfo {
            name: name.into(),
            kind: "nextcloud".into(),
            url: "https://c.example/remote.php/dav".into(),
            host: "c.example".into(),
            source: "config".into(),
            locked: vec!["name".into(), "url".into()],
            managed_by: "calendar.toml".into(),
            login: login.into(),
            ..Default::default()
        }
    }

    #[test]
    fn every_account_with_its_lock_and_sign_in() {
        let mut info = CalendarInfo {
            enable: true,
            ..Default::default()
        };
        info.accounts.push(CalendarAccountInfo {
            name: "cloud".into(),
            status: "error".into(),
            error: Some("no_password".into()),
            ..Default::default()
        });
        let acc = AccountsState {
            accounts: vec![meta("cloud", "ok"), meta("work", "needed")],
            ..Default::default()
        };
        let i = compose(&info, &acc);
        assert_eq!(i.accounts.len(), 2);
        assert_eq!(i.accounts[0].login, "needed", "the sync says so");
        assert_eq!(i.accounts[0].locked, ["name", "url"]);
        assert_eq!(i.accounts[1].status, "never");
        assert_eq!(i.accounts[1].login, "needed");
        info.enable = false;
        info.accounts.clear();
        assert_eq!(compose(&info, &acc).accounts[0].status, "off");
    }

    #[test]
    fn no_addresses_while_sharing() {
        let info = CalendarInfo {
            private: "busy".into(),
            ..Default::default()
        };
        let acc = AccountsState {
            accounts: vec![meta("cloud", "ok")],
            signin: Some(CalendarSignIn {
                account: "cloud".into(),
                step: "browser".into(),
                url: Some("https://c.example/login/v2/flow/x".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let i = compose(&info, &acc);
        assert!(i.accounts[0].url.is_empty() && i.accounts[0].host.is_empty());
        assert_eq!(i.signin.unwrap().url, None);
    }
}

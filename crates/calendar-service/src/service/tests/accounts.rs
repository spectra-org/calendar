//! The accounts page through the socket (106), against the fake CalDAV
//! server and a fake keyring: a config account without a password is
//! "Sign in needed" and locked; an account added in the app (CalDAV
//! password) lands in accounts.json and the keyring and syncs; taken
//! names, config accounts and tests answer as they should; sign in again,
//! sign out and remove.

use std::sync::Arc;

use spectra_calendar_core::config::Source;
use spectra_calendar_core::model::{CalendarAccountForm, CalendarInfo};
use spectra_calendar_core::protocol::{ClientMsg, ServerMsg};

use super::{Client, T0, server};
use crate::SecretStore;
use crate::dav::fake::*;
use crate::secret::FakeStore;
use crate::service::{Opts, serve};

pub(super) fn form(name: &str, pw: &str) -> CalendarAccountForm {
    CalendarAccountForm {
        kind: "caldav".into(),
        name: name.into(),
        url: format!("{BASE}/remote.php/dav"),
        username: Some("me".into()),
        password: Some(pw.into()),
        ..Default::default()
    }
}

pub(super) async fn done(c: &mut Client, m: ClientMsg) -> Result<(), String> {
    let req = match &m {
        ClientMsg::AccountAdd { req, .. }
        | ClientMsg::AccountTest { req, .. }
        | ClientMsg::AccountLogin { req, .. }
        | ClientMsg::AccountLogout { req, .. }
        | ClientMsg::AccountRemove { req, .. } => req.clone(),
        _ => unreachable!(),
    };
    c.send(&m).await;
    c.until(|m| match m {
        ServerMsg::CalendarDone { req: r, ok, error } if r == req => Some(if ok {
            Ok(())
        } else {
            Err(error.unwrap_or_default())
        }),
        _ => None,
    })
    .await
}

pub(super) fn acct<'a>(
    i: &'a CalendarInfo,
    name: &str,
) -> Option<&'a spectra_calendar_core::model::CalendarAccountInfo> {
    i.accounts.iter().find(|a| a.name == name)
}

#[spectra_rt::test]
async fn add_test_sign_in_out_and_remove() {
    let t = tempfile::tempdir().unwrap();
    let sock = t.path().join("s-calendar");
    let conf = t.path().join("calendar.toml");
    std::fs::write(
        &conf,
        format!(
            "[[accounts]]\nname = \"cloud\"\nurl = \"{BASE}/remote.php/dav\"\nusername = \"me\"\n"
        ),
    )
    .unwrap();
    let keyring = Arc::new(FakeStore::default());
    let secrets: Arc<dyn SecretStore> = keyring.clone();
    let dav = server();
    let src = Source::App(conf.clone());
    let state = t.path().join("state");
    let service = serve(Opts {
        socket: sock.clone(),
        deps: Box::new(move || crate::Deps {
            transport: dav.transport(),
            secrets: secrets.clone(),
            clock: Arc::new(|| T0),
        }),
        source: Box::new(move || src.clone()),
        dir: state.clone(),
        shutdown: Box::pin(std::future::pending()),
    });
    let check = async {
        let mut c = Client::connect(&sock).await;
        // A config account, no password yet: Sign in needed, locked.
        let i = c
            .state(|i| {
                acct(i, "cloud").is_some_and(|a| a.login == "needed" && !a.source.is_empty())
            })
            .await;
        let a = acct(&i, "cloud").unwrap();
        assert_eq!(
            (a.source.as_str(), a.managed_by.as_str()),
            ("config", "calendar.toml")
        );
        assert!(a.locked.contains(&"url".to_string()));
        assert_eq!((a.kind.as_str(), a.auth.as_str()), ("nextcloud", "device"));

        // Test connection: the wrong password, then none.
        let r = done(
            &mut c,
            ClientMsg::AccountTest {
                req: "t1".into(),
                account: None,
                form: Some(form("work", "wrong")),
            },
        )
        .await;
        assert_eq!(r, Ok(()));
        let i = c
            .state(|i| i.check.as_ref().is_some_and(|k| k.step == "done"))
            .await;
        assert_eq!(i.check.unwrap().problem.as_deref(), Some("auth"));

        // Add one in the app.
        assert_eq!(
            done(
                &mut c,
                ClientMsg::AccountAdd {
                    req: "a0".into(),
                    form: form("cloud", "fake-pw")
                }
            )
            .await,
            Err("taken".into())
        );
        assert_eq!(
            done(
                &mut c,
                ClientMsg::AccountAdd {
                    req: "a1".into(),
                    form: form("work", "fake-pw")
                }
            )
            .await,
            Ok(())
        );
        let i = c
            .state(|i| acct(i, "work").is_some_and(|a| a.status == "ok"))
            .await;
        assert_eq!(i.signin.as_ref().map(|s| s.step.as_str()), Some("done"));
        let w = acct(&i, "work").unwrap();
        assert_eq!((w.source.as_str(), w.login.as_str()), ("app", "ok"));
        assert!(w.locked.is_empty());
        assert_eq!(
            keyring
                .items
                .lock()
                .unwrap()
                .get("work")
                .map(String::as_str),
            Some("fake-pw")
        );
        let file = std::fs::read_to_string(state.join("accounts.json")).unwrap();
        assert!(
            file.contains("\"work\"") && !file.contains("fake-pw"),
            "{file}"
        );

        // A config account is removed in the config, not here.
        assert_eq!(
            done(
                &mut c,
                ClientMsg::AccountRemove {
                    req: "r1".into(),
                    account: "cloud".into()
                }
            )
            .await,
            Err("in_config".into())
        );
        // Sign in needed → signed in (a password typed in).
        let again = CalendarAccountForm {
            password: Some("fake-pw".into()),
            ..Default::default()
        };
        assert_eq!(
            done(
                &mut c,
                ClientMsg::AccountLogin {
                    req: "l1".into(),
                    account: "cloud".into(),
                    form: Some(again)
                }
            )
            .await,
            Ok(())
        );
        c.state(|i| acct(i, "cloud").is_some_and(|a| a.status == "ok" && a.login == "ok"))
            .await;
        assert!(keyring.items.lock().unwrap().contains_key("cloud"));

        // Sign out, then remove.
        assert_eq!(
            done(
                &mut c,
                ClientMsg::AccountLogout {
                    req: "o1".into(),
                    account: "work".into()
                }
            )
            .await,
            Ok(())
        );
        c.state(|i| acct(i, "work").is_some_and(|a| a.login == "needed"))
            .await;
        assert_eq!(
            done(
                &mut c,
                ClientMsg::AccountRemove {
                    req: "r2".into(),
                    account: "work".into()
                }
            )
            .await,
            Ok(())
        );
        c.state(|i| acct(i, "work").is_none() && acct(i, "cloud").is_some())
            .await;
        assert!(
            !std::fs::read_to_string(state.join("accounts.json"))
                .unwrap()
                .contains("\"work\"")
        );
        c.send(&ClientMsg::Quit).await;
        c.until(|m| (m == ServerMsg::Bye).then_some(())).await;
    };
    let (served, ()) = spectra_rt::future::zip(service, check).await;
    served.unwrap();
}

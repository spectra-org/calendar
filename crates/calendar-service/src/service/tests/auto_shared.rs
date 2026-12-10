//! A calendar with no account of its own uses the shared Nextcloud account
//! by itself, also when that is signed in after the service started; once
//! removed it stays removed. An account of its own from before (the
//! released accounts.json, its key the bare name) stays and is never joined
//! by the shared one.

use std::sync::Arc;
use std::time::Duration;

use spectra_accounts::shared::{self, Shared};
use spectra_accounts::store;
use spectra_calendar_core::accounts as core;
use spectra_calendar_core::config::Source;
use spectra_calendar_core::protocol::{ClientMsg, ServerMsg};

use super::accounts::{acct, done};
use super::{Client, T0, server};
use crate::SecretStore;
use crate::dav::fake::*;
use crate::secret::FakeStore;
use crate::service::{Opts, serve};

struct Setup {
    _t: tempfile::TempDir,
    sock: std::path::PathBuf,
    state: std::path::PathBuf,
    shared_file: std::path::PathBuf,
    keyring: Arc<FakeStore>,
}

fn setup() -> Setup {
    let t = tempfile::tempdir().unwrap();
    let state = t.path().join("spectra").join("calendar");
    Setup {
        sock: t.path().join("s-calendar"),
        shared_file: t.path().join("spectra").join("accounts.json"),
        state,
        keyring: Arc::new(FakeStore::default()),
        _t: t,
    }
}

fn opts(s: &Setup) -> Opts {
    let conf = s._t.path().join("calendar.toml");
    std::fs::write(&conf, "").unwrap();
    let src = Source::App(conf);
    let secrets: Arc<dyn SecretStore> = s.keyring.clone();
    let dav = server();
    Opts {
        socket: s.sock.clone(),
        deps: Box::new(move || crate::Deps {
            transport: dav.transport(),
            secrets: secrets.clone(),
            clock: Arc::new(|| T0),
        }),
        source: Box::new(move || src.clone()),
        dir: s.state.clone(),
        shutdown: Box::pin(std::future::pending()),
    }
}

/// The nextcloud app's sign-in, as it lands: the shared file and the key.
fn sign_in_shared(s: &Setup) {
    s.keyring
        .items
        .lock()
        .unwrap()
        .insert("spectra/nextcloud".into(), "fake-pw".into());
    shared::edit(&s.shared_file, |f| {
        f.put(Shared::new("nextcloud", "nextcloud", BASE, "me"))
    })
    .unwrap()
    .unwrap();
}

async fn quit(c: &mut Client) {
    c.send(&ClientMsg::Quit).await;
    c.until(|m| (m == ServerMsg::Bye).then_some(())).await;
}

#[spectra_rt::test]
async fn no_account_uses_the_shared_one_signed_in_later() {
    let s = setup();
    let service = serve(opts(&s));
    let check = async {
        let mut c = Client::connect(&s.sock).await;
        c.state(|i| i.accounts.is_empty()).await;

        // Signed in to Nextcloud after the calendar started (the welcome's
        // Nextcloud step, the Nextcloud window).
        sign_in_shared(&s);
        let i = c
            .state(|i| acct(i, "me").is_some_and(|a| a.status == "ok"))
            .await;
        let a = acct(&i, "me").unwrap();
        assert_eq!(
            (a.auth.as_str(), a.shared.as_str()),
            ("shared", "nextcloud")
        );
        assert_eq!(a.url, format!("{BASE}/remote.php/dav"));
        assert_eq!(i.accounts.len(), 1);
        // Nothing of its own in the keyring.
        assert_eq!(s.keyring.items.lock().unwrap().len(), 1);

        // Removed from Calendar: it stays removed, also when the shared
        // account changes again.
        let rm = ClientMsg::AccountRemove {
            req: "r1".into(),
            account: "me".into(),
        };
        assert_eq!(done(&mut c, rm).await, Ok(()));
        c.state(|i| i.accounts.is_empty()).await;
        shared::edit(&s.shared_file, |f| {
            let mut a = Shared::new("nextcloud", "nextcloud", BASE, "me");
            a.display_name = "Me".into();
            f.put(a)
        })
        .unwrap()
        .unwrap();
        spectra_rt::time::sleep(Duration::from_millis(1500)).await;
        assert!(store::read(&core::file(&s.state)).unwrap().added.is_empty());
        quit(&mut c).await;
    };
    let (served, ()) = spectra_rt::future::zip(service, check).await;
    served.unwrap();
}

#[spectra_rt::test]
async fn no_account_uses_the_shared_one_at_start() {
    let s = setup();
    sign_in_shared(&s);
    let service = serve(opts(&s));
    let check = async {
        let mut c = Client::connect(&s.sock).await;
        let i = c
            .state(|i| acct(i, "me").is_some_and(|a| a.status == "ok"))
            .await;
        assert_eq!(acct(&i, "me").unwrap().auth, "shared");
        quit(&mut c).await;
    };
    let (served, ()) = spectra_rt::future::zip(service, check).await;
    served.unwrap();
}

#[spectra_rt::test]
async fn an_own_account_from_the_release_stays_and_wins() {
    let s = setup();
    // accounts.json as v0.4.1 wrote it: an adopted Nextcloud account, its
    // app password in the keyring under its bare name.
    std::fs::create_dir_all(&s.state).unwrap();
    let old = format!(
        r#"{{
  "version": 1,
  "accounts": {{}},
  "added": [
    {{
      "name": "nextcloud",
      "kind": "caldav",
      "adopted": true,
      "url": "{BASE}/remote.php/dav",
      "username": "me"
    }}
  ],
  "adopted": true,
  "restored": true
}}"#
    );
    std::fs::write(core::file(&s.state), &old).unwrap();
    s.keyring
        .items
        .lock()
        .unwrap()
        .insert("nextcloud".into(), "fake-pw".into());
    // And a shared Nextcloud account signed in since.
    sign_in_shared(&s);
    let service = serve(opts(&s));
    let check = async {
        let mut c = Client::connect(&s.sock).await;
        let i = c
            .state(|i| acct(i, "nextcloud").is_some_and(|a| a.status == "ok"))
            .await;
        let a = acct(&i, "nextcloud").unwrap();
        assert_eq!((a.auth.as_str(), a.shared.as_str()), ("device", ""));
        assert_eq!(a.login, "ok");
        assert_eq!(i.accounts.len(), 1);
        spectra_rt::time::sleep(Duration::from_millis(1200)).await;
        // The file as it was: nothing added, nothing rewritten.
        assert_eq!(std::fs::read_to_string(core::file(&s.state)).unwrap(), old);
        quit(&mut c).await;
    };
    let (served, ()) = spectra_rt::future::zip(service, check).await;
    served.unwrap();
}

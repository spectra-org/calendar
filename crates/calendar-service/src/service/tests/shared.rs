//! The shared Nextcloud account through the socket (174 NA2), against the
//! fake CalDAV server (with a fake Login Flow v2 in front) and a fake
//! keyring: "Use your Nextcloud account" adds an account with no sign-in;
//! a sign-in the user shares becomes the shared account; one kept apart
//! stays Calendar's own, as before; signing out and removing never touch
//! the shared login; signed out everywhere, the account needs a sign-in.

use std::sync::Arc;

use spectra_accounts::shared::{self, Shared, SharedFile};
use spectra_calendar_core::config::Source;
use spectra_calendar_core::model::CalendarAccountForm;
use spectra_calendar_core::protocol::{ClientMsg, ServerMsg};

use super::accounts::{acct, done};
use super::{Client, T0, server};
use crate::SecretStore;
use crate::dav::fake::*;
use crate::http::{Request, Response, Transport};
use crate::secret::FakeStore;
use crate::service::{Opts, serve};

/// The fake server with Login Flow v2: approves at the first poll as
/// "me" with the app password the fake DAV takes.
fn with_login_v2(dav: Transport) -> Transport {
    Arc::new(move |req: Request| {
        let dav = dav.clone();
        Box::pin(async move {
            let ok = |body: String| {
                Ok(Response {
                    status: 200,
                    body,
                    ..Default::default()
                })
            };
            if req.url == format!("{BASE}/index.php/login/v2") {
                return ok(format!(
                    r#"{{"poll":{{"token":"t","endpoint":"{BASE}/login/v2/poll"}},"login":"{BASE}/login/v2/flow/x"}}"#
                ));
            }
            if req.url == format!("{BASE}/login/v2/poll") {
                return ok(format!(
                    r#"{{"server":"{BASE}","loginName":"me","appPassword":"fake-pw"}}"#
                ));
            }
            dav(req).await
        })
    })
}

fn nextcloud(name: &str, share: bool) -> CalendarAccountForm {
    CalendarAccountForm {
        kind: "nextcloud".into(),
        name: name.into(),
        url: BASE.into(),
        share,
        ..Default::default()
    }
}

fn add(req: &str, form: CalendarAccountForm) -> ClientMsg {
    ClientMsg::AccountAdd {
        req: req.into(),
        form,
    }
}

#[spectra_rt::test]
async fn use_share_or_keep_apart() {
    let t = tempfile::tempdir().unwrap();
    let sock = t.path().join("s-calendar");
    let conf = t.path().join("calendar.toml");
    std::fs::write(&conf, "").unwrap();
    let keyring = Arc::new(FakeStore::default());
    let secrets: Arc<dyn SecretStore> = keyring.clone();
    let dav = server();
    let src = Source::App(conf.clone());
    // <state>/spectra/calendar, the shared file in <state>/spectra.
    let state = t.path().join("spectra").join("calendar");
    let shared_file = t.path().join("spectra").join("accounts.json");
    let service = serve(Opts {
        socket: sock.clone(),
        deps: Box::new(move || crate::Deps {
            transport: with_login_v2(dav.transport()),
            secrets: secrets.clone(),
            clock: Arc::new(|| T0),
        }),
        source: Box::new(move || src.clone()),
        dir: state.clone(),
        shutdown: Box::pin(std::future::pending()),
    });
    let key = |k: &str| keyring.items.lock().unwrap().get(k).cloned();
    let check = async {
        let mut c = Client::connect(&sock).await;

        // No shared account yet: a Nextcloud sign-in kept apart is Calendar's
        // own, as before (its key the bare name; no shared file).
        assert_eq!(
            done(&mut c, add("a1", nextcloud("own", false))).await,
            Ok(())
        );
        let i = c
            .state(|i| acct(i, "own").is_some_and(|a| a.status == "ok"))
            .await;
        let a = acct(&i, "own").unwrap();
        assert_eq!((a.auth.as_str(), a.shared.as_str()), ("device", ""));
        assert_eq!(a.url, format!("{BASE}/remote.php/dav"));
        assert_eq!(key("own").as_deref(), Some("fake-pw"));
        assert!(!shared_file.exists());

        // Shared ("Let my other apps use this account"): the secret once at
        // spectra/nextcloud, the account in the shared file, Calendar's
        // account naming it.
        assert_eq!(
            done(&mut c, add("a2", nextcloud("cloud", true))).await,
            Ok(())
        );
        let i = c
            .state(|i| acct(i, "cloud").is_some_and(|a| a.status == "ok"))
            .await;
        let a = acct(&i, "cloud").unwrap();
        assert_eq!(
            (a.auth.as_str(), a.shared.as_str()),
            ("shared", "nextcloud")
        );
        assert_eq!(a.url, format!("{BASE}/remote.php/dav"));
        assert_eq!(key("spectra/nextcloud").as_deref(), Some("fake-pw"));
        assert_eq!(key("cloud"), None);
        let sf = shared::read(&shared_file).unwrap();
        let sh = sf.find("nextcloud").unwrap();
        assert_eq!((sh.url.as_str(), sh.user.as_str()), (BASE, "me"));
        assert!(
            !std::fs::read_to_string(&shared_file)
                .unwrap()
                .contains("fake-pw")
        );

        // "Use your Nextcloud account": no sign-in, done at once.
        let use_it = CalendarAccountForm {
            kind: "nextcloud".into(),
            name: "alice".into(),
            shared: Some("nextcloud".into()),
            ..Default::default()
        };
        assert_eq!(done(&mut c, add("a3", use_it.clone())).await, Ok(()));
        let i = c
            .state(|i| acct(i, "alice").is_some_and(|a| a.status == "ok"))
            .await;
        assert_eq!(i.signin.as_ref().map(|s| s.step.as_str()), Some("done"));
        assert_eq!(acct(&i, "alice").unwrap().auth, "shared");
        // A name taken, a shared account that isn't there.
        assert_eq!(done(&mut c, add("a4", use_it)).await, Err("taken".into()));
        let gone = CalendarAccountForm {
            kind: "nextcloud".into(),
            name: "bob".into(),
            shared: Some("nope".into()),
            ..Default::default()
        };
        assert_eq!(done(&mut c, add("a5", gone)).await, Err("no_shared".into()));

        // Sign out is the shared account's, everywhere: refused here.
        let out = ClientMsg::AccountLogout {
            req: "o1".into(),
            account: "alice".into(),
        };
        assert_eq!(done(&mut c, out).await, Err("shared".into()));
        // Remove from Calendar: the shared login stays.
        let rm = ClientMsg::AccountRemove {
            req: "r1".into(),
            account: "alice".into(),
        };
        assert_eq!(done(&mut c, rm).await, Ok(()));
        c.state(|i| acct(i, "alice").is_none()).await;
        assert_eq!(key("spectra/nextcloud").as_deref(), Some("fake-pw"));
        assert!(
            shared::read(&shared_file)
                .unwrap()
                .find("nextcloud")
                .is_some()
        );

        // Signed out everywhere (another app removed it): sign in needed;
        // Calendar's own Nextcloud login is untouched.
        shared::edit(&shared_file, |f| *f = SharedFile::default()).unwrap();
        let i = c
            .state(|i| acct(i, "cloud").is_some_and(|a| a.login == "needed"))
            .await;
        assert_eq!(acct(&i, "cloud").unwrap().auth, "shared");
        assert_eq!(acct(&i, "own").unwrap().login, "ok");
        // Its sign-in again can't run without the shared account.
        let again = ClientMsg::AccountLogin {
            req: "l1".into(),
            account: "cloud".into(),
            form: None,
        };
        assert_eq!(done(&mut c, again).await, Err("no_shared".into()));

        // Back (signed in again in another app): it syncs again.
        shared::edit(&shared_file, |f| {
            f.put(Shared::new("nextcloud", "nextcloud", BASE, "me"))
        })
        .unwrap()
        .unwrap();
        c.state(|i| acct(i, "cloud").is_some_and(|a| a.login == "ok" && a.status == "ok"))
            .await;

        // Its app password expired: signing in again here renews the
        // shared one (every app using it), never a key of Calendar's own.
        keyring
            .items
            .lock()
            .unwrap()
            .insert("spectra/nextcloud".into(), "old".into());
        let again = ClientMsg::AccountLogin {
            req: "l2".into(),
            account: "cloud".into(),
            form: None,
        };
        assert_eq!(done(&mut c, again).await, Ok(()));
        c.state(|i| i.signin.as_ref().is_some_and(|s| s.step == "done"))
            .await;
        assert_eq!(key("spectra/nextcloud").as_deref(), Some("fake-pw"));
        assert_eq!(key("cloud"), None);
        assert_eq!(shared::read(&shared_file).unwrap().accounts.len(), 1);

        c.send(&ClientMsg::Quit).await;
        c.until(|m| (m == ServerMsg::Bye).then_some(())).await;
    };
    let (served, ()) = spectra_rt::future::zip(service, check).await;
    served.unwrap();
}

//! `spectra calendar login <url>`: Nextcloud Login Flow v2 (the kit's
//! `flow::login_v2`) asks the server for a login page, opens it in the
//! browser (the user ran the command), waits until the user approved and
//! stores the app password in the keyring (the CLI then adds the account to
//! the app). It never writes the config file. Also `logout`, and
//! [`post`]: the calendar's HTTP as the flow's port (the app's sign-in runs
//! the same flow).

use std::fmt;
use std::sync::Arc;

pub use spectra_accounts::flow::login_v2::{Post, Reply, Sleep, V2Error, base_url, rt_sleep};
use spectra_accounts::flow::login_v2::{begin, wait};
pub use spectra_calendar_core::accounts::dav_url;

use crate::config::valid_name;
use crate::http::{NetError, Request, Transport};
use crate::secret::{SecretError, SecretStore};

/// The calendar's transport as the flow's `Post`: a form POST, no
/// credentials, redirects not followed (the transport never follows them).
pub fn post(t: Transport) -> Post {
    Arc::new(move |url: String, body: String| {
        let t = t.clone();
        Box::pin(async move {
            let mut r = Request::new("POST", url);
            r.content_type = Some("application/x-www-form-urlencoded");
            r.body = Some(body);
            let resp = t(r).await.map_err(|e| match e {
                NetError::Timeout => "timeout",
                NetError::Network(k) => k,
            })?;
            Ok(Reply {
                status: resp.status,
                body: resp.body,
            })
        })
    })
}

/// Opens the login page (`xdg-open`); tests pass a fake.
pub fn xdg_open(url: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| e.kind().to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginError {
    BadName,
    Flow(V2Error),
    Keyring(SecretError),
}

impl fmt::Display for LoginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName => f.write_str("--name must be 1-64 letters, digits, '.', '_' or '-'"),
            Self::Flow(e @ V2Error::NoFlow(_)) => write!(
                f,
                "{e}; for other servers set username and password_file or password_command"
            ),
            Self::Flow(e @ V2Error::TimedOut) => write!(f, "{e}; run it again"),
            Self::Flow(e) => e.fmt(f),
            Self::Keyring(e) => write!(
                f,
                "{e}: the app password was not stored; revoke it in Nextcloud (Security, Devices & sessions) and use password_file instead"
            ),
        }
    }
}

impl std::error::Error for LoginError {}

/// What `login` did, for the caller to print and keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoggedIn {
    pub name: String,
    pub user: String,
    /// The account's address: `<base>/remote.php/dav`.
    pub url: String,
    pub config: String,
}

/// The `[[calendar.accounts]]` lines for a login.
pub fn config_lines(name: &str, base: &str, user: &str) -> String {
    let q = |s: &str| toml_string(s);
    format!(
        "[calendar]\nenable = true\n\n[[calendar.accounts]]\nname = {}\nkind = \"caldav\"\nurl = {}\nusername = {}\n",
        q(name),
        q(&dav_url(base)),
        q(user)
    )
}

fn toml_string(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Runs the whole flow. `say` gets the lines for the user (the login URL,
/// progress); the app password and the poll token never reach it.
pub async fn login(
    post: &Post,
    store: &Arc<dyn SecretStore>,
    open: &(dyn Fn(&str) -> Result<(), String> + Sync),
    sleep: &Sleep,
    url: &str,
    name: &str,
    say: &mut (dyn FnMut(&str) + Send),
) -> Result<LoggedIn, LoginError> {
    if !valid_name(name) {
        return Err(LoginError::BadName);
    }
    let start = begin(post, url).await.map_err(LoginError::Flow)?;
    say(&format!(
        "Log in and allow access in the browser. If it did not open, open this:\n  {}",
        start.login
    ));
    if open(&start.login).is_err() {
        say("(could not start a browser)");
    }
    let done = wait(post, sleep, &start).await.map_err(LoginError::Flow)?;
    spectra_secret::store_new(store.as_ref(), name, &done.app_password)
        .await
        .map_err(LoginError::Keyring)?;
    let base = &start.base;
    Ok(LoggedIn {
        name: name.into(),
        config: config_lines(name, base, &done.user),
        url: dav_url(base),
        user: done.user,
    })
}

/// Deletes the stored app password; true when there was one.
pub async fn logout(store: &Arc<dyn SecretStore>, name: &str) -> Result<bool, LoginError> {
    if !valid_name(name) {
        return Err(LoginError::BadName);
    }
    store.delete(name).await.map_err(LoginError::Keyring)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::http::{NetError, Request, Response};
    use crate::secret::FakeStore;
    use std::time::Duration;

    const BASE: &str = "https://cloud.example.invalid";

    /// A fake Nextcloud: the poll answers 404 `pending` times, then the
    /// credentials. Records requests.
    fn server(pending: usize, endpoint: &str) -> (Transport, Arc<Mutex<Vec<Request>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let polls = Arc::new(AtomicUsize::new(0));
        let (l, endpoint) = (log.clone(), endpoint.to_string());
        let t: Transport = Arc::new(move |req: Request| {
            l.lock().unwrap().push(req.clone());
            let (polls, endpoint) = (polls.clone(), endpoint.clone());
            Box::pin(async move {
                let ok = |body: String| {
                    Ok::<_, NetError>(Response {
                        status: 200,
                        body,
                        ..Default::default()
                    })
                };
                if req.url == format!("{BASE}/index.php/login/v2") {
                    return ok(format!(
                        r#"{{"poll":{{"token":"fake+token/1","endpoint":"{endpoint}"}},"login":"{BASE}/login/v2/flow/abc"}}"#
                    ));
                }
                if req.url == endpoint {
                    if polls.fetch_add(1, Ordering::SeqCst) < pending {
                        return Ok(Response {
                            status: 404,
                            body: "[]".into(),
                            ..Default::default()
                        });
                    }
                    return ok(format!(
                        r#"{{"server":"{BASE}","loginName":"me","appPassword":"fake-app-password"}}"#
                    ));
                }
                Ok(Response {
                    status: 404,
                    ..Default::default()
                })
            })
        });
        (t, log)
    }

    fn no_sleep() -> Sleep {
        Arc::new(|_| Box::pin(async {}))
    }

    fn opener(seen: Arc<Mutex<Vec<String>>>) -> impl Fn(&str) -> Result<(), String> + Sync + Clone {
        move |u: &str| {
            seen.lock().unwrap().push(u.to_string());
            Ok(())
        }
    }

    #[spectra_rt::test]
    async fn stores_the_app_password_and_prints_config() {
        let (t, log) = server(2, &format!("{BASE}/login/v2/poll"));
        let fake = Arc::new(FakeStore::default());
        let store: Arc<dyn SecretStore> = fake.clone();
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut said = Vec::new();
        let got = login(
            &post(t.clone()),
            &store,
            &opener(opened.clone()),
            &no_sleep(),
            &format!("{BASE}/remote.php/dav/"),
            "cloud",
            &mut |s: &str| said.push(s.to_string()),
        )
        .await
        .unwrap();
        assert_eq!(got.user, "me");
        assert_eq!(
            got.config,
            format!(
                "[calendar]\nenable = true\n\n[[calendar.accounts]]\nname = \"cloud\"\nkind = \"caldav\"\nurl = \"{BASE}/remote.php/dav\"\nusername = \"me\"\n"
            )
        );
        assert_eq!(
            fake.items.lock().unwrap().get("cloud").map(String::as_str),
            Some("fake-app-password")
        );
        assert_eq!(
            *opened.lock().unwrap(),
            vec![format!("{BASE}/login/v2/flow/abc")]
        );
        let all = said.join("\n");
        assert!(all.contains("/login/v2/flow/abc"));
        assert!(!all.contains("fake-app-password") && !all.contains("fake+token"));
        assert!(!got.config.contains("fake-app-password"));
        let log = log.lock().unwrap();
        assert_eq!(log.len(), 4, "start and three polls");
        assert_eq!(log[1].body.as_deref(), Some("token=fake%2Btoken%2F1"));
        assert!(log.iter().all(|r| r.method == "POST" && r.auth.is_none()));
        // The printed lines are a valid config.
        let parsed: toml::Table = toml::from_str(&got.config).unwrap();
        let c: crate::Config =
            toml::from_str(&toml::to_string(&parsed["calendar"]).unwrap()).unwrap();
        c.validate().unwrap();
    }

    #[spectra_rt::test]
    async fn another_poll_origin_is_refused() {
        let (t, _) = server(0, "https://evil.example/poll");
        let store: Arc<dyn SecretStore> = Arc::new(FakeStore::default());
        let opened = Arc::new(Mutex::new(Vec::new()));
        let e = login(
            &post(t.clone()),
            &store,
            &opener(opened.clone()),
            &no_sleep(),
            BASE,
            "cloud",
            &mut |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(e, LoginError::Flow(V2Error::OtherOrigin));
        assert!(opened.lock().unwrap().is_empty());
    }

    #[spectra_rt::test]
    async fn gives_up_after_twenty_minutes() {
        let (t, log) = server(usize::MAX, &format!("{BASE}/login/v2/poll"));
        let store: Arc<dyn SecretStore> = Arc::new(FakeStore::default());
        let slept = Arc::new(Mutex::new(Duration::ZERO));
        let s2 = slept.clone();
        let sleep: Sleep = Arc::new(move |d| {
            *s2.lock().unwrap() += d;
            Box::pin(async {})
        });
        let e = login(
            &post(t.clone()),
            &store,
            &opener(Arc::default()),
            &sleep,
            BASE,
            "cloud",
            &mut |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(e, LoginError::Flow(V2Error::TimedOut));
        assert_eq!(
            *slept.lock().unwrap(),
            spectra_accounts::flow::login_v2::TIMEOUT
        );
        assert_eq!(log.lock().unwrap().len(), 1 + 400);
    }

    #[spectra_rt::test]
    async fn checks_name_url_and_keyring() {
        let (t, _) = server(0, &format!("{BASE}/login/v2/poll"));
        let ok: Arc<dyn SecretStore> = Arc::new(FakeStore::default());
        let o = opener(Arc::default());
        let run = |store: Arc<dyn SecretStore>, url: &'static str, name: &'static str| {
            let (t, o) = (t.clone(), o.clone());
            async move { login(&post(t), &store, &o, &no_sleep(), url, name, &mut |_| {}).await }
        };
        assert_eq!(run(ok.clone(), BASE, "a b").await, Err(LoginError::BadName));
        assert!(matches!(
            run(ok.clone(), "http://cloud.example.invalid", "c").await,
            Err(LoginError::Flow(V2Error::BadUrl(_)))
        ));
        assert!(matches!(
            run(ok.clone(), "https://other.example.invalid", "c").await,
            Err(LoginError::Flow(V2Error::NoFlow(_)))
        ));
        let locked: Arc<dyn SecretStore> = Arc::new(FakeStore {
            fail: Some(SecretError::Locked),
            ..Default::default()
        });
        assert_eq!(
            run(locked, BASE, "c").await,
            Err(LoginError::Keyring(SecretError::Locked))
        );
    }

    #[spectra_rt::test]
    async fn logout_deletes() {
        let fake = Arc::new(FakeStore::default());
        fake.items
            .lock()
            .unwrap()
            .insert("cloud".into(), "x".into());
        let store: Arc<dyn SecretStore> = fake.clone();
        assert_eq!(logout(&store, "cloud").await, Ok(true));
        assert_eq!(logout(&store, "cloud").await, Ok(false));
        assert!(fake.items.lock().unwrap().is_empty());
    }

    #[test]
    fn base_urls() {
        assert_eq!(base_url("https://c.example/"), "https://c.example");
        assert_eq!(
            base_url("https://c.example/nc/remote.php/dav/"),
            "https://c.example/nc"
        );
        assert_eq!(
            base_url("https://c.example/index.php/apps"),
            "https://c.example"
        );
        assert_eq!(toml_string("a\"b\\"), "\"a\\\"b\\\\\"");
    }
}

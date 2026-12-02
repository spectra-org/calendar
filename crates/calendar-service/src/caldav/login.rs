//! Nextcloud Login Flow v2: `spectra calendar login <url>` asks the
//! server for a login page, opens it in the browser, polls until the user
//! approved and stores the app password in the keyring (the CLI then adds
//! the account to the app). It never writes the config file. Also
//! `logout`. The flow's halves are in `flow` (the app's sign-in runs them
//! too).

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use spectra_rt::BoxFuture;

use crate::config::valid_name;
use crate::http::Transport;
use crate::secret::{SecretError, SecretStore};

pub mod flow;

/// Nextcloud drops a login flow after 20 minutes.
pub const TIMEOUT: Duration = Duration::from_secs(20 * 60);
pub const POLL_EVERY: Duration = Duration::from_secs(3);
/// Polls in `TIMEOUT`.
pub const POLLS: u64 = TIMEOUT.as_secs() / POLL_EVERY.as_secs();

/// A Nextcloud's DAV address from its base address.
pub fn dav_url(base: &str) -> String {
    format!("{base}/remote.php/dav")
}

/// Opens a URL in the browser (`xdg-open`); tests pass a fake.
pub type Opener = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;
pub type Sleep = Arc<dyn Fn(Duration) -> BoxFuture<'static, ()> + Send + Sync>;

pub fn xdg_open() -> Opener {
    Arc::new(|url: &str| {
        std::process::Command::new("xdg-open")
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(drop)
            .map_err(|e| e.kind().to_string())
    })
}

pub fn tokio_sleep() -> Sleep {
    Arc::new(|d| Box::pin(spectra_rt::time::sleep(d)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginError {
    BadName,
    BadUrl(String),
    /// The server did not start a flow (not a Nextcloud, or too old).
    NoFlow(String),
    /// The flow's poll address is on another server.
    OtherOrigin,
    TimedOut,
    Keyring(SecretError),
}

impl fmt::Display for LoginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName => f.write_str("--name must be 1-64 letters, digits, '.', '_' or '-'"),
            Self::BadUrl(e) => write!(f, "the url {e}"),
            Self::NoFlow(why) => write!(
                f,
                "the server did not start a Nextcloud login ({why}); for other servers set username and password_file or password_command"
            ),
            Self::OtherOrigin => f.write_str("the server named another address to poll; refused"),
            Self::TimedOut => f.write_str("no login within 20 minutes; run it again"),
            Self::Keyring(e) => write!(
                f,
                "{e}: the app password was not stored; revoke it in Nextcloud (Security, Devices & sessions) and use password_file instead"
            ),
        }
    }
}

impl std::error::Error for LoginError {}

/// The server's base address from what the user typed: no trailing slash,
/// nothing from `/remote.php` or `/index.php` on.
pub fn base_url(url: &str) -> String {
    let mut u = url.trim().trim_end_matches('/').to_string();
    for cut in ["/remote.php", "/index.php"] {
        if let Some(i) = u.find(cut) {
            u.truncate(i);
        }
    }
    u
}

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
        q(&format!("{base}/remote.php/dav")),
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
    transport: &Transport,
    store: &Arc<dyn SecretStore>,
    open: &Opener,
    sleep: &Sleep,
    url: &str,
    name: &str,
    say: &mut (dyn FnMut(&str) + Send),
) -> Result<LoggedIn, LoginError> {
    if !valid_name(name) {
        return Err(LoginError::BadName);
    }
    let start = flow::begin(transport, url).await?;
    say(&format!(
        "Log in and allow access in the browser. If it did not open, open this:\n  {}",
        start.login
    ));
    if open(&start.login).is_err() {
        say("(could not start a browser)");
    }
    for _ in 0..POLLS {
        sleep(POLL_EVERY).await;
        // None until the user approved.
        let Some(done) = flow::poll(transport, &start).await else {
            continue;
        };
        spectra_secret::store_new(store.as_ref(), name, &done.app_password)
            .await
            .map_err(LoginError::Keyring)?;
        let base = &start.base;
        return Ok(LoggedIn {
            name: name.into(),
            config: config_lines(name, base, &done.user),
            url: dav_url(base),
            user: done.user,
        });
    }
    Err(LoginError::TimedOut)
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

    fn opener(seen: Arc<Mutex<Vec<String>>>) -> Opener {
        Arc::new(move |u: &str| {
            seen.lock().unwrap().push(u.to_string());
            Ok(())
        })
    }

    #[spectra_rt::test]
    async fn stores_the_app_password_and_prints_config() {
        let (t, log) = server(2, &format!("{BASE}/login/v2/poll"));
        let fake = Arc::new(FakeStore::default());
        let store: Arc<dyn SecretStore> = fake.clone();
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut said = Vec::new();
        let got = login(
            &t,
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
            &t,
            &store,
            &opener(opened.clone()),
            &no_sleep(),
            BASE,
            "cloud",
            &mut |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(e, LoginError::OtherOrigin);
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
            &t,
            &store,
            &opener(Arc::default()),
            &sleep,
            BASE,
            "cloud",
            &mut |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(e, LoginError::TimedOut);
        assert_eq!(*slept.lock().unwrap(), TIMEOUT);
        assert_eq!(log.lock().unwrap().len(), 1 + 400);
    }

    #[spectra_rt::test]
    async fn checks_name_url_and_keyring() {
        let (t, _) = server(0, &format!("{BASE}/login/v2/poll"));
        let ok: Arc<dyn SecretStore> = Arc::new(FakeStore::default());
        let o = opener(Arc::default());
        let run = |store: Arc<dyn SecretStore>, url: &'static str, name: &'static str| {
            let (t, o) = (t.clone(), o.clone());
            async move { login(&t, &store, &o, &no_sleep(), url, name, &mut |_| {}).await }
        };
        assert_eq!(run(ok.clone(), BASE, "a b").await, Err(LoginError::BadName));
        assert!(matches!(
            run(ok.clone(), "http://cloud.example.invalid", "c").await,
            Err(LoginError::BadUrl(_))
        ));
        assert!(matches!(
            run(ok.clone(), "https://other.example.invalid", "c").await,
            Err(LoginError::NoFlow(_))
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

//! Nextcloud Login Flow v2's two halves: `begin` asks the server for a
//! login page, `poll` asks once whether
//! the user approved it there. The CLI (`login`) and the app's sign-in
//! (`crate::accounts::nextcloud`) run them.

use std::fmt;

use serde::Deserialize;

use super::{LoginError, base_url};
use crate::config::check_url;
use crate::dav::origin;
use crate::http::{Request, Transport};

#[derive(Deserialize)]
struct Poll {
    token: String,
    endpoint: String,
}

#[derive(Deserialize)]
struct Start {
    poll: Poll,
    login: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Done {
    login_name: String,
    app_password: String,
}

/// A started flow: the page to open (`login`), where to poll.
pub struct Flow {
    /// The server's base address (no `/remote.php/dav`).
    pub base: String,
    /// The login page for the browser.
    pub login: String,
    endpoint: String,
    body: String,
}

impl fmt::Debug for Flow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Flow({:?})", self.base)
    }
}

/// The user approved: their login name and a new app password.
pub struct Approved {
    pub user: String,
    pub app_password: String,
}

impl fmt::Debug for Approved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Approved({:?}, <hidden>)", self.user)
    }
}

fn form_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn post(url: &str, body: Option<String>) -> Request {
    let mut r = Request::new("POST", url);
    r.content_type = Some("application/x-www-form-urlencoded");
    r.body = Some(body.unwrap_or_default());
    r
}

/// Starts a flow at the server `url` names (any address of it).
pub async fn begin(transport: &Transport, url: &str) -> Result<Flow, LoginError> {
    let base = base_url(url);
    check_url(&base).map_err(LoginError::BadUrl)?;
    let resp = transport(post(&format!("{base}/index.php/login/v2"), None))
        .await
        .map_err(|e| LoginError::NoFlow(e.to_string()))?;
    if resp.status != 200 {
        return Err(LoginError::NoFlow(format!("HTTP {}", resp.status)));
    }
    let start: Start = serde_json::from_str(&resp.body)
        .map_err(|_| LoginError::NoFlow("unexpected reply".into()))?;
    if origin(&start.poll.endpoint) != origin(&base) {
        return Err(LoginError::OtherOrigin);
    }
    Ok(Flow {
        body: format!("token={}", form_encode(&start.poll.token)),
        endpoint: start.poll.endpoint,
        login: start.login,
        base,
    })
}

/// Asks once; `None` until the user approved (404) or on a hiccup.
pub async fn poll(transport: &Transport, f: &Flow) -> Option<Approved> {
    let r = transport(post(&f.endpoint, Some(f.body.clone())))
        .await
        .ok()?;
    if r.status != 200 {
        return None;
    }
    let d = serde_json::from_str::<Done>(&r.body).ok()?;
    Some(Approved {
        user: d.login_name,
        app_password: d.app_password,
    })
}

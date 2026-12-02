//! Test connection for the calendar, behind the kit's
//! `ConnectionTest`: nothing is saved. Nextcloud: its `status.php` says
//! what it is (the sign-in is the browser's, so `unchecked`); with a user
//! and password (CalDAV, or an account's own): the calendar home found
//! with them; without: one PROPFIND that must answer as WebDAV.

use std::time::Instant;

use spectra_accounts::check::{ConnectionTest, Outcome, Problem};
use spectra_accounts::flow::Form;
use spectra_rt::BoxFuture;

use crate::dav::{Dav, DavError};
use crate::http::{Auth, NetError, Request, Transport};
use crate::login::base_url;
use crate::xml;

pub struct CalDavTest {
    pub transport: Transport,
}

/// A network error as a kit problem.
pub fn net_problem(e: &NetError) -> Problem {
    match e {
        NetError::Timeout => Problem::Timeout,
        NetError::Network("DNS error") => Problem::Dns,
        NetError::Network("connection error") => Problem::Connection,
        NetError::Network("TLS error") => Problem::Tls,
        NetError::Network(_) => Problem::Network,
    }
}

/// A DAV error as a kit problem.
pub fn dav_problem(e: &DavError) -> Problem {
    match e {
        DavError::Auth => Problem::Auth,
        DavError::NotFound | DavError::NoCalendars => Problem::NotFound,
        DavError::BadReply => Problem::WrongKind,
        DavError::Net(n) => net_problem(n),
        DavError::Forbidden | DavError::Status(_) | DavError::Redirect | DavError::Conflict => {
            Problem::Server
        }
    }
}

#[derive(serde::Deserialize)]
struct Status {
    #[serde(default)]
    productname: Option<String>,
    #[serde(default)]
    versionstring: Option<String>,
}

impl CalDavTest {
    async fn nextcloud(&self, url: &str) -> Result<Option<String>, Problem> {
        let r = (self.transport)(Request::new("GET", format!("{}/status.php", base_url(url))))
            .await
            .map_err(|e| net_problem(&e))?;
        match r.status {
            200 => {}
            404 => return Err(Problem::NotFound),
            300..=399 | 401 => return Err(Problem::LoginPage),
            _ => return Err(Problem::Server),
        }
        let s: Status = serde_json::from_str(&r.body).map_err(|_| {
            if r.body.contains("<html") || r.body.contains("<form") {
                Problem::LoginPage
            } else {
                Problem::WrongKind
            }
        })?;
        let name = s.productname.unwrap_or_else(|| "Nextcloud".into());
        Ok(Some(match s.versionstring {
            Some(v) => format!("{name} {v}"),
            None => name,
        }))
    }

    /// No credentials: one PROPFIND must answer as WebDAV (a 401 counts).
    async fn dav_answers(&self, url: &str) -> Result<(), Problem> {
        let req = Request::new("PROPFIND", url).xml("0", xml::PROPFIND_PRINCIPAL);
        let r = (self.transport)(req).await.map_err(|e| net_problem(&e))?;
        match r.status {
            207 | 401 => Ok(()),
            404 => Err(Problem::NotFound),
            300..=399 => Err(Problem::LoginPage),
            200 if r.body.contains("<html") => Err(Problem::LoginPage),
            200..=299 => Err(Problem::WrongKind),
            _ => Err(Problem::Server),
        }
    }

    async fn run(&self, form: &Form) -> Result<Outcome, Problem> {
        let url = form.field("url").ok_or(Problem::BadUrl)?;
        crate::config::check_url(url).map_err(|_| Problem::BadUrl)?;
        let mut out = Outcome {
            ok: true,
            ..Default::default()
        };
        let nextcloud = form.kind == "nextcloud";
        if nextcloud {
            out.server = self.nextcloud(url).await?;
            out.details.insert("login_flow".into(), true.into());
        }
        match (form.field("username"), form.secret("password")) {
            (Some(user), Some(pw)) => {
                let dav_url = if nextcloud && !url.contains("/remote.php/dav") {
                    crate::login::dav_url(&base_url(url))
                } else {
                    url.to_string()
                };
                let auth = Auth {
                    user: user.into(),
                    password: pw.into(),
                };
                Dav::new(self.transport.clone(), Some(auth))
                    .discover(&dav_url)
                    .await
                    .map_err(|e| dav_problem(&e))?;
            }
            _ => {
                if !nextcloud {
                    self.dav_answers(url).await?;
                }
                out.warn = Some("unchecked".into());
            }
        }
        if out.server.is_none() {
            out.server = Some("CalDAV".into());
        }
        Ok(out)
    }
}

impl ConnectionTest for CalDavTest {
    fn test<'a>(&'a self, form: &'a Form) -> BoxFuture<'a, Outcome> {
        Box::pin(async move {
            let t = Instant::now();
            let mut o = self.run(form).await.unwrap_or_else(Outcome::failed);
            if o.ok {
                o.latency_ms = Some(t.elapsed().as_millis() as u64);
            }
            o
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dav::fake::*;

    fn form(kind: &str, url: &str, pw: Option<&str>) -> Form {
        let mut f = Form {
            kind: kind.into(),
            name: "work".into(),
            ..Default::default()
        };
        f.fields.insert("url".into(), url.into());
        if let Some(p) = pw {
            f.fields.insert("username".into(), "me".into());
            f.secrets.insert("password".into(), p.into());
        }
        f
    }

    #[spectra_rt::test]
    async fn caldav_with_and_without_a_password() {
        let t = CalDavTest {
            transport: nextcloud().transport(),
        };
        let url = format!("{BASE}/remote.php/dav/");
        let ok = t.test(&form("caldav", &url, Some("fake-pw"))).await;
        assert!(ok.ok && ok.warn.is_none(), "{ok:?}");
        assert_eq!(ok.server.as_deref(), Some("CalDAV"));
        let bad = t.test(&form("caldav", &url, Some("wrong"))).await;
        assert_eq!(bad.problem, Some(Problem::Auth));
        // No password: the server answers (401), the user is not checked.
        let un = t.test(&form("caldav", &url, None)).await;
        assert!(un.ok && un.warn.as_deref() == Some("unchecked"), "{un:?}");
        let plain = t
            .test(&form("caldav", "http://cal.example.invalid", None))
            .await;
        assert_eq!(plain.problem, Some(Problem::BadUrl));
    }

    #[spectra_rt::test]
    async fn nextcloud_says_what_it_is() {
        let s = std::sync::Arc::new(Server::default());
        let t = CalDavTest {
            transport: s.transport(),
        };
        // The fake answers 401 without the password: a login page in front.
        let r = t.test(&form("nextcloud", BASE, None)).await;
        assert_eq!(r.problem, Some(Problem::LoginPage));
        // A Nextcloud: status.php open to all, DAV behind the password.
        let dav = nextcloud().transport();
        let t = CalDavTest {
            transport: std::sync::Arc::new(move |req: Request| {
                if req.url == format!("{BASE}/status.php") {
                    return Box::pin(async {
                        Ok(crate::http::Response {
                            status: 200,
                            body: r#"{"installed":true,"versionstring":"30.0.2","productname":"Nextcloud"}"#.into(),
                            ..Default::default()
                        })
                    });
                }
                dav(req)
            }),
        };
        let r = t.test(&form("nextcloud", BASE, None)).await;
        assert!(r.ok, "{r:?}");
        assert_eq!(r.server.as_deref(), Some("Nextcloud 30.0.2"));
        assert_eq!(r.warn.as_deref(), Some("unchecked"));
        let r = t.test(&form("nextcloud", BASE, Some("fake-pw"))).await;
        assert!(r.ok && r.warn.is_none(), "{r:?}");
        let r = t.test(&form("nextcloud", BASE, Some("wrong"))).await;
        assert_eq!(r.problem, Some(Problem::Auth));
        assert_eq!(net_problem(&NetError::Network("TLS error")), Problem::Tls);
    }
}

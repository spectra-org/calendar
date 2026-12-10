//! Nextcloud's sign-in for the app: the kit's Login Flow v2 (`LoginV2`,
//! the one every app runs) over the calendar's HTTP. The browser step shows
//! the login page (the app opens it on the user's press), then the server
//! is polled until the user approved there (20 min at most) or Cancel.
//! What comes back: the app password (for the keyring), the login name and
//! the DAV address (`url`, from the server's base address).

use spectra_accounts::flow::login_v2::{LoginV2, base_url};
use spectra_accounts::flow::{FlowError, Form, Io, LoginFlow, Method, SignedIn};
use spectra_rt::BoxFuture;

use crate::http::Transport;
use crate::login::{Sleep, dav_url, post};

pub struct Nextcloud {
    pub flow: LoginV2,
}

impl Nextcloud {
    pub fn new(transport: Transport, sleep: Sleep) -> Self {
        Self {
            flow: LoginV2 {
                post: post(transport),
                sleep,
            },
        }
    }
}

/// A sign-in's base address (`url`) as the account's DAV address.
pub fn to_dav(mut s: SignedIn) -> SignedIn {
    if let Some(u) = s.fields.get("url").and_then(|u| u.as_str()) {
        let dav = dav_url(&base_url(u));
        s.fields.insert("url".into(), dav.into());
    }
    s
}

/// A sign-in's DAV address back to the server's base (the shared account's).
pub fn to_base(mut s: SignedIn) -> SignedIn {
    if let Some(u) = s.fields.get("url").and_then(|u| u.as_str()) {
        let base = base_url(u);
        s.fields.insert("url".into(), base.into());
    }
    s
}

impl LoginFlow for Nextcloud {
    fn methods(&self) -> Vec<Method> {
        self.flow.methods()
    }

    fn run<'a>(&'a self, form: Form, io: &'a mut Io) -> BoxFuture<'a, Result<SignedIn, FlowError>> {
        Box::pin(async move { self.flow.run(form, io).await.map(to_dav) })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::http::{NetError, Request, Response};
    use spectra_accounts::flow::Step;

    const BASE: &str = "https://cloud.example.invalid";

    /// Approves after `pending` polls.
    fn server(pending: usize) -> Transport {
        let polls = Arc::new(Mutex::new(0usize));
        Arc::new(move |req: Request| {
            let polls = polls.clone();
            Box::pin(async move {
                let ok = |status: u16, body: &str| {
                    Ok::<_, NetError>(Response {
                        status,
                        body: body.into(),
                        ..Default::default()
                    })
                };
                if req.url == format!("{BASE}/index.php/login/v2") {
                    return ok(
                        200,
                        &format!(
                            r#"{{"poll":{{"token":"t","endpoint":"{BASE}/login/v2/poll"}},"login":"{BASE}/login/v2/flow/abc"}}"#
                        ),
                    );
                }
                let mut n = polls.lock().unwrap();
                *n += 1;
                if *n <= pending {
                    return ok(404, "[]");
                }
                ok(
                    200,
                    r#"{"server":"x","loginName":"anna","appPassword":"fake-app-pw"}"#,
                )
            })
        })
    }

    fn flow(t: Transport) -> Nextcloud {
        Nextcloud::new(t, Arc::new(|_| Box::pin(async {})))
    }

    fn form(url: &str) -> Form {
        let mut f = Form {
            kind: "nextcloud".into(),
            name: "cloud".into(),
            ..Default::default()
        };
        f.fields.insert("url".into(), url.into());
        f
    }

    #[test]
    fn dav_and_base_addresses() {
        let mut s = SignedIn::default();
        s.fields
            .insert("url".into(), "https://c.example/nc/".into());
        let d = to_dav(s);
        assert_eq!(d.fields["url"], "https://c.example/nc/remote.php/dav");
        assert_eq!(to_base(d).fields["url"], "https://c.example/nc");
    }

    #[spectra_rt::test]
    async fn shows_the_page_then_brings_the_app_password() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        let (mut io, _tx) = Io::new(move |st| s.lock().unwrap().push(st));
        let got = flow(server(2))
            .run(form(&format!("{BASE}/remote.php/dav/")), &mut io)
            .await
            .unwrap();
        assert_eq!(got.secrets, vec![(None, "fake-app-pw".to_string())]);
        assert_eq!(got.fields["username"], "anna");
        assert_eq!(got.fields["url"], format!("{BASE}/remote.php/dav"));
        assert!(seen.lock().unwrap().contains(&Step::Browser {
            url: format!("{BASE}/login/v2/flow/abc"),
            redirect: None,
            paste: false
        }));
    }

    #[spectra_rt::test]
    async fn cancel_ends_it_and_bad_addresses_are_refused() {
        let (mut io, tx) = Io::new(|_| {});
        tx.send(spectra_accounts::flow::Input::Cancel).unwrap();
        let e = flow(server(usize::MAX))
            .run(form(BASE), &mut io)
            .await
            .unwrap_err();
        assert_eq!(e, FlowError::CANCELLED);
        let (mut io, _tx) = Io::new(|_| {});
        let e = flow(server(0))
            .run(form("http://cloud.example.invalid"), &mut io)
            .await
            .unwrap_err();
        assert_eq!(e, FlowError("bad_url"));
    }
}

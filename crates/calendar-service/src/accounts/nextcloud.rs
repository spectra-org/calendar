//! Nextcloud's sign-in for the app, behind the kit's `LoginFlow`:
//! Login Flow v2 (`caldav::login::flow`). The browser step shows the login
//! page (the app opens it), then the server is polled every 3 s until the
//! user approved there (20 min at most) or Cancel. What comes back: the
//! app password (for the keyring), the login name and the DAV address.

use spectra_accounts::flow::{FlowError, Form, Io, LoginFlow, Method, SignedIn, Step};
use spectra_rt::BoxFuture;

use crate::http::Transport;
use crate::login::{LoginError, POLL_EVERY, POLLS, Sleep, dav_url, flow};

pub struct Nextcloud {
    pub transport: Transport,
    pub sleep: Sleep,
}

/// A failed start, as a kind the app words.
pub fn kind(e: &LoginError) -> &'static str {
    match e {
        LoginError::BadName => "bad_name",
        LoginError::BadUrl(_) => "bad_url",
        LoginError::NoFlow(_) => "no_flow",
        LoginError::OtherOrigin => "other_origin",
        LoginError::TimedOut => "timed_out",
        LoginError::Keyring(_) => "keyring",
    }
}

impl LoginFlow for Nextcloud {
    fn methods(&self) -> Vec<Method> {
        vec![Method::Device]
    }

    fn run<'a>(&'a self, form: Form, io: &'a mut Io) -> BoxFuture<'a, Result<SignedIn, FlowError>> {
        Box::pin(async move {
            io.show(Step::Checking);
            let url = form.field("url").unwrap_or_default();
            let f = flow::begin(&self.transport, url)
                .await
                .map_err(|e| FlowError(kind(&e)))?;
            io.show(Step::Browser {
                url: f.login.clone(),
                redirect: None,
                paste: false,
            });
            for _ in 0..POLLS {
                // Cancel (or the app gone) ends it; other answers mean nothing here.
                spectra_rt::select! {
                    r = io.next() => { r?; continue; },
                    () = (self.sleep)(POLL_EVERY) => {},
                }
                if let Some(done) = flow::poll(&self.transport, &f).await {
                    let mut fields = spectra_accounts::Fields::new();
                    fields.insert("url".into(), dav_url(&f.base).into());
                    fields.insert("username".into(), done.user.into());
                    return Ok(SignedIn {
                        secrets: vec![(None, done.app_password)],
                        fields,
                        server: Some("Nextcloud".into()),
                    });
                }
            }
            Err(FlowError("timed_out"))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::http::{NetError, Request, Response};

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
        Nextcloud {
            transport: t,
            sleep: Arc::new(|_| Box::pin(async {})),
        }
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

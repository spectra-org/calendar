//! A CalDAV account's sign-in for the app, behind the kit's
//! `LoginFlow`: the user and password from the form, checked by finding
//! the calendar home with them (a PROPFIND); the password goes to the
//! keyring. Also Nextcloud with an app password typed in.

use spectra_accounts::flow::{FlowError, Form, Io, LoginFlow, Method, SignedIn, Step};
use spectra_rt::BoxFuture;

use crate::dav::Dav;
use crate::http::{Auth, Transport};

pub struct Password {
    pub transport: Transport,
}

impl LoginFlow for Password {
    fn methods(&self) -> Vec<Method> {
        vec![Method::Password]
    }

    fn run<'a>(&'a self, form: Form, io: &'a mut Io) -> BoxFuture<'a, Result<SignedIn, FlowError>> {
        Box::pin(async move {
            io.show(Step::Checking);
            let url = form.field("url").ok_or(FlowError("empty"))?;
            crate::config::check_url(url).map_err(|_| FlowError("bad_url"))?;
            let user = form.field("username").ok_or(FlowError("empty"))?;
            let password = form.secret("password").ok_or(FlowError("empty"))?;
            let dav = Dav::new(
                self.transport.clone(),
                Some(Auth {
                    user: user.into(),
                    password: password.into(),
                }),
            );
            dav.discover(url).await.map_err(|e| FlowError(e.kind()))?;
            Ok(SignedIn {
                secrets: vec![(None, password.to_string())],
                fields: Default::default(),
                server: Some("CalDAV".into()),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dav::fake::*;

    fn form(pw: &str) -> Form {
        let mut f = Form {
            kind: "caldav".into(),
            name: "work".into(),
            ..Default::default()
        };
        f.fields
            .insert("url".into(), format!("{BASE}/remote.php/dav"));
        f.fields.insert("username".into(), "me".into());
        f.secrets.insert("password".into(), pw.into());
        f
    }

    #[spectra_rt::test]
    async fn checks_the_password_with_the_server() {
        let p = Password {
            transport: nextcloud().transport(),
        };
        let (mut io, _tx) = Io::new(|_| {});
        let ok = p.run(form("fake-pw"), &mut io).await.unwrap();
        assert_eq!(ok.secrets, vec![(None, "fake-pw".to_string())]);
        assert_eq!(
            p.run(form("wrong"), &mut io).await.unwrap_err(),
            FlowError("auth")
        );
        assert_eq!(
            p.run(form(""), &mut io).await.unwrap_err(),
            FlowError("empty")
        );
    }
}

//! The accounts page's actions, each answered `calendar_done`: add
//! (its sign-in starts), test, sign in (again), answer, cancel, sign out,
//! remove. A finished sign-in keeps the password in the keyring and a new
//! account in accounts.json; nothing ever goes to the config.

use std::sync::Arc;

use spectra_accounts::flow::{Form, Input, LoginFlow};
use spectra_accounts::store::{self, Stored};
use spectra_accounts::{Fields, Login, Source as From};
use spectra_calendar_core::accounts as core;
use spectra_calendar_core::config::{check_url, valid_name};
use spectra_calendar_core::model::{CalendarAccountForm, CalendarCheck};
use spectra_calendar_core::protocol::{ClientMsg, ServerMsg};
use spectra_rt::sync::mpsc::UnboundedSender;

use super::actor::{Actor, Msg, Pending};
use super::nextcloud::Nextcloud;
use super::password::Password;
use super::test::CalDavTest;
use crate::hub::Event;
use crate::login::base_url;

type Res = Result<(), &'static str>;

/// The kit's form from the page's.
fn kit_form(f: &CalendarAccountForm, name: &str, url: &str, user: Option<&str>) -> Form {
    let mut k = Form {
        kind: f.kind.clone(),
        name: name.into(),
        ..Default::default()
    };
    k.fields.insert("url".into(), url.into());
    if let Some(u) = user.filter(|u| !u.trim().is_empty()) {
        k.fields.insert("username".into(), u.trim().into());
    }
    if let Some(p) = f.password.as_deref().filter(|p| !p.is_empty()) {
        k.secrets.insert("password".into(), p.into());
    }
    k
}

impl Actor {
    pub(super) async fn on_request(&mut self, m: ClientMsg, out: &UnboundedSender<ServerMsg>) {
        let (req, r) = match m {
            ClientMsg::AccountAdd { req, form } => (req, self.add(&form).await),
            ClientMsg::AccountTest { req, account, form } => (req, self.test(account, form).await),
            ClientMsg::AccountLogin { req, account, form } => (req, self.login(&account, form)),
            ClientMsg::AccountAnswer {
                req,
                address,
                code,
                field,
                secret,
            } => {
                let i = match (address, code, field.zip(secret)) {
                    (Some(a), _, _) => Some(Input::Paste(a)),
                    (_, Some(c), _) => Some(Input::Code(c)),
                    (_, _, Some((field, value))) => Some(Input::Secret { field, value }),
                    _ => None,
                };
                let r = match (&self.running, i) {
                    (Some(x), Some(i)) => x.run.answer(i).then_some(()).ok_or("bad_request"),
                    _ => Err("bad_request"),
                };
                (req, r)
            }
            ClientMsg::AccountCancel { req } => {
                // Dropping the run cancels it.
                self.running = None;
                self.signin = None;
                (req, Ok(()))
            }
            ClientMsg::AccountLogout { req, account } => (req, self.logout(&account).await),
            ClientMsg::AccountRemove { req, account } => (req, self.remove(&account).await),
            _ => return,
        };
        let _ = out.send(ServerMsg::CalendarDone {
            req,
            ok: r.is_ok(),
            error: r.err().map(Into::into),
        });
    }

    pub(super) fn flow(&self, nextcloud: bool) -> Arc<dyn LoginFlow> {
        if nextcloud {
            Arc::new(Nextcloud::new(
                self.ctx.transport.clone(),
                self.ctx.sleep.clone(),
            ))
        } else {
            Arc::new(Password {
                transport: self.ctx.transport.clone(),
            })
        }
    }

    async fn add(&mut self, f: &CalendarAccountForm) -> Res {
        let name = f.name.trim();
        let nextcloud = match f.kind.as_str() {
            "nextcloud" => true,
            "caldav" => false,
            _ => return Err("bad_kind"),
        };
        if !valid_name(name) {
            return Err("bad_name");
        }
        if self.find(name).is_some() {
            return Err("taken");
        }
        if let Some(n) = f.shared.as_deref().filter(|n| !n.is_empty()) {
            if !nextcloud {
                return Err("bad_kind");
            }
            return self.add_using_shared(name, n).await;
        }
        let url = if nextcloud {
            base_url(&f.url)
        } else {
            f.url.trim().to_string()
        };
        check_url(&url).map_err(|_| "bad_url")?;
        let user = f
            .username
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty());
        if !nextcloud && (user.is_none() || f.password.as_deref().unwrap_or("").is_empty()) {
            return Err("empty");
        }
        // Nextcloud with a password typed in (an app password): checked as CalDAV.
        let device = nextcloud && f.password.as_deref().unwrap_or("").is_empty();
        let form = kit_form(f, name, &url, user);
        let pending = if device && f.share {
            // The shared account's fields come with the sign-in.
            Pending::AddShared {
                add: Stored {
                    name: name.into(),
                    kind: "caldav".into(),
                    adopted: false,
                    fields: Fields::new(),
                },
                form: form.clone(),
            }
        } else {
            let mut fields = Fields::new();
            fields.insert("url".into(), url.clone().into());
            if let Some(u) = user {
                fields.insert("username".into(), u.into());
            }
            Pending::Add(Stored {
                name: name.into(),
                kind: "caldav".into(),
                adopted: false,
                fields,
            })
        };
        self.start(self.flow(device), form, pending);
        Ok(())
    }

    fn login(&mut self, name: &str, f: Option<CalendarAccountForm>) -> Res {
        let (a, c) = self.find(name).ok_or("not_found")?;
        if let Some(sh) = &c.shared {
            let shared = sh.name.clone();
            return self.login_shared(name, shared);
        }
        if core::auth_of(c) == "file" {
            return Err("not_keyring");
        }
        let f = f.unwrap_or_default();
        let device = core::is_nextcloud(&c.url) && f.password.as_deref().unwrap_or("").is_empty();
        let user = f.username.clone().or(c.username.clone());
        if !device && (user.is_none() || f.password.as_deref().unwrap_or("").is_empty()) {
            return Err("empty");
        }
        let form = kit_form(&f, name, &c.url.clone(), user.as_deref());
        let pending = Pending::Again {
            name: name.into(),
            app: a.source == From::App,
        };
        self.start(self.flow(device), form, pending);
        Ok(())
    }

    async fn test(&mut self, account: Option<String>, f: Option<CalendarAccountForm>) -> Res {
        let form = match (account, f) {
            (_, Some(f)) => {
                let url = if f.kind == "nextcloud" {
                    base_url(&f.url)
                } else {
                    f.url.trim().to_string()
                };
                kit_form(&f, f.name.trim(), &url, f.username.as_deref())
            }
            (Some(name), None) => {
                let (_, c) = self.find(&name).ok_or("not_found")?.clone();
                let mut k = Form {
                    kind: core::kind_of(&c).into(),
                    name,
                    ..Default::default()
                };
                k.fields.insert("url".into(), c.url.clone());
                if let Ok(p) = crate::secret::password(&c, &self.ctx.secrets).await {
                    k.fields.insert(
                        "username".into(),
                        c.username.clone().unwrap_or(c.name.clone()),
                    );
                    k.secrets.insert("password".into(), p);
                }
                k
            }
            (None, None) => return Err("bad_request"),
        };
        self.check_round += 1;
        let round = self.check_round;
        self.check = Some(CalendarCheck {
            account: form.name.clone(),
            step: "checking".into(),
            ..Default::default()
        });
        let (t, tx) = (self.ctx.transport.clone(), self.tx.clone());
        spectra_rt::spawn(async move {
            use spectra_accounts::check::ConnectionTest;
            let o = CalDavTest { transport: t }.test(&form).await;
            let v = o.view(&form.name);
            let _ = tx.send(Msg::Checked(
                round,
                CalendarCheck {
                    account: v.account,
                    step: v.step,
                    ok: v.ok,
                    warn: v.warn,
                    server: v.server,
                    latency_ms: v.latency_ms,
                    problem: v.problem,
                },
            ));
        });
        Ok(())
    }

    async fn logout(&mut self, name: &str) -> Res {
        let (_, c) = self.find(name).ok_or("not_found")?;
        // Signing out the shared account is everywhere: not from here.
        if c.shared.is_some() {
            return Err("shared");
        }
        if core::auth_of(c) == "file" {
            return Err("not_keyring");
        }
        self.ctx
            .secrets
            .delete(super::key(name))
            .await
            .map_err(|_| "keyring")?;
        eprintln!("calendar: {name} signed out");
        self.logins.insert(name.into(), Login::Needed);
        self.ctx.bus.publish(Event::CalendarSync);
        Ok(())
    }

    async fn remove(&mut self, name: &str) -> Res {
        let (a, c) = self.find(name).ok_or("not_found")?;
        if a.source == From::Config {
            return Err("in_config");
        }
        // One using the shared account leaves it signed in for the others.
        let own_login = c.shared.is_none();
        let file = core::file(&self.ctx.dir);
        store::edit(&file, |s| s.remove(name)).map_err(|_| "store")?;
        if own_login {
            let _ = self.ctx.secrets.delete(super::key(name)).await;
        }
        for f in crate::cache::load_all(&self.ctx.dir) {
            if f.account == name {
                crate::cache::remove(&self.ctx.dir, &f.account, &f.id);
            }
        }
        eprintln!("calendar: {name} removed");
        self.reload().await;
        (self.ctx.changed)();
        Ok(())
    }
}

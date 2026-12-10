//! The accounts side of the service: one task that holds the merged
//! accounts (config + accounts.json), whether each can sign in, the running
//! sign-in and the last test; it answers the `account_*` requests
//! (`actions`) and publishes its part of the state on the bus. It writes
//! accounts.json and says so (`changed`): the service then restarts the
//! calendar loop with the new accounts.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use spectra_accounts::flow::run::Run;
use spectra_accounts::flow::{FlowError, Form, SignedIn, Step};
use spectra_accounts::secret;
use spectra_accounts::shared::{self, SharedFile};
use spectra_accounts::store::{self, Stored};
use spectra_accounts::{Login, Source as From};
use spectra_calendar_core::accounts::{self as core, Unusable};
use spectra_calendar_core::config::{Account, Config};
use spectra_calendar_core::model::{CalendarAccountInfo, CalendarCheck, CalendarSignIn};
use spectra_calendar_core::protocol::{ClientMsg, ServerMsg};
use spectra_rt::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::view::AccountsState;
use crate::SecretStore;
use crate::http::Transport;
use crate::hub::{Bus, Event};
use crate::login::Sleep;

pub struct Ctx {
    /// The state dir (accounts.json, the cache).
    pub dir: PathBuf,
    pub transport: Transport,
    pub secrets: Arc<dyn SecretStore>,
    /// Between Login Flow v2 polls.
    pub sleep: Sleep,
    pub bus: Bus,
    /// accounts.json was written: reload now.
    pub changed: Box<dyn Fn() + Send + Sync>,
}

pub enum Msg {
    Request {
        msg: ClientMsg,
        out: UnboundedSender<ServerMsg>,
    },
    /// The config (re)loaded, or accounts.json changed.
    Reload {
        cfg: Config,
        managed_by: String,
    },
    Step(u64, Step),
    Done(u64, Result<SignedIn, FlowError>),
    Checked(u64, CalendarCheck),
}

#[derive(Clone)]
pub struct Handle {
    pub tx: UnboundedSender<Msg>,
}

impl Handle {
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
    }
}

/// What a finished sign-in is for.
pub(super) enum Pending {
    /// A new account: kept once signed in.
    Add(Stored),
    /// A new account whose sign-in also becomes the shared account the
    /// other apps can use ("Let my other apps use this account").
    AddShared { add: Stored, form: Form },
    /// One there already signs in (again); `app`: added in the app.
    Again { name: String, app: bool },
    /// One using the shared account `shared` signs that one in again (its
    /// app password expired): every app using it is signed in again.
    AgainShared {
        name: String,
        shared: String,
        form: Form,
    },
}

pub(super) struct Running {
    pub round: u64,
    pub pending: Pending,
    pub run: Run,
}

pub(super) struct Actor {
    pub ctx: Ctx,
    pub tx: UnboundedSender<Msg>,
    pub cfg: Config,
    pub managed_by: String,
    /// Merged, in order: (the kit's view of it, the calendar account).
    pub list: Vec<(spectra_accounts::Account, Account)>,
    pub logins: BTreeMap<String, Login>,
    pub running: Option<Running>,
    pub signin: Option<CalendarSignIn>,
    pub check: Option<CalendarCheck>,
    pub round: u64,
    pub check_round: u64,
    /// The shared accounts file, as last read.
    pub shared: SharedFile,
    last: Option<AccountsState>,
}

pub fn spawn(ctx: Ctx, cfg: Config, managed_by: String) -> Handle {
    let (tx, rx) = mpsc::unbounded_channel();
    let a = Actor {
        ctx,
        tx: tx.clone(),
        cfg,
        managed_by,
        list: Vec::new(),
        logins: BTreeMap::new(),
        running: None,
        signin: None,
        check: None,
        round: 0,
        check_round: 0,
        shared: SharedFile::default(),
        last: None,
    };
    spectra_rt::spawn(a.serve(rx));
    Handle { tx }
}

impl Actor {
    async fn serve(mut self, mut rx: UnboundedReceiver<Msg>) {
        self.reload().await;
        self.publish();
        while let Some(m) = rx.recv().await {
            match m {
                Msg::Request { msg, out } => self.on_request(msg, &out).await,
                Msg::Reload { cfg, managed_by } => {
                    self.cfg = cfg;
                    self.managed_by = managed_by;
                    self.reload().await;
                }
                Msg::Step(r, s) => {
                    if self.running.as_ref().is_some_and(|x| x.round == r)
                        && let Some(v) = &mut self.signin
                    {
                        v.apply(&s);
                    }
                }
                Msg::Done(r, out) => self.on_done(r, out).await,
                Msg::Checked(r, c) => {
                    if r == self.check_round {
                        self.check = Some(c);
                    }
                }
            }
            self.publish();
        }
    }

    /// The merged list again, and who can sign in.
    pub(super) async fn reload(&mut self) {
        let s = store::load(&core::file(&self.ctx.dir), "calendar");
        self.shared = shared::load(&core::shared_file(&self.ctx.dir), "calendar");
        let sf = &self.shared;
        self.list = core::merged(&self.cfg, &s)
            .into_iter()
            .filter_map(|a| {
                let c = match core::resolve(&a, sf) {
                    Ok(c) => c,
                    // Listed, to sign in again or remove.
                    Err(Unusable::SharedGone(n)) => gone(&a, &n)?,
                    Err(Unusable::Invalid) => return None,
                };
                Some((a, c))
            })
            .collect();
        let mut logins = BTreeMap::new();
        for (a, c) in &self.list {
            let l = if c.shared.is_some() {
                secret::account_login(core::APP, a, "password", sf, &self.ctx.secrets).await
            } else if core::auth_of(c) == "file" {
                Ok(Login::Ok)
            } else {
                match self.ctx.secrets.get(super::key(&c.name)).await {
                    Ok(Some(p)) if !p.is_empty() => Ok(Login::Ok),
                    Ok(_) => Ok(Login::Needed),
                    Err(e) => Err(e),
                }
            };
            // A locked keyring is no "Sign in needed": the sync says.
            logins.insert(c.name.clone(), l.unwrap_or(Login::Ok));
        }
        self.logins = logins;
    }

    pub(super) fn find(&self, name: &str) -> Option<&(spectra_accounts::Account, Account)> {
        self.list.iter().find(|(a, _)| a.name == name)
    }

    fn state(&self) -> AccountsState {
        let accounts = self
            .list
            .iter()
            .map(|(a, c)| {
                let managed = a.source == From::Config;
                CalendarAccountInfo {
                    name: a.name.clone(),
                    kind: core::kind_of(c).into(),
                    host: spectra_accounts::wire::host(&c.url),
                    url: c.url.clone(),
                    auth: core::auth_of(c).into(),
                    source: a.source.as_str().into(),
                    locked: if managed {
                        a.locked.clone()
                    } else {
                        Vec::new()
                    },
                    managed_by: if managed {
                        self.managed_by.clone()
                    } else {
                        String::new()
                    },
                    adopted: a.adopted,
                    login: self
                        .logins
                        .get(&a.name)
                        .copied()
                        .unwrap_or(Login::Ok)
                        .as_str()
                        .into(),
                    web_url: c.web_url(),
                    shared: a.shared().unwrap_or_default().into(),
                    ..Default::default()
                }
            })
            .collect();
        AccountsState {
            accounts,
            signin: self.signin.clone(),
            check: self.check.clone(),
        }
    }

    fn publish(&mut self) {
        let s = self.state();
        if self.last.as_ref() != Some(&s) {
            self.ctx
                .bus
                .publish(Event::AccountsChanged(Arc::new(s.clone())));
            self.last = Some(s);
        }
    }

    /// Starts a sign-in (the one before is cancelled).
    pub(super) fn start(
        &mut self,
        flow: Arc<dyn spectra_accounts::flow::LoginFlow>,
        form: Form,
        pending: Pending,
    ) {
        self.round += 1;
        let round = self.round;
        let (a, b) = (self.tx.clone(), self.tx.clone());
        self.signin = Some(CalendarSignIn {
            account: form.name.clone(),
            step: "checking".into(),
            ..Default::default()
        });
        let run = spectra_accounts::flow::run::start(
            flow,
            form,
            round,
            move |r, s| {
                let _ = a.send(Msg::Step(r, s));
            },
            move |r, out| {
                let _ = b.send(Msg::Done(r, out));
            },
        );
        self.running = Some(Running {
            round,
            pending,
            run,
        });
    }
}

/// An account whose shared account is gone, as the list shows it: no
/// server, "Sign in needed" (the shared name kept, its login gone).
fn gone(a: &spectra_accounts::Account, shared_name: &str) -> Option<Account> {
    let mut b = a.clone();
    b.fields.remove(spectra_accounts::SHARED);
    b.fields.insert("url".into(), "".into());
    let mut c: Account = b.to().ok()?;
    c.url.clear();
    c.username = None;
    c.password_file = None;
    c.password_command = None;
    c.shared = Some(spectra_accounts::Shared {
        name: shared_name.into(),
        kind: core::SHARED_KIND.into(),
        ..Default::default()
    });
    Some(c)
}

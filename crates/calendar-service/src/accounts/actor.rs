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
use spectra_accounts::store::{self, Stored};
use spectra_accounts::{Login, Source as From};
use spectra_calendar_core::accounts as core;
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
    /// One there already signs in (again); `app`: added in the app.
    Again { name: String, app: bool },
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
        self.list = core::merged(&self.cfg, &s)
            .into_iter()
            .filter_map(|a| a.to::<Account>().ok().map(|c| (a, c)))
            .collect();
        let mut logins = BTreeMap::new();
        for (_, c) in &self.list {
            let l = if core::auth_of(c) == "file" {
                Login::Ok
            } else {
                match self.ctx.secrets.get(super::key(&c.name)).await {
                    Ok(Some(p)) if !p.is_empty() => Login::Ok,
                    Ok(_) => Login::Needed,
                    // A locked keyring is no "Sign in needed": the sync says.
                    Err(_) => Login::Ok,
                }
            };
            logins.insert(c.name.clone(), l);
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

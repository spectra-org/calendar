//! A finished sign-in: the password to the keyring (under the
//! account's name), a new account to accounts.json, or what
//! the sign-in learned onto an app account; one the user shared goes to the
//! shared accounts (its secret at `spectra/<shared name>`); then the
//! calendar syncs.

use spectra_accounts::flow::share::keep_shared;
use spectra_accounts::flow::{FlowError, SignedIn, Step};
use spectra_accounts::store;
use spectra_accounts::{Fields, Login, SHARED};
use spectra_calendar_core::accounts as core;

use super::actor::{Actor, Pending};
use super::nextcloud::to_base;
use crate::hub::Event;

type Res = Result<(), &'static str>;

impl Actor {
    pub(super) async fn on_done(&mut self, round: u64, r: Result<SignedIn, FlowError>) {
        let Some(running) = self.running.take_if(|x| x.round == round) else {
            return;
        };
        let name = self
            .signin
            .as_ref()
            .map(|s| s.account.clone())
            .unwrap_or_default();
        let kept = match r {
            Err(e) => Err(e.0),
            Ok(signed) => self
                .keep(running.pending, &signed)
                .await
                .map(|()| signed.server),
        };
        let step = match kept {
            Ok(server) => {
                eprintln!("calendar: {name} signed in");
                Step::Done { server }
            }
            Err(kind) => {
                eprintln!("calendar: sign-in of {name} failed: {kind}");
                Step::Error { kind: kind.into() }
            }
        };
        if let Some(v) = &mut self.signin {
            v.apply(&step);
        }
    }

    /// The password to the keyring; a new account to accounts.json, or
    /// what the sign-in learned onto an app account.
    async fn keep(&mut self, p: Pending, signed: &SignedIn) -> Res {
        let pw = signed
            .secrets
            .iter()
            .find(|(part, _)| part.is_none())
            .map(|(_, s)| s.as_str())
            .ok_or("auth")?;
        let file = core::file(&self.ctx.dir);
        match p {
            Pending::Add(mut a) => {
                // The name first: nothing reaches the keyring for a taken one.
                if self.find(&a.name).is_some() {
                    return Err("taken");
                }
                self.ctx
                    .secrets
                    .set(super::key(&a.name), pw)
                    .await
                    .map_err(|_| "keyring")?;
                a.fields.extend(signed.fields.clone());
                store::edit(&file, |s| s.add(a)).map_err(|_| "store")??;
                self.reload().await;
                (self.ctx.changed)();
            }
            Pending::AddShared { add, form } => {
                if self.find(&add.name).is_some() {
                    return Err("taken");
                }
                let dir = &self.ctx.dir;
                let n = keep_shared(
                    &core::file(dir),
                    &core::shared_file(dir),
                    &self.ctx.secrets,
                    &form,
                    &to_base(signed.clone()),
                    Some(add),
                )
                .await?;
                eprintln!("calendar: kept as the shared account {n}");
                self.reload().await;
                (self.ctx.changed)();
            }
            Pending::AgainShared { name, shared, form } => {
                let dir = &self.ctx.dir;
                let file = core::file(dir);
                let n = keep_shared(
                    &file,
                    &core::shared_file(dir),
                    &self.ctx.secrets,
                    &form,
                    &to_base(signed.clone()),
                    None,
                )
                .await?;
                // Another user signed in: a shared account of its own.
                if n != shared {
                    let mut f = Fields::new();
                    f.insert(SHARED.into(), n.into());
                    store::edit(&file, |s| s.update(&name, f)).map_err(|_| "store")?;
                }
                self.reload().await;
                (self.ctx.changed)();
            }
            Pending::Again { name, app } => {
                self.ctx
                    .secrets
                    .set(super::key(&name), pw)
                    .await
                    .map_err(|_| "keyring")?;
                if let (true, Some(u)) = (app, signed.fields.get("username")) {
                    let mut f = Fields::new();
                    f.insert("username".into(), u.clone());
                    let changed = self
                        .find(&name)
                        .is_some_and(|(_, c)| c.username.as_deref() != u.as_str());
                    if changed {
                        store::edit(&file, |s| s.update(&name, f)).map_err(|_| "store")?;
                        (self.ctx.changed)();
                    }
                }
                self.logins.insert(name, Login::Ok);
                self.ctx.bus.publish(Event::CalendarSync);
            }
        }
        Ok(())
    }
}

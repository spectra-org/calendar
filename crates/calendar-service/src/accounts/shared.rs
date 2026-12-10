//! The accounts page's actions on the shared Nextcloud account (174 NA2):
//! "Use your Nextcloud account" adds an account using it (no sign-in), and
//! signing such an account in again renews the shared login, for every app
//! using it. Sign out and remove of such an account never touch it
//! (`actions`).

use spectra_accounts::flow::Form;
use spectra_accounts::flow::share::use_shared;
use spectra_accounts::store::Stored;
use spectra_calendar_core::accounts as core;
use spectra_calendar_core::model::CalendarSignIn;

use super::actor::{Actor, Pending};

type Res = Result<(), &'static str>;

impl Actor {
    /// "Use your Nextcloud account": an account using the shared `shared`,
    /// no sign-in; the page sees it done at once.
    pub(super) async fn add_using_shared(&mut self, name: &str, shared: &str) -> Res {
        let ok = self
            .shared
            .find(shared)
            .is_some_and(|s| s.kind == core::SHARED_KIND);
        if !ok {
            return Err("no_shared");
        }
        let dir = &self.ctx.dir;
        use_shared(
            &core::file(dir),
            &core::shared_file(dir),
            Stored::using_shared(name, "caldav", shared),
            shared,
        )?;
        eprintln!("calendar: {name} added, using the shared account {shared}");
        self.running = None;
        self.signin = Some(CalendarSignIn {
            account: name.into(),
            step: "done".into(),
            server: Some("Nextcloud".into()),
            ..Default::default()
        });
        self.reload().await;
        (self.ctx.changed)();
        Ok(())
    }

    /// Signs the shared account `shared` in again through the account
    /// `name` that uses it.
    pub(super) fn login_shared(&mut self, name: &str, shared: String) -> Res {
        let url = self
            .shared
            .find(&shared)
            .map(|s| s.url.clone())
            .ok_or("no_shared")?;
        let mut form = Form {
            kind: core::SHARED_KIND.into(),
            name: name.into(),
            ..Default::default()
        };
        form.fields.insert("url".into(), url);
        let pending = Pending::AgainShared {
            name: name.into(),
            shared,
            form: form.clone(),
        };
        self.start(self.flow(true), form, pending);
        Ok(())
    }
}

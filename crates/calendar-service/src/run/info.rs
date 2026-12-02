//! `state.calendar` as the loop knows it: the config's part
//! (`Config::base_info`; monitors are the host's), the accounts with
//! their syncs and calendars, the window and where new events go.

use spectra_calendar_core::accounts;
use spectra_calendar_core::model::{CalendarAccountInfo, CalendarCalInfo, CalendarInfo};

use super::Worker;
use crate::config::Privacy;
use crate::view;

impl Worker {
    pub(super) fn info(&self) -> CalendarInfo {
        let c = &self.cfg;
        let mut i = c.base_info(self.sharing);
        if !c.enable {
            return i;
        }
        let marks = self.privacy() == Privacy::Shown;
        let mut palette = 0;
        i.accounts = self
            .accts
            .iter()
            .map(|a| CalendarAccountInfo {
                name: a.cfg.name.clone(),
                status: if a.busy { "syncing" } else { a.status }.into(),
                error: a.error.map(Into::into),
                offline_since: a.offline_since,
                last_sync: a.last_sync,
                web_url: a.cfg.web_url(),
                kind: accounts::kind_of(&a.cfg).into(),
                auth: accounts::auth_of(&a.cfg).into(),
                host: spectra_accounts::wire::host(&a.cfg.url),
                url: a.cfg.url.clone(),
                calendars: view::calendars(c, &self.files, &a.cfg.name, &mut palette, &self.shown)
                    .into_iter()
                    // No share marks while a privacy is in force.
                    .map(|x| CalendarCalInfo {
                        shared: if marks { x.shared } else { None },
                        ..x
                    })
                    .collect(),
                ..Default::default()
            })
            .collect();
        i.from = self.window.from.to_string();
        i.to = self.window.to.to_string();
        i.default = self.default_cal();
        i
    }
}

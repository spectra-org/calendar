//! What the views see: the shown instances, privacy applied, and the
//! lookups the writes share.

use std::sync::Arc;

use spectra_calendar_core::model::{CalendarEvent, CalendarEvents, CalendarRef};

use super::Worker;
use crate::cache::CalFile;
use crate::config::Account;
use crate::hub::{Bus, Event};
use crate::shown as cache_shown;
use crate::view;
use crate::writes::PendingDelete;

impl Worker {
    pub(super) fn privacy(&self) -> crate::config::Privacy {
        view::private(&self.cfg, self.sharing)
    }

    pub(super) fn publish(&mut self, bus: &Bus) {
        let info = self.info();
        if info != self.last_info {
            self.last_info = info.clone();
            bus.publish(Event::CalendarInfoChanged(Arc::new(info)));
        }
        let events = self.events();
        if events != self.last_events {
            self.last_events = events.clone();
            bus.publish(Event::CalendarEventsChanged(Arc::new(events)));
        }
        let hold = !self.holds.is_empty() || !self.sending.is_empty();
        if hold != self.last_flush_hold {
            self.last_flush_hold = hold;
            bus.publish(Event::FlushHold(hold));
        }
    }

    /// The instances of shown calendars, without held deletes, privacy
    /// applied.
    pub(super) fn events(&self) -> CalendarEvents {
        let visible: Vec<CalendarEvent> = self
            .all
            .iter()
            .filter(|e| self.shown.get(&e.account, &e.calendar) != Some(false))
            .filter(|e| !self.held(e))
            .map(|e| CalendarEvent {
                editable: self.cfg.edit
                    && !e.recurring
                    && self
                        .file(&e.account, &e.calendar)
                        .is_some_and(|f| f.writable),
                ..e.clone()
            })
            .collect();
        view::apply(&visible, self.privacy())
    }

    pub(super) fn held(&self, e: &CalendarEvent) -> bool {
        let gone = |d: &PendingDelete| d.account == e.account && d.href == e.href;
        self.holds.iter().any(|h| gone(&h.del)) || self.sending.iter().any(gone)
    }

    pub(super) fn file(&self, account: &str, calendar: &str) -> Option<&CalFile> {
        self.files
            .iter()
            .find(|f| f.account == account && f.id == calendar)
    }

    pub(super) fn account(&self, name: &str) -> Option<&Account> {
        self.cfg.accounts.iter().find(|a| a.name == name)
    }

    /// Enabled in config and writable on the server.
    pub(super) fn can_write(
        &self,
        account: &str,
        calendar: &str,
    ) -> Result<&CalFile, &'static str> {
        let a = self.account(account).ok_or("not_found")?;
        let f = self.file(account, calendar).ok_or("not_found")?;
        if !crate::sync::enabled(a, calendar) {
            return Err("disabled");
        }
        if !f.writable {
            return Err("read_only");
        }
        Ok(f)
    }

    /// `[calendar] default_calendar` when it can be written to, else the
    /// first writable shown calendar (config order of accounts).
    pub(super) fn default_cal(&self) -> Option<CalendarRef> {
        let r = |a: &str, c: &str| CalendarRef {
            account: a.into(),
            calendar: c.into(),
        };
        if let Some((a, c)) = self
            .cfg
            .default_calendar
            .as_deref()
            .and_then(|d| d.split_once('/'))
            && self.can_write(a, c).is_ok()
        {
            return Some(r(a, c));
        }
        self.cfg.accounts.iter().find_map(|a| {
            self.files
                .iter()
                .filter(|f| f.account == a.name)
                .find(|f| {
                    self.can_write(&a.name, &f.id).is_ok()
                        && self.shown.get(&a.name, &f.id) != Some(false)
                })
                .map(|f| r(&a.name, &f.id))
        })
    }

    pub(super) fn show(&mut self, account: Option<&str>, calendar: &str, shown: bool) {
        let mut changed = false;
        for f in &self.files {
            if f.id == calendar
                && account.is_none_or(|a| a == f.account)
                && self.shown.get(&f.account, &f.id) != Some(shown)
            {
                self.shown.set(&f.account, &f.id, shown);
                changed = true;
            }
        }
        if changed {
            cache_shown::save(&self.dir, &self.shown);
        }
    }

    pub(super) fn expand(&mut self) {
        let (all, bad) = view::instances(&self.cfg, &self.files, self.window);
        if bad > 0 {
            eprintln!("calendar: {bad} events could not be read, skipping them");
        }
        self.all = all;
    }
}

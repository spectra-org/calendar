//! Syncing accounts: when, running one, retries, the locked keyring, and
//! taking a sync's calendars into the cache.

use std::collections::BTreeMap;
use std::time::Duration;

use super::{Fail, Msg, Worker};
use crate::cache::{self, CalFile};
use crate::dav::Dav;
use crate::http::Auth;
use crate::secret::password;
use crate::sync::{Fetched, Synced, sync_account};

impl Worker {
    pub(super) fn step(&mut self) {
        if !self.cfg.enable {
            return;
        }
        let now = (self.deps.clock)();
        for i in 0..self.accts.len() {
            let a = &self.accts[i];
            if !a.busy && !a.waiting && (a.want || now >= a.next_at) {
                self.spawn_sync(i);
            }
        }
    }

    pub(super) fn spawn_sync(&mut self, i: usize) {
        let a = &mut self.accts[i];
        a.busy = true;
        a.want = false;
        let cfg = a.cfg.clone();
        let home = a.home.clone();
        let known: BTreeMap<String, CalFile> = self
            .files
            .iter()
            .filter(|f| f.account == cfg.name)
            .map(|f| (f.id.clone(), f.clone()))
            .collect();
        let (transport, secrets, window, tx) = (
            self.deps.transport.clone(),
            self.deps.secrets.clone(),
            self.window,
            self.tx.clone(),
        );
        spectra_rt::spawn(async move {
            let r = async {
                let pw = password(&cfg, &secrets).await.map_err(Fail::Password)?;
                let user = cfg.username.clone().unwrap_or_else(|| cfg.name.clone());
                let dav = Dav::new(transport, Some(Auth { user, password: pw }));
                sync_account(&dav, &cfg, home, &known, window)
                    .await
                    .map_err(Fail::Dav)
            }
            .await;
            let _ = tx.send(Msg::Synced(i, Box::new(r)));
        });
    }

    pub(super) fn retry_after(&self, i: usize, delay: Duration) {
        let tx = self.tx.clone();
        spectra_rt::spawn(async move {
            spectra_rt::time::sleep(delay).await;
            let _ = tx.send(Msg::Retry(i));
        });
    }

    /// The keyring is still locked (an autologin before the lock screen's
    /// PAM run): no prompt, no error; sync once it unlocks.
    pub(super) fn keyring_locked(&mut self, i: usize) {
        let a = &mut self.accts[i];
        a.busy = false;
        if a.status != "keyring" {
            eprintln!(
                "calendar: {}: waiting for the keyring to unlock",
                a.cfg.name
            );
        }
        a.status = "keyring";
        a.error = None;
        a.want = true;
        a.waiting = true;
        let (secrets, tx) = (self.deps.secrets.clone(), self.tx.clone());
        spectra_rt::spawn(async move {
            secrets.wait_unlocked().await;
            let _ = tx.send(Msg::Retry(i));
        });
    }

    pub(super) fn synced(&mut self, i: usize, s: Synced, now: u64) {
        let refresh = u64::from(self.cfg.refresh_min) * 60;
        let key = self.window.key();
        let a = &mut self.accts[i];
        if a.offline_since.is_some() {
            eprintln!("calendar: {}: synced again", a.cfg.name);
        }
        a.busy = false;
        a.home = Some(s.home);
        a.status = "ok";
        a.error = None;
        a.offline_since = None;
        a.last_sync = Some(now);
        let synced: BTreeMap<String, u64> = self
            .accts
            .iter()
            .filter_map(|a| a.last_sync.map(|t| (a.cfg.name.clone(), t)))
            .collect();
        cache::save_synced(&self.dir, &synced);
        let a = &mut self.accts[i];
        a.failures = 0;
        a.next_at = now + refresh;
        let name = a.cfg.name.clone();
        let mut kept = Vec::new();
        for (pos, (remote, fetched, share)) in s.calendars.into_iter().enumerate() {
            let old = self
                .files
                .iter()
                .position(|f| f.account == name && f.id == remote.id)
                .map(|p| self.files.remove(p));
            let mut f = old.unwrap_or_else(|| CalFile {
                account: name.clone(),
                id: remote.id.clone(),
                url: String::new(),
                pos,
                name: None,
                color: None,
                ctag: None,
                sync_token: None,
                window: String::new(),
                items: Vec::new(),
                writable: true,
                shared: None,
            });
            let before = f.clone();
            f.url = remote.url;
            f.pos = pos;
            f.name = remote.name;
            f.color = remote.color;
            f.writable = remote.writable;
            f.shared = share;
            match fetched {
                Fetched::Unchanged => {}
                Fetched::Off => {
                    f.items.clear();
                    f.ctag = None;
                    f.window = String::new();
                }
                Fetched::Items(items) => {
                    f.items = items;
                    f.ctag = remote.ctag;
                    f.window = key.clone();
                }
            }
            f.sync_token = remote.sync_token;
            if f != before {
                cache::save(&self.dir, &f);
            }
            kept.push(f);
        }
        // Calendars gone from the server.
        self.files.retain(|f| {
            let gone = f.account == name;
            if gone {
                cache::remove(&self.dir, &f.account, &f.id);
            }
            !gone
        });
        self.files.extend(kept);
        self.files
            .sort_by(|a, b| (&a.account, a.pos, &a.id).cmp(&(&b.account, b.pos, &b.id)));
        self.expand();
    }

    pub(super) fn sync_all(&mut self) {
        for a in &mut self.accts {
            a.want = true;
            a.waiting = false;
        }
    }
}

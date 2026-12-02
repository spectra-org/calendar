//! Creates, updates (also moves between calendars) and deletes against
//! the server, and the cache after them.

use std::future::Future;
use std::time::Duration;

use chrono::DateTime;
use spectra_calendar_core::model::{CalendarEvent, CalendarOp, CalendarWriteResult};

use super::{Fail, Hold, Msg, Worker};
use crate::cache;
use crate::config::Account;
use crate::dav::Put;
use crate::hub::Bus;
use crate::view;
use crate::write::{self as ics_write, PatchError};
use crate::writes::{self, CacheOp, PendingDelete};

impl Worker {
    /// The instance `id` the client sees (not held).
    pub(super) fn find(&self, id: &str) -> Option<CalendarEvent> {
        self.all
            .iter()
            .find(|e| e.id == id && !self.held(e))
            .cloned()
    }

    pub(super) fn item(&self, e: &CalendarEvent) -> Option<crate::dav::Item> {
        self.file(&e.account, &e.calendar)?
            .items
            .iter()
            .find(|i| i.href == e.href)
            .cloned()
    }

    /// Runs `job` against `account`'s server and reports as `Msg::Wrote`.
    pub(super) fn spawn_write<F, Fut>(&self, account: &Account, id: u64, req: String, job: F)
    where
        F: FnOnce(crate::dav::Dav) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(Vec<CacheOp>, Option<String>), Fail>> + Send,
    {
        let (a, secrets, transport, tx) = (
            account.clone(),
            self.deps.secrets.clone(),
            self.deps.transport.clone(),
            self.tx.clone(),
        );
        spectra_rt::spawn(async move {
            let r = async {
                let dav = writes::connect(&a, &secrets, transport).await?;
                job(dav).await
            }
            .await;
            if let Err(e) = &r {
                eprintln!("calendar: {}: write failed: {e}", a.name);
            }
            let _ = tx.send(Msg::Wrote {
                id,
                req,
                r: r.map_err(|e| writes::kind(&e)),
            });
        });
    }

    /// The cache after a write; the account syncs again for the server's view.
    pub(super) fn apply_ops(&mut self, ops: Vec<CacheOp>) {
        for op in ops {
            let (account, calendar) = match &op {
                CacheOp::Upsert {
                    account, calendar, ..
                }
                | CacheOp::Remove {
                    account, calendar, ..
                } => (account.clone(), calendar.clone()),
            };
            if let Some(f) = self
                .files
                .iter_mut()
                .find(|f| f.account == account && f.id == calendar)
            {
                match op {
                    CacheOp::Upsert { item, .. } => {
                        f.items.retain(|i| i.href != item.href);
                        f.items.push(item);
                    }
                    CacheOp::Remove { href, .. } => f.items.retain(|i| i.href != href),
                }
                // Refetch at the next sync whatever the ctag says.
                f.ctag = None;
                cache::save(&self.dir, f);
            }
            if let Some(a) = self.accts.iter_mut().find(|a| a.cfg.name == account) {
                a.want = true;
            }
        }
        self.expand();
    }

    /// Starts a create, update or delete; `Err` is refused at once.
    pub(super) fn write(
        &mut self,
        bus: &Bus,
        id: u64,
        req: String,
        op: CalendarOp,
        now: u64,
    ) -> Result<(), &'static str> {
        let stamp = DateTime::from_timestamp(now as i64, 0).unwrap_or_default();
        match op {
            CalendarOp::Create {
                account,
                calendar,
                event,
            } => {
                let f = ics_write::fields(&event).map_err(|_| "bad_request")?;
                let cal = self.can_write(&account, &calendar)?;
                let uid = ics_write::new_uid();
                let href = format!("{}/{uid}.ics", cal.url.trim_end_matches('/'));
                let ics = ics_write::new_event(&uid, &f, stamp, ics_write::local_tz());
                let new_id = view::instance_id(&account, &calendar, &uid, f.times.start_ts());
                let a = self.account(&account).ok_or("not_found")?.clone();
                self.spawn_write(&a, id, req, move |dav| async move {
                    let item = writes::put(&dav, &href, ics, Put::Create).await?;
                    Ok((
                        vec![CacheOp::Upsert {
                            account,
                            calendar,
                            item,
                        }],
                        Some(new_id),
                    ))
                });
            }
            CalendarOp::Update {
                id: ev_id,
                event,
                force,
            } => {
                let e = self.find(&ev_id).ok_or("not_found")?;
                if e.recurring {
                    return Err("recurring");
                }
                self.can_write(&e.account, &e.calendar)?;
                let mut f = ics_write::fields(&event).map_err(|_| "bad_request")?;
                f.repeat = ics_write::Repeat::None;
                let item = self.item(&e).ok_or("not_found")?;
                let to_acct = event.account.clone().unwrap_or_else(|| e.account.clone());
                let to_cal = event.calendar.clone().unwrap_or_else(|| e.calendar.clone());
                let moving = (to_acct.as_str(), to_cal.as_str())
                    != (e.account.as_str(), e.calendar.as_str());
                let target_url = self.can_write(&to_acct, &to_cal)?.url.clone();
                let ics = ics_write::patch(&item.ics, &e.uid, &f, stamp, ics_write::local_tz())
                    .map_err(|p| match p {
                        PatchError::NotFound => "not_found",
                        PatchError::Recurring => "recurring",
                    })?;
                let new_id = view::instance_id(&to_acct, &to_cal, &e.uid, f.times.start_ts());
                if !moving {
                    let a = self.account(&e.account).ok_or("not_found")?.clone();
                    let cond = match (&item.etag, force) {
                        (Some(t), false) => Put::Over(t.clone()),
                        _ => Put::Force,
                    };
                    let (account, calendar, href) = (e.account, e.calendar, item.href);
                    self.spawn_write(&a, id, req, move |dav| async move {
                        let item = writes::put(&dav, &href, ics, cond).await?;
                        Ok((
                            vec![CacheOp::Upsert {
                                account,
                                calendar,
                                item,
                            }],
                            Some(new_id),
                        ))
                    });
                } else {
                    // Create in the new calendar, then delete the old one
                    // (a failed delete leaves a copy: logged, still ok).
                    let name = item
                        .href
                        .rsplit('/')
                        .next()
                        .unwrap_or("event.ics")
                        .to_string();
                    let href = format!("{}/{name}", target_url.trim_end_matches('/'));
                    let to = self.account(&to_acct).ok_or("not_found")?.clone();
                    let from = self.account(&e.account).ok_or("not_found")?.clone();
                    let (secrets, transport) =
                        (self.deps.secrets.clone(), self.deps.transport.clone());
                    let old = PendingDelete {
                        account: e.account.clone(),
                        calendar: e.calendar.clone(),
                        href: item.href.clone(),
                        etag: if force { None } else { item.etag.clone() },
                    };
                    self.spawn_write(&to, id, req, move |dav| async move {
                        let item = writes::put(&dav, &href, ics, Put::Create).await?;
                        let mut ops = vec![CacheOp::Upsert {
                            account: to_acct,
                            calendar: to_cal,
                            item,
                        }];
                        let gone = match writes::connect(&from, &secrets, transport).await {
                            Ok(d) => writes::delete(&d, &old).await,
                            Err(x) => Err(x),
                        };
                        match gone {
                            Ok(()) => ops.push(CacheOp::Remove {
                                account: old.account,
                                calendar: old.calendar,
                                href: old.href,
                            }),
                            Err(x) => eprintln!(
                                "calendar: {}: moved, but the old copy stays: {x}",
                                from.name
                            ),
                        }
                        Ok((ops, Some(new_id)))
                    });
                }
            }
            CalendarOp::Delete { id: ev_id, series } => {
                let e = self.find(&ev_id).ok_or("not_found")?;
                if e.recurring && !series {
                    return Err("recurring");
                }
                self.can_write(&e.account, &e.calendar)?;
                let item = self.item(&e).ok_or("not_found")?;
                let del = PendingDelete {
                    account: e.account.clone(),
                    calendar: e.calendar.clone(),
                    href: item.href,
                    etag: item.etag,
                };
                if self.cfg.undo_sec == 0 {
                    let a = self.account(&e.account).ok_or("not_found")?.clone();
                    self.spawn_write(&a, id, req, move |dav| async move {
                        writes::delete(&dav, &del).await?;
                        Ok((
                            vec![CacheOp::Remove {
                                account: del.account,
                                calendar: del.calendar,
                                href: del.href,
                            }],
                            None,
                        ))
                    });
                    return Ok(());
                }
                let key = self.next_key;
                self.next_key += 1;
                self.holds.push(Hold {
                    key,
                    req: req.clone(),
                    event: e.id,
                    del,
                });
                self.save_pending();
                let secs = u64::from(self.cfg.undo_sec);
                let tx = self.tx.clone();
                spectra_rt::spawn(async move {
                    spectra_rt::time::sleep(Duration::from_secs(secs)).await;
                    let _ = tx.send(Msg::HoldDue(key));
                });
                // The event leaves every view before the reply.
                self.publish(bus);
                Self::write_reply(
                    bus,
                    id,
                    CalendarWriteResult {
                        req,
                        ok: true,
                        error: None,
                        id: None,
                        undo_until: Some(now + secs),
                    },
                );
            }
            CalendarOp::Parse { .. } | CalendarOp::Undo => {}
        }
        Ok(())
    }
}

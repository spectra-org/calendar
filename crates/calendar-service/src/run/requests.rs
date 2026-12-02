//! Client requests: replies, quick-add parsing, undo, and the gate in
//! front of the writes.

use std::sync::Arc;

use chrono::{DateTime, Local};
use spectra_calendar_core::model::{
    CalendarOp, CalendarParsed, CalendarReply, CalendarWriteResult,
};

use super::Worker;
use crate::hub::{Bus, Event};
use crate::{quick, view};

impl Worker {
    pub(super) fn reply(bus: &Bus, id: u64, r: CalendarReply) {
        bus.publish(Event::CalendarReply {
            id,
            reply: Arc::new(r),
        });
    }

    pub(super) fn write_reply(bus: &Bus, id: u64, w: CalendarWriteResult) {
        Self::reply(bus, id, CalendarReply::Write(w));
    }

    pub(super) fn refuse(bus: &Bus, id: u64, req: String, error: &str) {
        Self::write_reply(
            bus,
            id,
            CalendarWriteResult {
                req,
                ok: false,
                error: Some(error.into()),
                ..Default::default()
            },
        );
    }

    pub(super) fn on_request(&mut self, bus: &Bus, id: u64, req: String, op: CalendarOp) {
        let now = (self.deps.clock)();
        match op {
            CalendarOp::Parse { text } => self.parse(bus, id, req, &text, now),
            CalendarOp::Undo => {
                let Some(i) = self.holds.iter().rposition(|h| h.req == req) else {
                    return Self::refuse(bus, id, req, "not_found");
                };
                let h = self.holds.remove(i);
                self.save_pending();
                self.publish(bus);
                Self::write_reply(
                    bus,
                    id,
                    CalendarWriteResult {
                        req,
                        ok: true,
                        id: Some(h.event),
                        ..Default::default()
                    },
                );
            }
            op => {
                if !self.cfg.enable || !self.cfg.edit {
                    return Self::refuse(bus, id, req, "disabled");
                }
                if self.privacy() != crate::config::Privacy::Shown {
                    return Self::refuse(bus, id, req, "private");
                }
                if let Err(e) = self.write(bus, id, req.clone(), op, now) {
                    Self::refuse(bus, id, req, e);
                }
            }
        }
    }

    pub(super) fn parse(&self, bus: &Bus, id: u64, req: String, text: &str, now: u64) {
        let mut cals = Vec::new();
        let mut palette = 0;
        for a in &self.cfg.accounts {
            for c in view::calendars(&self.cfg, &self.files, &a.name, &mut palette, &self.shown) {
                if c.enable && c.writable {
                    cals.push(quick::Cal {
                        account: a.name.clone(),
                        id: c.id,
                        name: c.name,
                    });
                }
            }
        }
        let local = DateTime::from_timestamp(now as i64, 0)
            .unwrap_or_default()
            .with_timezone(&Local)
            .naive_local();
        let q = quick::parse(text, local, &cals);
        let fmt = |n: chrono::NaiveDateTime| {
            n.and_local_timezone(Local)
                .earliest()
                .or_else(|| {
                    (n + chrono::Duration::hours(1))
                        .and_local_timezone(Local)
                        .earliest()
                })
                .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
                .unwrap_or_default()
        };
        let (start, end, all_day) = match q.when {
            quick::When::AllDay(s, e) => (s.to_string(), e.to_string(), true),
            quick::When::Timed(s, e) => (fmt(s), fmt(e), false),
        };
        let (account, calendar) = q.calendar.map_or((None, None), |(a, c)| (Some(a), Some(c)));
        Self::reply(
            bus,
            id,
            CalendarReply::Parsed(CalendarParsed {
                req,
                title: q.title,
                start,
                end,
                all_day,
                location: q.location,
                account,
                calendar,
            }),
        );
    }
}

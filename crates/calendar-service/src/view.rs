//! What gets published: calendars with their names and colours, the
//! expanded instances, and the privacy cut. The daemon strips text
//! itself while sharing; the shell is not trusted to hide it.

use chrono::{NaiveDate, SecondsFormat};
use spectra_calendar_core::model::{CalendarCalInfo, CalendarEvent, CalendarEvents, CalendarRange};

use crate::cache::{CalFile, fnv};
use crate::config::{Config, PALETTE, Privacy};
use crate::ics;
use crate::shown::Shown;
use crate::sync::{Window, enabled, midnight_utc};

/// The calendars of `account`, in server order, with the config applied.
/// `palette` counts on across accounts so neighbours differ; `shown`: the
/// user's remembered choices.
pub fn calendars(
    cfg: &Config,
    files: &[CalFile],
    account: &str,
    palette: &mut usize,
    shown: &Shown,
) -> Vec<CalendarCalInfo> {
    let Some(a) = cfg.accounts.iter().find(|a| a.name == account) else {
        return Vec::new();
    };
    files
        .iter()
        .filter(|f| f.account == account)
        .map(|f| {
            let o = a.calendars.get(&f.id);
            let fallback = PALETTE[*palette % PALETTE.len()];
            *palette += 1;
            CalendarCalInfo {
                id: f.id.clone(),
                name: o
                    .and_then(|o| o.name.clone())
                    .or_else(|| f.name.clone())
                    .unwrap_or_else(|| f.id.clone()),
                color: o
                    .and_then(|o| o.color.clone())
                    .or_else(|| f.color.clone())
                    .unwrap_or_else(|| fallback.to_string()),
                enable: enabled(a, &f.id),
                shown: shown.is_shown(account, &f.id, enabled(a, &f.id)),
                writable: f.writable,
                shared: f.shared.as_ref().map(crate::share::Share::info),
            }
        })
        .collect()
}

/// Every instance in `window` of the enabled calendars of configured
/// accounts, sorted. Returns how many resources could not be read.
pub fn instances(cfg: &Config, files: &[CalFile], window: Window) -> (Vec<CalendarEvent>, usize) {
    let (from, to) = window.bounds();
    let mut out = Vec::new();
    let mut bad = 0;
    let mut palette = 0;
    for a in &cfg.accounts {
        let cals = calendars(cfg, files, &a.name, &mut palette, &Shown::default());
        for (f, c) in files.iter().filter(|f| f.account == a.name).zip(&cals) {
            if !c.enable {
                continue;
            }
            for item in &f.items {
                let Ok(evs) = ics::parse(&item.ics) else {
                    bad += 1;
                    continue;
                };
                for i in ics::expand(&evs, from, to) {
                    out.push(event(&a.name, &c.id, &c.color, &item.href, i));
                }
            }
        }
    }
    out.sort_by(|a, b| {
        (a.start_ts, !a.all_day, a.end_ts, &a.id).cmp(&(b.start_ts, !b.all_day, b.end_ts, &b.id))
    });
    out.dedup_by(|a, b| a.id == b.id);
    (out, bad)
}

fn event(
    account: &str,
    calendar: &str,
    color: &str,
    href: &str,
    i: ics::Instance,
) -> CalendarEvent {
    let (start, end) = if i.all_day {
        (i.start_date.to_string(), i.end_date.to_string())
    } else {
        (
            i.start.to_rfc3339_opts(SecondsFormat::Secs, false),
            i.end.to_rfc3339_opts(SecondsFormat::Secs, false),
        )
    };
    let start_ts = i.start.timestamp();
    CalendarEvent {
        // Opaque and stable: the same instance keeps its id across syncs.
        id: instance_id(account, calendar, &i.uid, start_ts),
        account: account.into(),
        calendar: calendar.into(),
        start,
        end,
        all_day: i.all_day,
        title: i.title,
        location: i.location,
        notes: i.notes,
        recurring: i.recurring,
        color: color.into(),
        start_ts,
        end_ts: i.end.timestamp(),
        editable: false,
        href: href.to_string(),
        uid: i.uid,
    }
}

/// An instance's id: opaque, stable across syncs for the same instance.
pub fn instance_id(account: &str, calendar: &str, uid: &str, start_ts: i64) -> String {
    format!(
        "{:016x}",
        fnv(&[account, calendar, uid, &start_ts.to_string()])
    )
}

pub mod search;

/// The privacy in force: `none`, `busy` or `hidden`.
pub fn private(cfg: &Config, sharing: bool) -> Privacy {
    cfg.privacy(sharing)
}

pub use crate::config::info::private_str;

/// Busy: times only (no text, colour, account or calendar). Hidden: nothing.
pub fn apply(all: &[CalendarEvent], p: Privacy) -> CalendarEvents {
    match p {
        Privacy::Shown => CalendarEvents {
            events: all.to_vec(),
            hidden: false,
        },
        Privacy::Hidden => CalendarEvents {
            events: Vec::new(),
            hidden: true,
        },
        Privacy::Busy => CalendarEvents {
            events: all
                .iter()
                .map(|e| CalendarEvent {
                    account: String::new(),
                    calendar: String::new(),
                    title: String::new(),
                    location: String::new(),
                    notes: String::new(),
                    color: String::new(),
                    editable: false,
                    ..e.clone()
                })
                .collect(),
            hidden: false,
        },
    }
}

/// The longest range a client may ask for, in days.
pub const MAX_RANGE_DAYS: i64 = 400;

/// The instances overlapping `from`..`to` (local dates, `to` exclusive).
pub fn cut(ev: &CalendarEvents, from: &str, to: &str) -> Result<CalendarRange, String> {
    let date = |s: &str| {
        Some(s)
            .filter(|s| s.len() == 10)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .ok_or_else(|| format!("calendar: {s:?} is not a YYYY-MM-DD date"))
    };
    let (f, t) = (date(from)?, date(to)?);
    let days = (t - f).num_days();
    if !(1..=MAX_RANGE_DAYS).contains(&days) {
        return Err(format!(
            "calendar: the range must be 1-{MAX_RANGE_DAYS} days, `to` after `from`"
        ));
    }
    let (a, b) = (midnight_utc(f).timestamp(), midnight_utc(t).timestamp());
    Ok(CalendarRange {
        from: f.to_string(),
        to: t.to_string(),
        hidden: ev.hidden,
        events: ev
            .events
            .iter()
            .filter(|e| {
                e.start_ts < b && (e.end_ts > a || (e.start_ts == e.end_ts && e.start_ts >= a))
            })
            .cloned()
            .collect(),
    })
}

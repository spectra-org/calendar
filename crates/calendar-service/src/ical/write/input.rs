//! A client's event, checked: its times, repeat and text.

use chrono::{DateTime, Duration, FixedOffset, NaiveDate};
use spectra_calendar_core::model::CalendarEventInput;

use crate::sync::midnight_utc;

/// An event's times as asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Times {
    Timed(DateTime<FixedOffset>, DateTime<FixedOffset>),
    /// `end` exclusive.
    AllDay(NaiveDate, NaiveDate),
}

impl Times {
    /// Unix seconds of the start (all-day: local midnight), as in `view`.
    pub fn start_ts(&self) -> i64 {
        match self {
            Times::Timed(s, _) => s.timestamp(),
            Times::AllDay(d, _) => midnight_utc(*d).timestamp(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    None,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Repeat {
    pub(super) fn rule(self) -> Option<&'static str> {
        Some(match self {
            Repeat::None => return None,
            Repeat::Daily => "FREQ=DAILY",
            Repeat::Weekly => "FREQ=WEEKLY",
            Repeat::Monthly => "FREQ=MONTHLY",
            Repeat::Yearly => "FREQ=YEARLY",
        })
    }
}

/// A checked event from a client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fields {
    pub title: String,
    pub location: String,
    pub notes: String,
    pub times: Times,
    pub repeat: Repeat,
}

/// The client's event is not acceptable (the `bad_request` kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadRequest;

/// Longest title or location, and notes, in characters.
const MAX_LINE: usize = 1000;
const MAX_NOTES: usize = 100_000;

/// Checks a client's event: times in the reply format, end after start,
/// sane lengths, a known repeat.
pub fn fields(e: &CalendarEventInput) -> Result<Fields, BadRequest> {
    let one_line = |s: &str| s.replace(['\r', '\n'], " ").trim().to_string();
    let title = one_line(&e.title);
    let location = one_line(&e.location);
    let notes = e.notes.replace("\r\n", "\n").replace('\r', "\n");
    if title.chars().count() > MAX_LINE
        || location.chars().count() > MAX_LINE
        || notes.chars().count() > MAX_NOTES
    {
        return Err(BadRequest);
    }
    let times = if e.all_day {
        let d = |s: &str| {
            Some(s)
                .filter(|s| s.len() == 10)
                .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        };
        let (s, en) = (d(&e.start).ok_or(BadRequest)?, d(&e.end).ok_or(BadRequest)?);
        if en <= s || (en - s).num_days() > 3660 {
            return Err(BadRequest);
        }
        Times::AllDay(s, en)
    } else {
        let t = |s: &str| DateTime::parse_from_rfc3339(s).ok();
        let (s, en) = (t(&e.start).ok_or(BadRequest)?, t(&e.end).ok_or(BadRequest)?);
        if en < s || (en - s) > Duration::days(3660) {
            return Err(BadRequest);
        }
        Times::Timed(s, en)
    };
    let repeat = match e.repeat.as_deref().unwrap_or("none") {
        "none" | "" => Repeat::None,
        "daily" => Repeat::Daily,
        "weekly" => Repeat::Weekly,
        "monthly" => Repeat::Monthly,
        "yearly" => Repeat::Yearly,
        _ => return Err(BadRequest),
    };
    Ok(Fields {
        title,
        location,
        notes,
        times,
        repeat,
    })
}

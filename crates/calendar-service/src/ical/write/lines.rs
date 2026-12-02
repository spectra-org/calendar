//! Content lines: escaping, unfolding and folding, and the time lines.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Utc};
use chrono_tz::Tz;

use super::Times;

/// TEXT value escaping (RFC 5545 3.3.11).
pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            ';' => o.push_str("\\;"),
            ',' => o.push_str("\\,"),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            c => o.push(c),
        }
    }
    o
}

/// Content lines with continuation lines joined, line ends dropped.
pub(super) fn unfold_lines(ics: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in ics.split('\n') {
        let l = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = l.strip_prefix([' ', '\t'])
            && let Some(last) = out.last_mut()
        {
            last.push_str(rest);
            continue;
        }
        if !l.is_empty() {
            out.push(l.to_string());
        }
    }
    out
}

/// Lines folded at 75 octets (never inside a character), CRLF ends.
pub(super) fn fold(lines: &[String]) -> String {
    let mut o = String::new();
    for l in lines {
        let mut room = 75;
        let mut used = 0;
        for c in l.chars() {
            let n = c.len_utf8();
            if used + n > room {
                o.push_str("\r\n ");
                room = 74;
                used = 0;
            }
            o.push(c);
            used += n;
        }
        o.push_str("\r\n");
    }
    o
}

/// The upper-case property or component name of a content line.
pub(super) fn name_of(line: &str) -> String {
    line.split([';', ':'])
        .next()
        .unwrap_or("")
        .to_ascii_uppercase()
}

pub(super) fn utc_stamp(now: DateTime<Utc>) -> String {
    now.format("%Y%m%dT%H%M%SZ").to_string()
}

/// How DTSTART/DTEND are written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Zone {
    Utc,
    Tz(Tz),
}

pub(super) fn time_line(name: &str, t: &DateTime<FixedOffset>, zone: Zone) -> String {
    match zone {
        Zone::Utc => format!("{name}:{}", utc_stamp(t.with_timezone(&Utc))),
        Zone::Tz(tz) => format!(
            "{name};TZID={}:{}",
            tz.name(),
            t.with_timezone(&tz).format("%Y%m%dT%H%M%S")
        ),
    }
}

pub(super) fn date_line(name: &str, d: NaiveDate) -> String {
    format!("{name};VALUE=DATE:{}", d.format("%Y%m%d"))
}

pub(super) fn time_lines(times: &Times, zone: Zone) -> (String, String) {
    match times {
        Times::Timed(s, e) => (time_line("DTSTART", s, zone), time_line("DTEND", e, zone)),
        Times::AllDay(s, e) => (date_line("DTSTART", *s), date_line("DTEND", *e)),
    }
}

pub(super) fn offset_str(secs: i32) -> String {
    let sign = if secs < 0 { '-' } else { '+' };
    let a = secs.abs();
    format!("{sign}{:02}{:02}", a / 3600, (a % 3600) / 60)
}

pub(super) fn year_of(times: &Times) -> i32 {
    match times {
        Times::Timed(s, _) => s.year(),
        Times::AllDay(s, _) => s.year(),
    }
}

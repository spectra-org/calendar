//! VTIMEZONE blocks from the IANA zone's transitions.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::{OffsetComponents, OffsetName, Tz};

use super::lines::offset_str;

/// A VTIMEZONE for `tz` from its transitions in `year`, as yearly rules
/// (`BYDAY=nSU`-style, last week as -1). Clients that know the IANA name
/// (most) use that; the block keeps the file valid for the rest.
pub fn vtimezone(tz: Tz, year: i32) -> Vec<String> {
    let off = |t: DateTime<Utc>| tz.offset_from_utc_datetime(&t.naive_utc());
    let start = Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).unwrap();
    let mut parts: Vec<(String, NaiveDateTime, i32, i32, Option<String>, String)> = Vec::new();
    let mut prev = off(start);
    let mut t = start;
    let end = Utc.with_ymd_and_hms(year + 1, 1, 1, 0, 0, 0).unwrap();
    while t < end {
        let next = t + Duration::days(1);
        let o = off(next);
        if o.fix() != prev.fix() {
            // Narrow to the minute.
            let (mut lo, mut hi) = (t.timestamp() / 60, next.timestamp() / 60);
            let at = |m: i64| DateTime::from_timestamp(m * 60, 0).unwrap_or(t);
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                if off(at(mid)).fix() == prev.fix() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let hi = at(hi);
            let from = prev.fix().local_minus_utc();
            let to = o.fix().local_minus_utc();
            let local = hi.naive_utc() + Duration::seconds(i64::from(from));
            let kind = if o.dst_offset().is_zero() {
                "STANDARD"
            } else {
                "DAYLIGHT"
            };
            let d = local.date();
            let week = (d.day0() / 7 + 1) as i32;
            let days_in_month = NaiveDate::from_ymd_opt(
                if d.month() == 12 {
                    d.year() + 1
                } else {
                    d.year()
                },
                d.month() % 12 + 1,
                1,
            )
            .map_or(31, |n| n.pred_opt().map_or(31, |p| p.day()));
            let n = if d.day() + 7 > days_in_month {
                -1
            } else {
                week
            };
            let wd = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
                [d.weekday().num_days_from_monday() as usize];
            let rule = format!("FREQ=YEARLY;BYMONTH={};BYDAY={n}{wd}", d.month());
            parts.push((
                kind.into(),
                local,
                from,
                to,
                o.abbreviation().map(str::to_string),
                rule,
            ));
            prev = o;
        }
        t = next;
    }
    let mut out = vec!["BEGIN:VTIMEZONE".to_string(), format!("TZID:{}", tz.name())];
    if parts.is_empty() {
        let o = off(start);
        let secs = o.fix().local_minus_utc();
        out.push("BEGIN:STANDARD".into());
        out.push("DTSTART:19700101T000000".into());
        out.push(format!("TZOFFSETFROM:{}", offset_str(secs)));
        out.push(format!("TZOFFSETTO:{}", offset_str(secs)));
        if let Some(a) = o.abbreviation() {
            out.push(format!("TZNAME:{a}"));
        }
        out.push("END:STANDARD".into());
    }
    for (kind, local, from, to, name, rule) in parts {
        out.push(format!("BEGIN:{kind}"));
        out.push(format!("DTSTART:{}", local.format("%Y%m%dT%H%M%S")));
        out.push(format!("RRULE:{rule}"));
        out.push(format!("TZOFFSETFROM:{}", offset_str(from)));
        out.push(format!("TZOFFSETTO:{}", offset_str(to)));
        if let Some(a) = name {
            out.push(format!("TZNAME:{a}"));
        }
        out.push(format!("END:{kind}"));
    }
    out.push("END:VTIMEZONE".into());
    out
}

//! Patches of a stored resource that rewrite only the changed properties.

use chrono::{DateTime, Duration, Offset, Utc};
use chrono_tz::Tz;

use super::lines::{Zone, escape, fold, name_of, time_lines, unfold_lines, utc_stamp, year_of};
use super::{Fields, Times, vtimezone};
use crate::ics::{self, When};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchError {
    /// No VEVENT with that UID, or the resource can't be read.
    NotFound,
    /// It repeats (RRULE, RDATE or overrides): not editable here yet.
    Recurring,
}

/// The old times of `e`, as `Times`, for comparing.
pub(super) fn old_times(e: &ics::VEvent) -> Option<Times> {
    let s = e.start.as_ref()?;
    if let When::Date(d) = s {
        let end = match (&e.end, e.duration) {
            (Some(When::Date(x)), _) => *x,
            (_, Some(dur)) => *d + Duration::days(dur.num_days().max(1)),
            _ => *d + Duration::days(1),
        };
        return Some(Times::AllDay(*d, end.max(*d + Duration::days(1))));
    }
    let start = s.instant();
    let end = match (&e.end, e.duration) {
        (Some(x), _) => x.instant(),
        (_, Some(d)) => start + d,
        _ => start,
    };
    let fixed = |t: DateTime<Utc>| t.with_timezone(&Utc.fix());
    Some(Times::Timed(fixed(start), fixed(end)))
}

fn same_times(a: &Times, b: &Times) -> bool {
    match (a, b) {
        (Times::Timed(s1, e1), Times::Timed(s2, e2)) => {
            s1.timestamp() == s2.timestamp() && e1.timestamp() == e2.timestamp()
        }
        (Times::AllDay(s1, e1), Times::AllDay(s2, e2)) => s1 == s2 && e1 == e2,
        _ => false,
    }
}

/// `raw` with the VEVENT `uid` changed to `f` (its `repeat` is ignored).
/// Only changed properties are rewritten; SEQUENCE goes up by one, DTSTAMP
/// and LAST-MODIFIED become `now`. A changed start keeps the event's own
/// TZID when it has one, else uses `tz`, else UTC.
pub fn patch(
    raw: &str,
    uid: &str,
    f: &Fields,
    now: DateTime<Utc>,
    tz: Option<Tz>,
) -> Result<String, PatchError> {
    let parsed = ics::parse(raw).map_err(|_| PatchError::NotFound)?;
    let mine: Vec<&ics::VEvent> = parsed.iter().filter(|e| e.uid == uid).collect();
    let old = match mine.as_slice() {
        [] => return Err(PatchError::NotFound),
        [e] if e.recurrence_id.is_none() && e.rrule.is_none() && e.rdates.is_empty() => *e,
        _ => return Err(PatchError::Recurring),
    };
    let mut lines = unfold_lines(raw);
    // The VEVENT block: [begin, end] line indexes.
    let (mut begin, mut end) = (None, None);
    let mut depth = 0usize;
    let mut cur_begin = 0;
    for (i, l) in lines.iter().enumerate() {
        let n = name_of(l);
        let val = l.split_once(':').map(|x| x.1).unwrap_or("");
        if n == "BEGIN" {
            depth += 1;
            if depth == 2 && val.eq_ignore_ascii_case("VEVENT") {
                cur_begin = i;
            }
        } else if n == "END" {
            if depth == 2 && val.eq_ignore_ascii_case("VEVENT") && begin.is_none() {
                let has_uid = lines[cur_begin..i]
                    .iter()
                    .any(|x| name_of(x) == "UID" && x.split_once(':').map(|y| y.1) == Some(uid));
                if has_uid {
                    begin = Some(cur_begin);
                    end = Some(i);
                }
            }
            depth = depth.saturating_sub(1);
        }
    }
    let (Some(b), Some(e)) = (begin, end) else {
        return Err(PatchError::NotFound);
    };
    // Property lines of the VEVENT itself (not of nested VALARMs).
    let mut own: Vec<usize> = Vec::new();
    let mut nested = 0usize;
    let mut first_nested = None;
    for (i, l) in lines.iter().enumerate().take(e).skip(b + 1) {
        match name_of(l).as_str() {
            "BEGIN" => {
                nested += 1;
                first_nested.get_or_insert(i);
            }
            "END" => nested = nested.saturating_sub(1),
            _ if nested == 0 => own.push(i),
            _ => {}
        }
    }
    let insert_at = first_nested.unwrap_or(e);
    // Edits as (property, new line or None to remove); applied below.
    let mut set: Vec<(&str, Option<String>)> = Vec::new();
    let text = |name: &'static str, old: &str, new: &str, set: &mut Vec<(&str, Option<String>)>| {
        if old != new {
            set.push((
                name,
                (!new.is_empty()).then(|| format!("{name}:{}", escape(new))),
            ));
        }
    };
    text("SUMMARY", &old.title, &f.title, &mut set);
    text("LOCATION", &old.location, &f.location, &mut set);
    if old.notes != f.notes {
        text("DESCRIPTION", &old.notes, &f.notes, &mut set);
        // An HTML copy of the old notes would contradict the new ones.
        set.push(("X-ALT-DESC", None));
    }
    let mut add_tz = None;
    if old_times(old).is_none_or(|t| !same_times(&t, &f.times)) {
        let zone = match (&old.start, &f.times) {
            (Some(When::Zoned(_, z)), Times::Timed(..)) => Zone::Tz(*z),
            (Some(When::Utc(_)), Times::Timed(..)) => Zone::Utc,
            (_, Times::Timed(..)) => {
                if let Some(z) = tz {
                    add_tz = Some(z);
                }
                tz.map_or(Zone::Utc, Zone::Tz)
            }
            _ => Zone::Utc,
        };
        let (s, en) = time_lines(&f.times, zone);
        set.push(("DTSTART", Some(s)));
        set.push(("DTEND", Some(en)));
        set.push(("DURATION", None));
    }
    let seq = own
        .iter()
        .find(|i| name_of(&lines[**i]) == "SEQUENCE")
        .and_then(|i| lines[*i].split_once(':'))
        .and_then(|(_, v)| v.trim().parse::<u32>().ok())
        .unwrap_or(0);
    let stamp = utc_stamp(now);
    set.push(("SEQUENCE", Some(format!("SEQUENCE:{}", seq + 1))));
    set.push(("DTSTAMP", Some(format!("DTSTAMP:{stamp}"))));
    set.push(("LAST-MODIFIED", Some(format!("LAST-MODIFIED:{stamp}"))));
    // Replace the first line of each property in place, drop repeats,
    // add the missing ones before the first nested component.
    let mut remove: Vec<usize> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    for (name, new) in set {
        let at: Vec<usize> = own
            .iter()
            .copied()
            .filter(|i| name_of(&lines[*i]) == name)
            .collect();
        match (at.first(), new) {
            (Some(&i), Some(n)) => {
                lines[i] = n;
                remove.extend(&at[1..]);
            }
            (Some(_), None) => remove.extend(at),
            (None, Some(n)) => added.push(n),
            (None, None) => {}
        }
    }
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + added.len() + 20);
    for (i, l) in lines.into_iter().enumerate() {
        if i == insert_at {
            out.append(&mut added);
        }
        if !remove.contains(&i) {
            out.push(l);
        }
    }
    if let Some(z) = add_tz {
        let has = out.iter().any(|l| {
            name_of(l) == "TZID" && l.split_once(':').map(|x| x.1.trim()) == Some(z.name())
        });
        if !has
            && let Some(pos) = out
                .iter()
                .position(|l| name_of(l) == "BEGIN" && l.ends_with("VEVENT"))
        {
            let block = vtimezone(z, year_of(&f.times));
            out.splice(pos..pos, block);
        }
    }
    Ok(fold(&out))
}

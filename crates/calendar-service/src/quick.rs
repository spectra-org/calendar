//! Quick-add: one line of English read into an event. Pure: the
//! caller passes "now" and the calendars. Rules:
//! - days: `today`, `tomorrow`, weekday names (`fri`, `friday`: the next
//!   one, today included), `next friday` (a week after that day in this
//!   week), dates `21.11.`, `21.11.2026`, `21/11`, `2026-11-21`, `nov 21`,
//!   `21 nov` (a date without a year that has passed means next year);
//! - times: `13:00`, `1pm`, `1:30pm`, `at 13`, ranges `13-14`, `1-2pm`,
//!   `13:00 - 14:30`, `13:00 to 14:30`, lengths `for 2h`, `for 90 min`,
//!   `for 3 days` (all day); a time without a day that has passed today
//!   means tomorrow; default length 1 h; no time: all day;
//! - `@place` (until the next day, time or `#` word), `#calendar` (by id or
//!   name, case-insensitive, prefix; unknown tags stay in the title);
//! - joining words before a day or time (`at`, `on`, `from`) leave the title.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Weekday};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cal {
    pub account: String,
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum When {
    AllDay(NaiveDate, NaiveDate),
    Timed(NaiveDateTime, NaiveDateTime),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quick {
    pub title: String,
    pub when: When,
    pub location: String,
    /// The `#tag`'s calendar, if one matched.
    pub calendar: Option<(String, String)>,
}

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s {
        "mon" | "monday" => Weekday::Mon,
        "tue" | "tues" | "tuesday" => Weekday::Tue,
        "wed" | "weds" | "wednesday" => Weekday::Wed,
        "thu" | "thur" | "thurs" | "thursday" => Weekday::Thu,
        "fri" | "friday" => Weekday::Fri,
        "sat" | "saturday" => Weekday::Sat,
        "sun" | "sunday" => Weekday::Sun,
        _ => return None,
    })
}

fn month(s: &str) -> Option<u32> {
    let s = s.trim_end_matches('.');
    const M: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    M.iter()
        .position(|m| s == *m || (s.len() >= 3 && m.starts_with(s) && s.len() <= 4))
        .map(|i| i as u32 + 1)
}

/// `21`, `21st`, `21.` as a day of the month.
fn day_num(s: &str) -> Option<u32> {
    let s = s.trim_end_matches('.').trim_end_matches(',');
    let s = ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|x| s.strip_suffix(x))
        .unwrap_or(s);
    s.parse::<u32>().ok().filter(|d| (1..=31).contains(d))
}

/// A date without a year: this year, or next if it has passed.
fn upcoming(today: NaiveDate, m: u32, d: u32) -> Option<NaiveDate> {
    let this = NaiveDate::from_ymd_opt(today.year(), m, d)?;
    if this < today {
        NaiveDate::from_ymd_opt(today.year() + 1, m, d)
    } else {
        Some(this)
    }
}

/// `21.11.`, `21.11`, `21.11.2026`, `21/11`, `21/11/2026`, `2026-11-21`.
fn numeric_date(s: &str, today: NaiveDate) -> Option<NaiveDate> {
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(d);
    }
    let sep = if s.contains('.') {
        '.'
    } else if s.contains('/') {
        '/'
    } else {
        return None;
    };
    let parts: Vec<&str> = s.trim_end_matches(sep).split(sep).collect();
    let num = |p: &str| -> Option<u32> {
        (!p.is_empty() && p.len() <= 4 && p.chars().all(|c| c.is_ascii_digit()))
            .then(|| p.parse().ok())
            .flatten()
    };
    match parts.as_slice() {
        [d, m] => upcoming(today, num(m)?, num(d)?),
        [d, m, y] => {
            let y = num(y)? as i32;
            let y = if y < 100 { 2000 + y } else { y };
            NaiveDate::from_ymd_opt(y, num(m)?, num(d)?)
        }
        _ => None,
    }
}

/// `13:00`, `9:30`, `1pm`, `1:30pm`, `12am`; with `bare`, also `13`.
/// `pm`: a following `am`/`pm` token.
fn time(s: &str, bare: bool, pm: Option<bool>) -> Option<NaiveTime> {
    let (s, mer) = if let Some(x) = s.strip_suffix("pm") {
        (x, Some(true))
    } else if let Some(x) = s.strip_suffix("am") {
        (x, Some(false))
    } else {
        (s, pm)
    };
    let (h, m) = match s.split_once(':') {
        Some((h, m)) if m.len() == 2 => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        Some(_) => return None,
        None if mer.is_some() || bare => (s.parse::<u32>().ok()?, 0),
        None => return None,
    };
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit() || c == ':') {
        return None;
    }
    let h = match mer {
        Some(p) if (1..=12).contains(&h) => (h % 12) + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    NaiveTime::from_hms_opt(h, m, 0)
}

/// `2h`, `90m`, `90min`, `1.5h`, `2hrs`, `3d`, or a number and a unit
/// token (`2 hours`). Returns the length and how many tokens it took.
fn length(a: &str, b: Option<&str>) -> Option<(Duration, usize)> {
    let split = a
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(a.len());
    let (n, unit, used) = if split == a.len() {
        (a, b?, 2)
    } else {
        (&a[..split], &a[split..], 1)
    };
    let n: f64 = n.parse().ok()?;
    let mins = match unit {
        "h" | "hr" | "hrs" | "hour" | "hours" => n * 60.0,
        "m" | "min" | "mins" | "minute" | "minutes" => n,
        "d" | "day" | "days" => n * 1440.0,
        _ => return None,
    };
    (mins > 0.0 && mins <= 60.0 * 24.0 * 366.0)
        .then(|| (Duration::minutes(mins.round() as i64), used))
}

fn is_dash(s: &str) -> bool {
    matches!(s, "-" | "–" | "to" | "until" | "till")
}

/// Reads `text` as of `now` (local).
pub fn parse(text: &str, now: NaiveDateTime, cals: &[Cal]) -> Quick {
    let today = now.date();
    let raw: Vec<&str> = text.split_whitespace().collect();
    let low: Vec<String> = raw
        .iter()
        .map(|t| t.to_lowercase().trim_end_matches(',').to_string())
        .collect();
    let n = raw.len();
    let mut used = vec![false; n];
    // Which tokens are part of the location.
    let mut place = vec![false; n];
    let mut date: Option<NaiveDate> = None;
    let mut start: Option<NaiveTime> = None;
    let mut end: Option<NaiveTime> = None;
    let mut len: Option<Duration> = None;
    let mut calendar = None;
    let mut joiners: Vec<usize> = Vec::new();
    let at = |i: usize| low.get(i).map(String::as_str);
    let mut i = 0;
    let mut in_place = false;
    while i < n {
        let t = low[i].as_str();
        let before = i;
        let mut took = 0;
        // Days.
        if date.is_none() {
            if matches!(t, "today" | "tod") {
                date = Some(today);
                took = 1;
            } else if matches!(t, "tomorrow" | "tmrw" | "tmr") {
                date = Some(today + Duration::days(1));
                took = 1;
            } else if let Some(w) = weekday(t) {
                let ahead = (7 + w.num_days_from_monday() as i64
                    - today.weekday().num_days_from_monday() as i64)
                    % 7;
                date = Some(today + Duration::days(ahead));
                took = 1;
            } else if t == "next"
                && let Some(w) = at(i + 1).and_then(weekday)
            {
                let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
                date = Some(monday + Duration::days(7 + w.num_days_from_monday() as i64));
                took = 2;
            } else if let Some(d) = numeric_date(t, today) {
                date = Some(d);
                took = 1;
            } else if let Some(m) = month(t)
                && let Some(d) = at(i + 1).and_then(day_num)
                && let Some(x) = upcoming(today, m, d)
            {
                date = Some(x);
                took = 2;
            } else if let Some(d) = day_num(t)
                && let Some(m) = at(i + 1).and_then(month)
                && let Some(x) = upcoming(today, m, d)
            {
                date = Some(x);
                took = 2;
            }
        }
        // Times and ranges.
        if took == 0 && start.is_none() {
            let mer = |j: usize| match at(j) {
                Some("pm") => Some(true),
                Some("am") => Some(false),
                _ => None,
            };
            let after_at = i > 0 && low[i - 1] == "at";
            // `13-14`, `1-2pm`, `13:00-14:30` in one token.
            if let Some((a, b)) = t.split_once(['-', '–'])
                && !a.is_empty()
                && !b.is_empty()
            {
                let pm = if b.ends_with("pm") {
                    Some(true)
                } else if b.ends_with("am") {
                    Some(false)
                } else {
                    mer(i + 1)
                };
                let e = time(b, true, pm);
                // `1-2pm`: the start takes the end's meridiem when it fits.
                let s = time(a, true, None).map(|s| match (pm, e) {
                    (Some(true), Some(e)) if !a.ends_with("am") && s.hour() < 12 => {
                        let pm_s = s + Duration::hours(12);
                        if pm_s <= e { pm_s } else { s }
                    }
                    _ => s,
                });
                if let (Some(s), Some(e)) = (s, e)
                    && a.chars().next().is_some_and(|c| c.is_ascii_digit())
                {
                    start = Some(s);
                    end = Some(e);
                    took = 1 + usize::from(mer(i + 1).is_some() && !b.ends_with('m'));
                }
            } else if let Some(s) = time(t, after_at, mer(i + 1)) {
                start = Some(s);
                took = 1 + usize::from(mer(i + 1).is_some());
                // `13:00 - 14:30`, `1pm to 2pm`.
                if let Some(d) = at(i + took)
                    && is_dash(d)
                    && let Some(e) = at(i + took + 1).and_then(|x| time(x, true, mer(i + took + 2)))
                {
                    end = Some(e);
                    took += 2 + usize::from(mer(i + took + 2).is_some());
                }
            }
        }
        if took == 0
            && t == "for"
            && len.is_none()
            && let Some((d, k)) = at(i + 1).and_then(|a| length(a, at(i + 2)))
        {
            len = Some(d);
            took = 1 + k;
        }
        if took > 0 {
            for u in used.iter_mut().skip(i).take(took) {
                *u = true;
            }
            in_place = false;
            if before > 0 && matches!(low[before - 1].as_str(), "at" | "on" | "from") {
                joiners.push(before - 1);
            }
            i += took;
            continue;
        }
        if let Some(tag) = raw[i].strip_prefix('#')
            && !tag.is_empty()
            && calendar.is_none()
        {
            let tag = tag.to_lowercase();
            let exact = cals
                .iter()
                .find(|c| c.id.to_lowercase() == tag || c.name.to_lowercase() == tag);
            let prefix = || {
                cals.iter().find(|c| {
                    c.id.to_lowercase().starts_with(&tag) || c.name.to_lowercase().starts_with(&tag)
                })
            };
            if let Some(c) = exact.or_else(prefix) {
                calendar = Some((c.account.clone(), c.id.clone()));
                used[i] = true;
                in_place = false;
                i += 1;
                continue;
            }
        }
        if raw[i].starts_with('@') && raw[i].len() > 1 {
            in_place = true;
        }
        if in_place {
            place[i] = true;
            used[i] = true;
        }
        i += 1;
    }
    for j in joiners {
        used[j] = true;
        place[j] = false;
    }
    let title = (0..n)
        .filter(|j| !used[*j])
        .map(|j| raw[j])
        .collect::<Vec<_>>()
        .join(" ");
    let location = (0..n)
        .filter(|j| place[*j])
        .map(|j| raw[j])
        .collect::<Vec<_>>()
        .join(" ")
        .trim_start_matches('@')
        .to_string();
    let when = match start {
        Some(s) => {
            let mut day = date.unwrap_or(today);
            if date.is_none() && s < now.time() {
                day += Duration::days(1);
            }
            let s = day.and_time(s);
            let e = match (end, len) {
                (Some(e), _) => {
                    let mut e = s.date().and_time(e);
                    if e <= s {
                        e += Duration::days(1);
                    }
                    e
                }
                (None, Some(l)) => s + l,
                (None, None) => s + Duration::hours(1),
            };
            When::Timed(s, e)
        }
        None => {
            let d = date.unwrap_or(today);
            let days = len.map_or(1, |l| l.num_days().max(1));
            When::AllDay(d, d + Duration::days(days))
        }
    };
    Quick {
        title,
        when,
        location,
        calendar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Friday 2026-11-20, 10:00.
    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 20)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap()
    }

    fn cals() -> Vec<Cal> {
        vec![
            Cal {
                account: "cloud".into(),
                id: "personal".into(),
                name: "Personal".into(),
            },
            Cal {
                account: "cloud".into(),
                id: "fam-1".into(),
                name: "Family".into(),
            },
            Cal {
                account: "work".into(),
                id: "work".into(),
                name: "Work stuff".into(),
            },
        ]
    }

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn at(m: u32, day: u32, h: u32, min: u32) -> NaiveDateTime {
        d(m, day).and_hms_opt(h, min, 0).unwrap()
    }

    fn q(s: &str) -> Quick {
        parse(s, now(), &cals())
    }

    #[test]
    fn the_example() {
        let r = q("Lunch with Anna tomorrow 13:00 @Café Central #family");
        assert_eq!(r.title, "Lunch with Anna");
        assert_eq!(r.when, When::Timed(at(11, 21, 13, 0), at(11, 21, 14, 0)));
        assert_eq!(r.location, "Café Central");
        assert_eq!(r.calendar, Some(("cloud".into(), "fam-1".into())));
    }

    #[test]
    fn days() {
        assert_eq!(q("Call today").when, When::AllDay(d(11, 20), d(11, 21)));
        assert_eq!(q("Call").when, When::AllDay(d(11, 20), d(11, 21)));
        assert_eq!(q("Call").title, "Call");
        // Friday today: "friday" is today, "monday" the coming one.
        assert_eq!(q("x friday").when, When::AllDay(d(11, 20), d(11, 21)));
        assert_eq!(q("x Mon").when, When::AllDay(d(11, 23), d(11, 24)));
        assert_eq!(q("x next friday").when, When::AllDay(d(11, 27), d(11, 28)));
        assert_eq!(q("x next tue").when, When::AllDay(d(11, 24), d(11, 25)));
        assert_eq!(q("x 21.11.").when, When::AllDay(d(11, 21), d(11, 22)));
        assert_eq!(q("x 21/11").when, When::AllDay(d(11, 21), d(11, 22)));
        assert_eq!(q("x 2026-12-01").when, When::AllDay(d(12, 1), d(12, 2)));
        assert_eq!(q("x nov 21").when, When::AllDay(d(11, 21), d(11, 22)));
        assert_eq!(q("x 3rd December").when, When::AllDay(d(12, 3), d(12, 4)));
        let next_year = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        assert_eq!(
            q("x 5.1.").when,
            When::AllDay(next_year, next_year.succ_opt().unwrap())
        );
        assert_eq!(
            q("x 1.2.2027").when,
            When::AllDay(
                NaiveDate::from_ymd_opt(2027, 2, 1).unwrap(),
                NaiveDate::from_ymd_opt(2027, 2, 2).unwrap()
            )
        );
        // "on" leaves the title with the day; other words stay.
        assert_eq!(q("Party on saturday").title, "Party");
        assert_eq!(
            q("Trip to Rome on dec 4 for 3 days").when,
            When::AllDay(d(12, 4), d(12, 7))
        );
        assert_eq!(q("Trip to Rome on dec 4 for 3 days").title, "Trip to Rome");
        // A lone "may" is a word, not a month.
        assert_eq!(q("We may meet").title, "We may meet");
    }

    #[test]
    fn times() {
        assert_eq!(
            q("x 13:00").when,
            When::Timed(at(11, 20, 13, 0), at(11, 20, 14, 0))
        );
        // Passed today without a day: tomorrow.
        assert_eq!(
            q("x 9:00").when,
            When::Timed(at(11, 21, 9, 0), at(11, 21, 10, 0))
        );
        assert_eq!(
            q("x tomorrow 1pm").when,
            When::Timed(at(11, 21, 13, 0), at(11, 21, 14, 0))
        );
        assert_eq!(
            q("x tomorrow 1:30 pm").when,
            When::Timed(at(11, 21, 13, 30), at(11, 21, 14, 30))
        );
        assert_eq!(
            q("x tomorrow 12am").when,
            When::Timed(at(11, 21, 0, 0), at(11, 21, 1, 0))
        );
        assert_eq!(
            q("x mon 13-14").when,
            When::Timed(at(11, 23, 13, 0), at(11, 23, 14, 0))
        );
        assert_eq!(
            q("x mon 1-2pm").when,
            When::Timed(at(11, 23, 13, 0), at(11, 23, 14, 0))
        );
        assert_eq!(
            q("x mon 11-1pm").when,
            When::Timed(at(11, 23, 11, 0), at(11, 23, 13, 0))
        );
        assert_eq!(
            q("x mon 13:00-14:30").when,
            When::Timed(at(11, 23, 13, 0), at(11, 23, 14, 30))
        );
        assert_eq!(
            q("x mon 13:00 - 14:30").when,
            When::Timed(at(11, 23, 13, 0), at(11, 23, 14, 30))
        );
        assert_eq!(
            q("x mon 1pm to 3pm").when,
            When::Timed(at(11, 23, 13, 0), at(11, 23, 15, 0))
        );
        assert_eq!(
            q("x mon 22:00-1:00").when,
            When::Timed(at(11, 23, 22, 0), at(11, 24, 1, 0))
        );
        assert_eq!(
            q("x mon 13:00 for 2h").when,
            When::Timed(at(11, 23, 13, 0), at(11, 23, 15, 0))
        );
        assert_eq!(
            q("x mon 13:00 for 90 min").when,
            When::Timed(at(11, 23, 13, 0), at(11, 23, 14, 30))
        );
        assert_eq!(
            q("x mon 13:00 for 1.5h").when,
            When::Timed(at(11, 23, 13, 0), at(11, 23, 14, 30))
        );
        let r = q("Dentist at 15 on monday");
        assert_eq!(r.when, When::Timed(at(11, 23, 15, 0), at(11, 23, 16, 0)));
        assert_eq!(r.title, "Dentist");
        // A bare number is not a time.
        let r = q("Room 13 tomorrow");
        assert_eq!(r.title, "Room 13");
        assert_eq!(r.when, When::AllDay(d(11, 21), d(11, 22)));
    }

    #[test]
    fn places_and_calendars() {
        let r = q("Dinner @Luigi's Pizza tomorrow 19:00 #work");
        assert_eq!(r.location, "Luigi's Pizza");
        assert_eq!(r.title, "Dinner");
        assert_eq!(r.calendar, Some(("work".into(), "work".into())));
        assert_eq!(r.when, When::Timed(at(11, 21, 19, 0), at(11, 21, 20, 0)));
        // By name prefix, case-insensitive; exact id first.
        assert_eq!(
            q("x #PERS").calendar,
            Some(("cloud".into(), "personal".into()))
        );
        assert_eq!(q("x #fam").calendar, Some(("cloud".into(), "fam-1".into())));
        // Unknown tags stay in the title.
        let r = q("Release #v2 tomorrow");
        assert_eq!(r.title, "Release #v2");
        assert_eq!(r.calendar, None);
        // "at" inside the place stays.
        assert_eq!(q("x @Home at 13:00").location, "Home");
        assert_eq!(q("x @ ").location, "");
        assert_eq!(q("").title, "");
    }
}

//! iCalendar: VEVENTs out of a resource, and repeating ones expanded into
//! instances (RRULE, RDATE, EXDATE, RECURRENCE-ID overrides) with `rrule`.
//! Time zones are IANA names (what Nextcloud writes); an unknown TZID counts
//! as local time. VTIMEZONE blocks are not read.

use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use icalendar::parser::{Component, Property, read_calendar, unfold};

/// The resource could not be read. Never carries its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IcsError;

/// A DTSTART-like value.
#[derive(Clone, Debug, PartialEq)]
pub enum When {
    Date(NaiveDate),
    Utc(NaiveDateTime),
    /// No zone: the viewer's local time.
    Floating(NaiveDateTime),
    Zoned(NaiveDateTime, chrono_tz::Tz),
}

impl When {
    fn is_date(&self) -> bool {
        matches!(self, When::Date(_))
    }

    /// The instant, with the zone `rrule` needs to repeat it in.
    fn to_rrule(&self) -> DateTime<rrule::Tz> {
        let (naive, tz) = match self {
            When::Date(d) => (d.and_hms_opt(0, 0, 0).expect("midnight"), rrule::Tz::LOCAL),
            When::Utc(n) => (*n, rrule::Tz::UTC),
            When::Floating(n) => (*n, rrule::Tz::LOCAL),
            When::Zoned(n, z) => (*n, rrule::Tz::Tz(*z)),
        };
        local_in(&tz, naive)
    }

    pub fn instant(&self) -> DateTime<Utc> {
        self.to_rrule().with_timezone(&Utc)
    }
}

/// `naive` in `tz`; in a DST gap, an hour later; in an overlap, the first.
fn local_in<T: TimeZone>(tz: &T, naive: NaiveDateTime) -> DateTime<T> {
    tz.from_local_datetime(&naive)
        .earliest()
        .or_else(|| {
            tz.from_local_datetime(&(naive + Duration::hours(1)))
                .earliest()
        })
        .unwrap_or_else(|| tz.from_utc_datetime(&naive))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VEvent {
    pub uid: String,
    pub recurrence_id: Option<When>,
    pub start: Option<When>,
    pub end: Option<When>,
    pub duration: Option<Duration>,
    pub title: String,
    pub location: String,
    pub notes: String,
    pub rrule: Option<String>,
    pub rdates: Vec<When>,
    pub exdates: Vec<When>,
    pub cancelled: bool,
}

/// One occurrence, in local time.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    pub uid: String,
    pub all_day: bool,
    pub start: DateTime<Local>,
    pub end: DateTime<Local>,
    /// All-day: the dates, `end` exclusive.
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub title: String,
    pub location: String,
    pub notes: String,
    pub recurring: bool,
}

fn param<'a>(p: &'a Property, key: &str) -> Option<&'a str> {
    p.params
        .iter()
        .find(|x| x.key.as_str().eq_ignore_ascii_case(key))
        .and_then(|x| x.val.as_ref())
        .map(|v| v.as_str().trim_matches('"'))
}

fn parse_naive(v: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()
}

/// One value of a date or date-time property.
fn parse_when(v: &str, is_date: bool, tzid: Option<&str>) -> Option<When> {
    let v = v.trim();
    if is_date || (v.len() == 8 && !v.contains('T')) {
        return NaiveDate::parse_from_str(v, "%Y%m%d").ok().map(When::Date);
    }
    if let Some(u) = v.strip_suffix('Z') {
        return parse_naive(u).map(When::Utc);
    }
    let n = parse_naive(v)?;
    Some(
        match tzid.and_then(|t| chrono_tz::Tz::from_str(t.trim_start_matches('/')).ok()) {
            Some(tz) => When::Zoned(n, tz),
            None => When::Floating(n),
        },
    )
}

fn when_of(p: &Property) -> Vec<When> {
    let is_date = param(p, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    if param(p, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("PERIOD")) {
        return Vec::new();
    }
    let tzid = param(p, "TZID");
    p.val
        .as_str()
        .split(',')
        .filter_map(|v| parse_when(v, is_date, tzid))
        .collect()
}

/// RFC 5545 DURATION: `[+-]P[nW][nD][T[nH][nM][nS]]`.
pub fn parse_duration(v: &str) -> Option<Duration> {
    let v = v.trim();
    let (neg, v) = match v.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, v.strip_prefix('+').unwrap_or(v)),
    };
    let mut rest = v.strip_prefix('P')?;
    let mut total = Duration::zero();
    let mut in_time = false;
    let mut num = String::new();
    let mut any = false;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            _ => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                any = true;
                total += match (c, in_time) {
                    ('W', false) => Duration::weeks(n),
                    ('D', false) => Duration::days(n),
                    ('H', true) => Duration::hours(n),
                    ('M', true) => Duration::minutes(n),
                    ('S', true) => Duration::seconds(n),
                    _ => return None,
                };
            }
        }
    }
    if !num.is_empty() || !any {
        return None;
    }
    Some(if neg { -total } else { total })
}

fn text(p: &Property) -> String {
    p.val.clone().unescape_text().as_str().to_string()
}

fn vevent(c: &Component) -> VEvent {
    let mut e = VEvent::default();
    for p in &c.properties {
        match p.name.as_str().to_ascii_uppercase().as_str() {
            "UID" => e.uid = p.val.as_str().to_string(),
            "RECURRENCE-ID" => e.recurrence_id = when_of(p).into_iter().next(),
            "DTSTART" => e.start = when_of(p).into_iter().next(),
            "DTEND" => e.end = when_of(p).into_iter().next(),
            "DURATION" => e.duration = parse_duration(p.val.as_str()),
            "SUMMARY" => e.title = text(p),
            "LOCATION" => e.location = text(p),
            "DESCRIPTION" => e.notes = text(p),
            "RRULE" => e.rrule = Some(p.val.as_str().to_string()),
            "RDATE" => e.rdates.extend(when_of(p)),
            "EXDATE" => e.exdates.extend(when_of(p)),
            "STATUS" => e.cancelled = p.val.as_str().eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }
    e
}

/// The VEVENTs of one calendar resource.
pub fn parse(ics: &str) -> Result<Vec<VEvent>, IcsError> {
    let unfolded = unfold(ics);
    let cal = read_calendar(&unfolded).map_err(|_| IcsError)?;
    Ok(cal
        .components
        .iter()
        .filter(|c| c.name.as_str().eq_ignore_ascii_case("VEVENT"))
        .map(vevent)
        .filter(|e| e.start.is_some())
        .collect())
}

/// At most this many occurrences of one series are looked at.
const MAX_STEPS: usize = 20_000;

fn length(e: &VEvent, start: &When) -> Duration {
    if let Some(end) = &e.end {
        let d = end.instant() - start.instant();
        if d >= Duration::zero() {
            return d;
        }
    }
    if let Some(d) = e.duration
        && d >= Duration::zero()
    {
        return d;
    }
    if start.is_date() {
        Duration::days(1)
    } else {
        Duration::zero()
    }
}

/// Days for an all-day event (at least one).
fn days(e: &VEvent, start: NaiveDate) -> i64 {
    match (&e.end, e.duration) {
        (Some(When::Date(end)), _) => (*end - start).num_days().max(1),
        (_, Some(d)) => d.num_days().max(1),
        _ => 1,
    }
}

fn instance(e: &VEvent, start: DateTime<Utc>, recurring: bool) -> Option<Instance> {
    let first = e.start.as_ref()?;
    let all_day = first.is_date();
    let local = start.with_timezone(&Local);
    if all_day {
        let d0 = local.date_naive();
        let d1 = d0
            + Duration::days(days(
                e,
                match first {
                    When::Date(d) => *d,
                    _ => d0,
                },
            ));
        let midnight = |d: NaiveDate| local_in(&Local, d.and_hms_opt(0, 0, 0).expect("midnight"));
        return Some(Instance {
            uid: e.uid.clone(),
            all_day,
            start: midnight(d0),
            end: midnight(d1),
            start_date: d0,
            end_date: d1,
            title: e.title.clone(),
            location: e.location.clone(),
            notes: e.notes.clone(),
            recurring,
        });
    }
    let end = local + length(e, first);
    Some(Instance {
        uid: e.uid.clone(),
        all_day,
        start: local,
        end,
        start_date: local.date_naive(),
        end_date: end.date_naive(),
        title: e.title.clone(),
        location: e.location.clone(),
        notes: e.notes.clone(),
        recurring,
    })
}

fn overlaps(i: &Instance, from: DateTime<Utc>, to: DateTime<Utc>) -> bool {
    let (s, e) = (i.start.with_timezone(&Utc), i.end.with_timezone(&Utc));
    s < to && (e > from || (s == e && s >= from))
}

/// UNTIL taken out of the rule (applied here, so its zone never fails
/// `rrule`'s checks), as an instant.
fn split_until(rule: &str, start: &When) -> (String, Option<DateTime<Utc>>) {
    let mut until = None;
    let parts: Vec<&str> = rule
        .trim()
        .trim_start_matches("RRULE:")
        .split(';')
        .filter(|p| {
            let Some(v) = p.strip_prefix("UNTIL=") else {
                return true;
            };
            until = parse_when(v, false, None).map(|w| match (w, start) {
                // A date UNTIL includes that whole day.
                (When::Date(d), _) => {
                    When::Floating(d.and_hms_opt(23, 59, 59).expect("valid")).instant()
                }
                // A floating UNTIL is in the start's zone.
                (When::Floating(n), When::Zoned(_, z)) => When::Zoned(n, *z).instant(),
                (w, _) => w.instant(),
            });
            false
        })
        .collect();
    (parts.join(";"), until)
}

/// The start instants of a series: the rule (if it parses), RDATEs, minus
/// EXDATEs. A rule `rrule` refuses leaves just the first one.
fn starts(e: &VEvent, to: DateTime<Utc>) -> Vec<DateTime<Utc>> {
    let first = e.start.as_ref().expect("filtered in parse");
    let mut out = vec![first.instant()];
    if let Some(rule) = &e.rrule {
        let (rule, until) = split_until(rule, first);
        let built = rrule::RRule::from_str(&rule).and_then(|r| r.build(first.to_rrule()));
        if let Ok(set) = built {
            out.clear();
            for (n, dt) in set.into_iter().enumerate() {
                let t = dt.with_timezone(&Utc);
                if n >= MAX_STEPS || t >= to || until.is_some_and(|u| t > u) {
                    break;
                }
                out.push(t);
            }
        }
    }
    out.extend(e.rdates.iter().map(When::instant).filter(|t| *t < to));
    let ex: Vec<DateTime<Utc>> = e.exdates.iter().map(When::instant).collect();
    out.retain(|t| !ex.contains(t));
    out.sort();
    out.dedup();
    out
}

/// Every instance of one resource's events overlapping `from`..`to`.
pub fn expand(events: &[VEvent], from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Instance> {
    // Overrides by UID, keyed by the instant they replace.
    let mut moved: BTreeMap<&str, Vec<DateTime<Utc>>> = BTreeMap::new();
    for e in events {
        if let Some(r) = &e.recurrence_id {
            moved.entry(e.uid.as_str()).or_default().push(r.instant());
        }
    }
    let masters: Vec<&str> = events
        .iter()
        .filter(|e| e.recurrence_id.is_none())
        .map(|e| e.uid.as_str())
        .collect();
    let mut out = Vec::new();
    for e in events {
        if e.cancelled {
            continue;
        }
        match &e.recurrence_id {
            Some(_) => {
                let recurring = masters.contains(&e.uid.as_str());
                let start = e.start.as_ref().map(When::instant);
                if let Some(i) = start.and_then(|s| instance(e, s, recurring)) {
                    out.push(i);
                }
            }
            None => {
                let recurring = e.rrule.is_some() || !e.rdates.is_empty();
                let skip = moved.get(e.uid.as_str());
                for s in starts(e, to) {
                    if skip.is_some_and(|m| m.contains(&s)) {
                        continue;
                    }
                    if let Some(i) = instance(e, s, recurring) {
                        out.push(i);
                    }
                }
            }
        }
    }
    out.retain(|i| overlaps(i, from, to));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn cal(body: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//fake//EN\r\n{body}END:VCALENDAR\r\n")
    }

    fn starts_utc(v: &[Instance]) -> Vec<String> {
        let mut s: Vec<String> = v
            .iter()
            .map(|i| {
                i.start
                    .with_timezone(&Utc)
                    .format("%Y-%m-%dT%H:%M")
                    .to_string()
            })
            .collect();
        s.sort();
        s
    }

    #[test]
    fn single_event_with_text_unescaped_and_folded() {
        let ics = cal(
            "BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261120T130000Z\r\nDTEND:20261120T140000Z\r\nSUMMARY:Fake\\, meeting\r\nDESCRIPTION:line one\\nline\r\n  two\r\nLOCATION:Room 1\r\nEND:VEVENT\r\n",
        );
        let ev = parse(&ics).unwrap();
        assert_eq!(ev.len(), 1);
        let i = expand(
            &ev,
            utc("2026-11-01T00:00:00Z"),
            utc("2026-12-01T00:00:00Z"),
        );
        assert_eq!(i.len(), 1);
        assert_eq!(i[0].title, "Fake, meeting");
        assert_eq!(i[0].notes, "line one\nline two");
        assert_eq!(i[0].location, "Room 1");
        assert!(!i[0].recurring && !i[0].all_day);
        assert_eq!(i[0].end - i[0].start, Duration::hours(1));
        assert!(
            expand(
                &ev,
                utc("2026-12-01T00:00:00Z"),
                utc("2027-01-01T00:00:00Z")
            )
            .is_empty()
        );
    }

    #[test]
    fn zoned_weekly_with_utc_until_exdate_and_override() {
        // Nextcloud style: TZID start, UNTIL in UTC.
        let ics = cal(concat!(
            "BEGIN:VEVENT\r\nUID:w\r\nDTSTART;TZID=Europe/Vienna:20261102T090000\r\n",
            "DTEND;TZID=Europe/Vienna:20261102T100000\r\n",
            "RRULE:FREQ=WEEKLY;BYDAY=MO;UNTIL=20261130T080000Z\r\n",
            "EXDATE;TZID=Europe/Vienna:20261109T090000\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:w\r\nRECURRENCE-ID;TZID=Europe/Vienna:20261116T090000\r\n",
            "DTSTART;TZID=Europe/Vienna:20261116T110000\r\nDTEND;TZID=Europe/Vienna:20261116T120000\r\n",
            "SUMMARY:Standup moved\r\nEND:VEVENT\r\n",
        ));
        let ev = parse(&ics).unwrap();
        let i = expand(
            &ev,
            utc("2026-11-01T00:00:00Z"),
            utc("2027-01-01T00:00:00Z"),
        );
        // Vienna is UTC+1 in November.
        assert_eq!(
            starts_utc(&i),
            vec![
                "2026-11-02T08:00",
                "2026-11-16T10:00",
                "2026-11-23T08:00",
                "2026-11-30T08:00"
            ]
        );
        assert!(i.iter().all(|x| x.recurring));
        let moved = i.iter().find(|x| x.title == "Standup moved").unwrap();
        assert_eq!(moved.end - moved.start, Duration::hours(1));
    }

    #[test]
    fn dst_change_keeps_wall_time() {
        let ics = cal(
            "BEGIN:VEVENT\r\nUID:d\r\nDTSTART;TZID=Europe/Vienna:20261020T090000\r\nDURATION:PT30M\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\nSUMMARY:x\r\nEND:VEVENT\r\n",
        );
        let i = expand(
            &parse(&ics).unwrap(),
            utc("2026-10-01T00:00:00Z"),
            utc("2026-12-01T00:00:00Z"),
        );
        // CEST (+2) on 20 and 27 Oct? 25 Oct is the switch: 20th +2, 27th +1.
        assert_eq!(
            starts_utc(&i),
            vec!["2026-10-20T07:00", "2026-10-27T08:00", "2026-11-03T08:00"]
        );
        assert_eq!(i[0].end - i[0].start, Duration::minutes(30));
    }

    #[test]
    fn all_day_yearly_from_long_ago_with_date_until() {
        let ics = cal(
            "BEGIN:VEVENT\r\nUID:b\r\nDTSTART;VALUE=DATE:19900315\r\nDTEND;VALUE=DATE:19900316\r\nRRULE:FREQ=YEARLY\r\nSUMMARY:Fake birthday\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:c\r\nDTSTART;VALUE=DATE:20261123\r\nDTEND;VALUE=DATE:20261126\r\nRRULE:FREQ=DAILY;UNTIL=20261123\r\nSUMMARY:Trip\r\nEND:VEVENT\r\n",
        );
        let ev = parse(&ics).unwrap();
        let i = expand(
            &ev,
            utc("2026-11-01T00:00:00Z"),
            utc("2027-06-01T00:00:00Z"),
        );
        let b: Vec<_> = i.iter().filter(|x| x.uid == "b").collect();
        assert_eq!(b.len(), 1);
        assert!(b[0].all_day);
        assert_eq!(
            b[0].start_date,
            NaiveDate::from_ymd_opt(2027, 3, 15).unwrap()
        );
        assert_eq!(b[0].end_date, NaiveDate::from_ymd_opt(2027, 3, 16).unwrap());
        let c: Vec<_> = i.iter().filter(|x| x.uid == "c").collect();
        assert_eq!(c.len(), 1, "UNTIL as a date includes that day only");
        assert_eq!(
            c[0].end_date,
            NaiveDate::from_ymd_opt(2026, 11, 26).unwrap()
        );
    }

    #[test]
    fn rdate_cancelled_and_broken_rules() {
        let ics = cal(concat!(
            "BEGIN:VEVENT\r\nUID:r\r\nDTSTART:20261101T100000Z\r\nRDATE:20261105T100000Z,20261107T100000Z\r\nSUMMARY:r\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:x\r\nDTSTART:20261101T100000Z\r\nSTATUS:CANCELLED\r\nSUMMARY:x\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:bad\r\nDTSTART:20261102T100000Z\r\nRRULE:FREQ=NOPE\r\nSUMMARY:bad\r\nEND:VEVENT\r\n",
        ));
        let i = expand(
            &parse(&ics).unwrap(),
            utc("2026-11-01T00:00:00Z"),
            utc("2026-12-01T00:00:00Z"),
        );
        assert_eq!(i.iter().filter(|x| x.uid == "r").count(), 3);
        assert_eq!(i.iter().filter(|x| x.uid == "x").count(), 0);
        assert_eq!(
            i.iter().filter(|x| x.uid == "bad").count(),
            1,
            "first one kept"
        );
    }

    #[test]
    fn long_running_daily_series_reaches_the_window() {
        let ics = cal(
            "BEGIN:VEVENT\r\nUID:l\r\nDTSTART:20100101T070000Z\r\nDTEND:20100101T071500Z\r\nRRULE:FREQ=DAILY\r\nSUMMARY:l\r\nEND:VEVENT\r\n",
        );
        let i = expand(
            &parse(&ics).unwrap(),
            utc("2026-11-01T00:00:00Z"),
            utc("2026-11-08T00:00:00Z"),
        );
        assert_eq!(i.len(), 7);
    }

    #[test]
    fn floating_and_unknown_zones_are_local() {
        let ics = cal(
            "BEGIN:VEVENT\r\nUID:f\r\nDTSTART:20261120T090000\r\nSUMMARY:f\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=W. Europe Standard Time:20261120T090000\r\nSUMMARY:u\r\nEND:VEVENT\r\n",
        );
        let i = expand(
            &parse(&ics).unwrap(),
            utc("2026-11-18T00:00:00Z"),
            utc("2026-11-22T00:00:00Z"),
        );
        assert_eq!(i.len(), 2);
        for x in &i {
            assert_eq!(x.start.format("%H:%M").to_string(), "09:00");
            assert_eq!(x.start, x.end);
        }
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("PT1H30M"), Some(Duration::minutes(90)));
        assert_eq!(parse_duration("P1W"), Some(Duration::weeks(1)));
        assert_eq!(parse_duration("P1DT2H"), Some(Duration::hours(26)));
        assert_eq!(parse_duration("-PT5M"), Some(Duration::minutes(-5)));
        assert_eq!(parse_duration("P"), None);
        assert_eq!(parse_duration("PT1"), None);
        assert_eq!(parse_duration("1H"), None);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(parse("BEGIN:VCALENDAR\r\nBEGIN:").is_err());
    }
}

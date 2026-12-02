//! New events: the resource, its UID and the zone it is written in.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;

use super::lines::{Zone, escape, fold, time_lines, utc_stamp, year_of};
use super::{Fields, Times, vtimezone};

/// The local IANA zone: `TZ` if it names one, else the system's.
pub fn local_tz() -> Option<Tz> {
    let from_env = std::env::var("TZ")
        .ok()
        .and_then(|t| Tz::from_str(t.trim_start_matches(':')).ok());
    from_env.or_else(|| {
        iana_time_zone::get_timezone()
            .ok()
            .and_then(|t| Tz::from_str(&t).ok())
    })
}

/// A random UUID (v4), from the kernel; the clock and pid if that fails.
pub fn new_uid() -> String {
    use std::io::Read;
    let mut b = [0u8; 16];
    let ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_ok();
    if !ok {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let h = crate::cache::fnv(&[&n.to_string(), &std::process::id().to_string()]);
        b[..8].copy_from_slice(&h.to_le_bytes());
        b[8..].copy_from_slice(&(n as u64).to_le_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}

/// A new resource with one VEVENT. Timed events go in `tz` (with its
/// VTIMEZONE) when known, else in UTC.
pub fn new_event(uid: &str, f: &Fields, now: DateTime<Utc>, tz: Option<Tz>) -> String {
    let zone = tz.map_or(Zone::Utc, Zone::Tz);
    let mut l: Vec<String> = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//Spectra//Calendar 069//EN".into(),
        "CALSCALE:GREGORIAN".into(),
    ];
    if let (Times::Timed(..), Zone::Tz(tz)) = (&f.times, zone) {
        l.extend(vtimezone(tz, year_of(&f.times)));
    }
    let stamp = utc_stamp(now);
    let (s, e) = time_lines(&f.times, zone);
    l.extend([
        "BEGIN:VEVENT".to_string(),
        format!("UID:{uid}"),
        format!("DTSTAMP:{stamp}"),
        format!("CREATED:{stamp}"),
        format!("LAST-MODIFIED:{stamp}"),
        "SEQUENCE:0".into(),
        format!("SUMMARY:{}", escape(&f.title)),
        s,
        e,
    ]);
    if !f.location.is_empty() {
        l.push(format!("LOCATION:{}", escape(&f.location)));
    }
    if !f.notes.is_empty() {
        l.push(format!("DESCRIPTION:{}", escape(&f.notes)));
    }
    if let Some(r) = f.repeat.rule() {
        l.push(format!("RRULE:{r}"));
    }
    l.push("END:VEVENT".into());
    l.push("END:VCALENDAR".into());
    fold(&l)
}

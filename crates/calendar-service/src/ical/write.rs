//! Writing iCalendar: new events, and patches of a stored resource
//! that change only the edited properties (SEQUENCE+1, DTSTAMP and
//! LAST-MODIFIED now), so alarms, attendees, unknown properties and
//! VTIMEZONEs survive. Lines are unfolded to edit and folded again at 75
//! octets on the way out.

mod event;
mod input;
mod lines;
mod patch;
mod vtimezone;

pub use event::{local_tz, new_event, new_uid};
pub use input::{BadRequest, Fields, Repeat, Times, fields};
pub use lines::escape;
pub use patch::{PatchError, patch};
pub use vtimezone::vtimezone;

#[cfg(test)]
mod tests {
    use super::lines::{fold, unfold_lines};
    use super::patch::old_times;
    use super::*;
    use chrono::{DateTime, NaiveDate, TimeZone, Utc};
    use chrono_tz::Tz;
    use spectra_calendar_core::model::CalendarEventInput;

    use crate::ics::{self, When};

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, 12, 0, 0).unwrap()
    }

    fn input(start: &str, end: &str, all_day: bool) -> CalendarEventInput {
        CalendarEventInput {
            title: "Fake lunch".into(),
            start: start.into(),
            end: end.into(),
            all_day,
            location: "Café, Central".into(),
            notes: "a;b\nc".into(),
            ..Default::default()
        }
    }

    fn timed() -> Fields {
        fields(&input(
            "2026-11-21T13:00:00+01:00",
            "2026-11-21T14:00:00+01:00",
            false,
        ))
        .unwrap()
    }

    #[test]
    fn checks_input() {
        let f = timed();
        assert!(matches!(f.times, Times::Timed(..)));
        assert_eq!(f.repeat, Repeat::None);
        let f = fields(&input("2026-11-21", "2026-11-22", true)).unwrap();
        assert_eq!(
            f.times,
            Times::AllDay(
                NaiveDate::from_ymd_opt(2026, 11, 21).unwrap(),
                NaiveDate::from_ymd_opt(2026, 11, 22).unwrap()
            )
        );
        for (s, e, a) in [
            ("2026-11-21", "2026-11-21", true),
            ("2026-11-21T13:00:00", "2026-11-21T14:00:00", false),
            (
                "2026-11-21T13:00:00+01:00",
                "2026-11-21T12:00:00+01:00",
                false,
            ),
            ("2026-11-21", "2026-11-22", false),
            ("21.11.2026", "22.11.2026", true),
        ] {
            assert!(fields(&input(s, e, a)).is_err(), "{s} {e}");
        }
        let mut i = input("2026-11-21", "2026-11-22", true);
        i.repeat = Some("weekly".into());
        assert_eq!(fields(&i).unwrap().repeat, Repeat::Weekly);
        i.repeat = Some("hourly".into());
        assert!(fields(&i).is_err());
        i.repeat = None;
        i.title = "x".repeat(1001);
        assert!(fields(&i).is_err());
        i.title = "two\nlines".into();
        assert_eq!(fields(&i).unwrap().title, "two lines");
    }

    #[test]
    fn uids_look_like_uuids() {
        let (a, b) = (new_uid(), new_uid());
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
    }

    #[test]
    fn folds_at_75_octets_on_char_boundaries() {
        let long = format!("SUMMARY:{}", "é".repeat(60));
        let out = fold(std::slice::from_ref(&long));
        for l in out.split("\r\n") {
            assert!(l.len() <= 75, "{}", l.len());
        }
        assert_eq!(unfold_lines(&out), vec![long]);
    }

    #[test]
    fn new_event_round_trips_through_the_reader() {
        let tz: Tz = "Europe/Vienna".parse().unwrap();
        let ics = new_event("uid-1", &timed(), now(), Some(tz));
        assert!(ics.contains("DTSTART;TZID=Europe/Vienna:20261121T130000\r\n"));
        assert!(ics.contains("BEGIN:VTIMEZONE\r\nTZID:Europe/Vienna\r\n"));
        assert!(ics.contains("TZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200"));
        assert!(ics.contains("BYDAY=-1SU"));
        assert!(ics.contains("LOCATION:Café\\, Central\r\n"));
        assert!(ics.contains("DESCRIPTION:a\\;b\\nc\r\n"));
        let ev = ics::parse(&ics).unwrap();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].uid, "uid-1");
        assert_eq!(ev[0].title, "Fake lunch");
        assert_eq!(ev[0].location, "Café, Central");
        assert_eq!(ev[0].notes, "a;b\nc");
        assert_eq!(
            ev[0].start.as_ref().unwrap().instant(),
            Utc.with_ymd_and_hms(2026, 11, 21, 12, 0, 0).unwrap()
        );
        // UTC without a zone; a repeat rule; all-day dates.
        let mut f = fields(&input("2026-11-21", "2026-11-23", true)).unwrap();
        f.repeat = Repeat::Yearly;
        let ics = new_event("u2", &f, now(), Some(tz));
        assert!(ics.contains("DTSTART;VALUE=DATE:20261121\r\nDTEND;VALUE=DATE:20261123\r\n"));
        assert!(ics.contains("RRULE:FREQ=YEARLY\r\n"));
        assert!(!ics.contains("VTIMEZONE"));
        let ics = new_event("u3", &timed(), now(), None);
        assert!(ics.contains("DTSTART:20261121T120000Z\r\n"));
    }

    #[test]
    fn zone_without_dst_has_one_standard() {
        let tz: Tz = "Asia/Tokyo".parse().unwrap();
        let v = vtimezone(tz, 2026).join("\n");
        assert!(v.contains("BEGIN:STANDARD\nDTSTART:19700101T000000\nTZOFFSETFROM:+0900"));
        let ny: Tz = "America/New_York".parse().unwrap();
        let v = vtimezone(ny, 2026).join("\n");
        assert!(v.contains("DTSTART:20260308T020000\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU"));
        assert!(v.contains("DTSTART:20261101T020000\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU"));
    }

    const RICH: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nX-KEEP:tz\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:u1\r\nDTSTAMP:20200101T000000Z\r\nSEQUENCE:3\r\nSUMMARY;LANGUAGE=de:Old fake title that is long enough to be folded by the writer of it\r\n  yes\r\nDTSTART;TZID=Europe/Berlin:20261121T100000\r\nDURATION:PT1H\r\nX-UNKNOWN;P=1:keep me\r\nATTENDEE;CN=Fake:mailto:fake@example.invalid\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:alarm text\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn patch_changes_only_what_changed() {
        let old = &ics::parse(RICH).unwrap()[0];
        assert_eq!(
            old.title,
            "Old fake title that is long enough to be folded by the writer of it yes"
        );
        // Same times, same title, new location: only LOCATION, SEQUENCE,
        // DTSTAMP and LAST-MODIFIED change.
        let f = Fields {
            title: old.title.clone(),
            location: "Room 1".into(),
            notes: String::new(),
            times: old_times(old).unwrap(),
            repeat: Repeat::None,
        };
        let out = patch(RICH, "u1", &f, now(), None).unwrap();
        let lines = unfold_lines(&out);
        assert!(lines.contains(&"SUMMARY;LANGUAGE=de:Old fake title that is long enough to be folded by the writer of it yes".to_string()));
        assert!(lines.contains(&"DTSTART;TZID=Europe/Berlin:20261121T100000".to_string()));
        assert!(lines.contains(&"DURATION:PT1H".to_string()));
        assert!(lines.contains(&"SEQUENCE:4".to_string()));
        assert!(lines.contains(&"DTSTAMP:20261120T120000Z".to_string()));
        assert!(lines.contains(&"LAST-MODIFIED:20261120T120000Z".to_string()));
        assert!(lines.contains(&"X-UNKNOWN;P=1:keep me".to_string()));
        assert!(lines.contains(&"ATTENDEE;CN=Fake:mailto:fake@example.invalid".to_string()));
        assert!(
            lines.contains(&"DESCRIPTION:alarm text".to_string()),
            "alarm kept"
        );
        assert!(lines.contains(&"X-KEEP:tz".to_string()));
        // LOCATION goes before the VALARM.
        let loc = lines.iter().position(|l| l == "LOCATION:Room 1").unwrap();
        let alarm = lines.iter().position(|l| l == "BEGIN:VALARM").unwrap();
        assert!(loc < alarm);
        assert_eq!(
            lines.iter().filter(|l| l.starts_with("SEQUENCE")).count(),
            1
        );
        let back = &ics::parse(&out).unwrap()[0];
        assert_eq!(back.location, "Room 1");
        assert_eq!(back.notes, "", "the alarm's description is not the event's");
    }

    #[test]
    fn patch_moves_times_in_the_events_zone() {
        let berlin: Tz = "Europe/Berlin".parse().unwrap();
        let f = Fields {
            title: "New".into(),
            location: String::new(),
            notes: "n".into(),
            times: Times::Timed(
                DateTime::parse_from_rfc3339("2026-11-22T09:00:00+00:00").unwrap(),
                DateTime::parse_from_rfc3339("2026-11-22T11:30:00+00:00").unwrap(),
            ),
            repeat: Repeat::None,
        };
        let out = patch(RICH, "u1", &f, now(), None).unwrap();
        let lines = unfold_lines(&out);
        assert!(lines.contains(&"DTSTART;TZID=Europe/Berlin:20261122T100000".to_string()));
        assert!(lines.contains(&"DTEND;TZID=Europe/Berlin:20261122T123000".to_string()));
        assert!(!lines.iter().any(|l| l.starts_with("DURATION")));
        assert!(lines.contains(&"SUMMARY:New".to_string()));
        let back = &ics::parse(&out).unwrap()[0];
        assert_eq!(back.notes, "n");
        assert_eq!(
            back.start.as_ref().unwrap(),
            &When::Zoned(
                NaiveDate::from_ymd_opt(2026, 11, 22)
                    .unwrap()
                    .and_hms_opt(10, 0, 0)
                    .unwrap(),
                berlin
            )
        );
        // To all day: dates, the zone dropped.
        let mut g = f.clone();
        g.times = Times::AllDay(
            NaiveDate::from_ymd_opt(2026, 11, 22).unwrap(),
            NaiveDate::from_ymd_opt(2026, 11, 23).unwrap(),
        );
        let out = patch(RICH, "u1", &g, now(), None).unwrap();
        assert!(out.contains("DTSTART;VALUE=DATE:20261122\r\n"));
        assert!(out.contains("DTEND;VALUE=DATE:20261123\r\n"));
        assert!(!out.contains("TZID=Europe/Berlin:2026"));
        // A floating event moved gets the local zone and its VTIMEZONE.
        let floating = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:f\r\nDTSTART:20261121T100000\r\nSUMMARY:x\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let vienna: Tz = "Europe/Vienna".parse().unwrap();
        let out = patch(floating, "f", &f, now(), Some(vienna)).unwrap();
        assert!(out.contains("DTSTART;TZID=Europe/Vienna:20261122T100000\r\n"));
        assert!(out.contains("BEGIN:VTIMEZONE\r\nTZID:Europe/Vienna\r\n"));
        assert!(out.find("BEGIN:VTIMEZONE").unwrap() < out.find("BEGIN:VEVENT").unwrap());
        assert!(out.contains("SEQUENCE:1\r\n"));
    }

    #[test]
    fn patch_refuses_repeating_and_unknown() {
        let f = timed();
        let rec = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:r\r\nDTSTART:20261121T100000Z\r\nRRULE:FREQ=DAILY\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(patch(rec, "r", &f, now(), None), Err(PatchError::Recurring));
        assert_eq!(patch(rec, "x", &f, now(), None), Err(PatchError::NotFound));
        assert_eq!(
            patch("junk", "x", &f, now(), None),
            Err(PatchError::NotFound)
        );
    }
}

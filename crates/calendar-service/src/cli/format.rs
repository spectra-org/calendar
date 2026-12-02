//! What `list` and `status` print: accounts, their syncs and the
//! calendar ids `[calendar.accounts.calendars]` takes. Event text never.

use chrono::{DateTime, Local};
use spectra_calendar_core::model::{CalendarAccountInfo, CalendarInfo};

fn time(t: u64) -> String {
    DateTime::from_timestamp(t as i64, 0)
        .map(|d| d.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| t.to_string())
}

fn account_line(a: &CalendarAccountInfo) -> String {
    let mut s = format!("{}: {}", a.name, a.status);
    if let Some(e) = &a.error {
        s.push_str(&format!(" ({e})"));
    }
    if let Some(t) = a.offline_since {
        s.push_str(&format!(", failing since {}", time(t)));
    }
    match a.last_sync {
        Some(t) => s.push_str(&format!(", last sync {}", time(t))),
        None => s.push_str(", never synced"),
    }
    s
}

pub fn off_note(c: &CalendarInfo) -> Option<&'static str> {
    if !c.enable {
        Some("calendar is off: set [calendar] enable = true")
    } else if c.accounts.is_empty() {
        Some("no accounts: run `spectra calendar login <url>` or add [[calendar.accounts]]")
    } else {
        None
    }
}

/// `  (shared by Anna)`, `  (shared with 2)`, `  (shared)` or nothing.
fn shared_note(s: Option<&spectra_calendar_core::model::CalendarShared>) -> String {
    match s {
        None => String::new(),
        Some(s) => match (s.by.as_str(), &s.owner, s.with) {
            ("other", Some(o), _) => format!("  (shared by {o})"),
            ("you", _, Some(n)) => format!("  (shared with {n})"),
            _ => "  (shared)".into(),
        },
    }
}

/// Accounts and their calendars with the ids `[calendar.accounts.calendars]` takes.
pub fn format_list(c: &CalendarInfo) -> String {
    if let Some(n) = off_note(c) {
        return format!("{n}\n");
    }
    let mut out = String::new();
    for a in &c.accounts {
        out.push_str(&account_line(a));
        out.push('\n');
        if a.calendars.is_empty() {
            out.push_str("  (no calendars known yet: run `spectra calendar sync`)\n");
        }
        let w = a.calendars.iter().map(|x| x.id.len()).max().unwrap_or(0);
        for x in &a.calendars {
            out.push_str(&format!(
                "  {:w$}  {}  {}{}{}{}\n",
                x.id,
                x.color,
                x.name,
                if !x.enable {
                    "  (off)"
                } else if !x.shown {
                    "  (hidden)"
                } else {
                    ""
                },
                if x.writable { "" } else { "  (read-only)" },
                shared_note(x.shared.as_ref()),
            ));
        }
    }
    out
}

pub fn format_status(c: &CalendarInfo) -> String {
    if let Some(n) = off_note(c) {
        return format!("{n}\n");
    }
    let mut out = String::new();
    for a in &c.accounts {
        out.push_str(&account_line(a));
        out.push('\n');
    }
    out.push_str(&format!(
        "events {} .. {}; while sharing: {}; now: {}\n",
        c.from,
        c.to,
        c.sharing,
        match c.private.as_str() {
            "none" => "shown",
            p => p,
        }
    ));
    out
}

#[cfg(test)]
mod tests {
    use spectra_calendar_core::model::CalendarCalInfo;

    use super::*;

    #[test]
    fn list_shows_ids_and_off() {
        let c = CalendarInfo {
            enable: true,
            accounts: vec![CalendarAccountInfo {
                name: "cloud".into(),
                status: "ok".into(),
                error: None,
                offline_since: None,
                last_sync: None,
                web_url: None,
                calendars: vec![
                    CalendarCalInfo {
                        id: "personal".into(),
                        name: "Personal".into(),
                        color: "#0082c9".into(),
                        enable: true,
                        shown: true,
                        writable: true,
                        shared: Some(spectra_calendar_core::model::CalendarShared {
                            by: "other".into(),
                            owner: Some("Anna".into()),
                            with: None,
                        }),
                    },
                    CalendarCalInfo {
                        id: "contact_birthdays".into(),
                        name: "Birthdays".into(),
                        color: "blue".into(),
                        enable: false,
                        shown: false,
                        writable: false,
                        shared: Some(spectra_calendar_core::model::CalendarShared {
                            by: "you".into(),
                            owner: None,
                            with: Some(2),
                        }),
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(
            format_list(&c),
            "cloud: ok, never synced\n  personal           #0082c9  Personal  (shared by Anna)\n  contact_birthdays  blue  Birthdays  (off)  (read-only)  (shared with 2)\n"
        );
        assert!(format_list(&CalendarInfo::default()).starts_with("calendar is off"));
        let st = format_status(&c);
        assert!(st.contains("while sharing: busy; now: shown"), "{st}");
    }

    #[test]
    fn account_line_with_error() {
        let a = CalendarAccountInfo {
            name: "cloud".into(),
            status: "error".into(),
            error: Some("auth".into()),
            offline_since: None,
            last_sync: None,
            web_url: None,
            calendars: vec![],
            ..Default::default()
        };
        assert_eq!(account_line(&a), "cloud: error (auth), never synced");
    }
}

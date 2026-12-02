//! The calendar config's tests.

use super::*;

fn cfg(t: &str) -> Config {
    toml::from_str(t).unwrap()
}

const ACCOUNT: &str = "[[accounts]]\nname = \"cloud\"\nurl = \"https://cloud.example.invalid\"\n";

#[test]
fn defaults() {
    let c = cfg("");
    c.validate().unwrap();
    assert!(!c.enable);
    assert_eq!(c.refresh_min, 15);
    assert_eq!(c.week_start, WeekStart::Monday);
    assert_eq!(c.time_format, TimeFormat::H24);
    assert_eq!(c.widget.size, Size::M);
    assert_eq!(c.widget.view, View::Agenda);
    assert_eq!(c.widget.look, Look::Quiet);
    assert!(c.widget.expand && c.widget.enable);
    assert_eq!(c.widget.position, Position::TopLeft);
    assert_eq!(c.widget.height, None);
    assert_eq!(c.modes.sharing, Privacy::Busy);
    assert_eq!(c.lock.look, LockLook::LineCount);
    assert_eq!(c.lock.empty, LockEmpty::Hidden);
}

#[test]
fn edit_keys_parse_and_validate() {
    let c = cfg("");
    assert!(c.edit);
    assert_eq!(c.undo_sec, 6);
    assert_eq!(c.default_calendar, None);
    assert_eq!(c.widget.toggles, Toggles::Sheet);
    assert_eq!(
        cfg("[widget]\ntoggles = \"chips\"").widget.toggles,
        Toggles::Chips
    );
    let c = cfg(&format!(
        "edit = false\nundo_sec = 0\ndefault_calendar = \"cloud/personal\"\n{ACCOUNT}"
    ));
    c.validate().unwrap();
    assert!(!c.edit);
    assert_eq!(c.undo_sec, 0);
    assert_eq!(c.default_calendar.as_deref(), Some("cloud/personal"));
    cfg("undo_sec = 30").validate().unwrap();
    for (t, want) in [
        ("undo_sec = 31".to_string(), "calendar: undo_sec"),
        (
            format!("default_calendar = \"other/personal\"\n{ACCOUNT}"),
            "calendar: default_calendar",
        ),
        (
            format!("default_calendar = \"cloud\"\n{ACCOUNT}"),
            "calendar: default_calendar",
        ),
        (
            format!("default_calendar = \"cloud/\"\n{ACCOUNT}"),
            "calendar: default_calendar",
        ),
    ] {
        let e = format!("{:#}", cfg(&t).validate().unwrap_err());
        assert!(e.starts_with(want), "{t}: {e}");
    }
    assert!(toml::from_str::<Config>("undo_sec = -1").is_err());
}

#[test]
fn widget_shared_mark_parses() {
    assert_eq!(cfg("").widget.shared_mark, SharedMark::End);
    for (v, want) in [
        ("end", SharedMark::End),
        ("marker", SharedMark::Marker),
        ("off", SharedMark::Off),
    ] {
        let w = cfg(&format!("[widget]\nshared_mark = \"{v}\"")).widget;
        assert_eq!(w.shared_mark, want);
        assert_eq!(w.shared_mark.as_str(), v);
    }
    // The boolean form is a config error.
    for bad in ["\"yes\"", "true", "false"] {
        let t = format!("[widget]\nshared_mark = {bad}");
        assert!(toml::from_str::<Config>(&t).is_err(), "{t}");
    }
}

#[test]
fn widget_month_parses() {
    assert_eq!(cfg("").widget.month, Month::Split);
    assert_eq!(cfg("[widget]\nmonth = \"bars\"").widget.month, Month::Bars);
    assert_eq!(cfg("[widget]\nmonth = \"heat\"").widget.month, Month::Heat);
    assert_eq!(Month::Split.as_str(), "split");
    assert!(toml::from_str::<Config>("[widget]\nmonth = \"dots\"").is_err());
}

#[test]
fn widget_place_parses() {
    let c = cfg("");
    assert_eq!(
        (c.widget.place, c.widget.dock),
        (Place::Float, DockLook::Panel)
    );
    let c = cfg("[widget]\nplace = \"dock\"\ndock = \"card\"\nposition = \"top-right\"");
    c.validate().unwrap();
    assert_eq!(
        (c.widget.place, c.widget.dock),
        (Place::Dock, DockLook::Card)
    );
    assert!(toml::from_str::<Config>("[widget]\nplace = \"bar\"").is_err());
    let e = format!(
        "{:#}",
        cfg("[widget]\nplace = \"dock\"\nposition = \"center\"")
            .validate()
            .unwrap_err()
    );
    assert!(e.starts_with("calendar: widget.place"), "{e}");
}

#[test]
fn full_section_parses() {
    let c = cfg(concat!(
        "enable = true\nrefresh_min = 30\nweek_start = \"sunday\"\ntime_format = \"12h\"\n",
        "[[accounts]]\nname = \"cloud\"\nkind = \"caldav\"\nurl = \"https://cloud.example.invalid/remote.php/dav\"\n",
        "username = \"me\"\npassword_file = \"/run/secrets/cal\"\npassword_command = \"pass show cal\"\n",
        "[accounts.calendars]\npersonal = { color = \"#ff8800\", name = \"Mine\" }\n",
        "contact_birthdays = { enable = false }\nwork = { color = \"teal\" }\n",
        "[widget]\nsize = \"l\"\nview = \"days\"\nlook = \"balanced\"\nexpand = false\nmonitor = \"DP-3\"\n",
        "position = \"bottom-left\"\nfollow = \"off\"\nfollow_monitors = [\"main\"]\nheight = 640\n",
        "[modes]\nsharing = \"hidden\"\n[lock]\nlook = \"two\"\nempty = \"text\"\n",
    ));
    c.validate().unwrap();
    let a = &c.accounts[0];
    assert_eq!(a.kind, Kind::Caldav);
    assert_eq!(a.calendars["personal"].color.as_deref(), Some("#ff8800"));
    assert!(!a.calendars["contact_birthdays"].enable);
    assert!(a.calendars["work"].enable);
    assert_eq!(c.widget.size, Size::L);
    assert_eq!(c.widget.view, View::Days);
    assert_eq!(c.widget.height, Some(640));
    assert_eq!(c.modes.sharing, Privacy::Hidden);
    assert_eq!(c.lock.look, LockLook::Two);
    assert_eq!(
        cfg("[lock]\nlook = \"line+count\"").lock.look,
        LockLook::LineCount
    );
}

#[test]
fn unknown_keys_and_values_are_refused() {
    for t in [
        "enabel = true",
        "week_start = \"friday\"",
        "time_format = \"24\"",
        "[widget]\nsize = \"xl\"",
        "[widget]\nview = \"year\"",
        "[widget]\nlook = \"loud\"",
        "[widget]\ntoggles = \"menu\"",
        "[modes]\nsharing = \"blur\"",
        "[modes]\ngaming = \"busy\"",
        "[lock]\nlook = \"all\"",
        "[lock]\nempty = \"none\"",
        "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\nkind = \"ics\"",
        "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\npassword = \"secret\"",
        "[[accounts]]\nname = \"a\"",
        "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\n[accounts.calendars]\np = { colour = \"red\" }",
    ] {
        assert!(toml::from_str::<Config>(t).is_err(), "{t}");
    }
}

#[test]
fn validate_rejects() {
    let cases: &[(&str, &str)] = &[
        ("refresh_min = 4", "calendar: refresh_min"),
        ("refresh_min = 241", "calendar: refresh_min"),
        (
            "[[accounts]]\nname = \"\"\nurl = \"https://x\"",
            "calendar: accounts: name",
        ),
        (
            "[[accounts]]\nname = \"a b\"\nurl = \"https://x\"",
            "calendar: accounts: name",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"ftp://x\"",
            "calendar: accounts.a: url",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"cloud.example\"",
            "calendar: accounts.a: url",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"https://\"",
            "calendar: accounts.a: url",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"http://cloud.example\"",
            "calendar: accounts.a: url must be https",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"http://localhost.evil.example\"",
            "calendar: accounts.a: url",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\nusername = \"\"",
            "calendar: accounts.a: username",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\npassword_command = \" \"",
            "calendar: accounts.a: password_command",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\npassword_file = \"\"",
            "calendar: accounts.a: password_file",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\n[accounts.calendars]\np = { color = \"#ff88\" }",
            "calendar: accounts.a: calendars.p: color",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\n[accounts.calendars]\np = { color = \"orange\" }",
            "calendar: accounts.a: calendars.p: color",
        ),
        (
            "[[accounts]]\nname = \"a\"\nurl = \"https://x\"\n[accounts.calendars]\np = { name = \"\" }",
            "calendar: accounts.a: calendars.p: name",
        ),
        ("[widget]\nmonitor = \"\"", "calendar: widget.monitor"),
        ("[widget]\nheight = 100", "calendar: widget.height"),
        ("[widget]\nheight = 5000", "calendar: widget.height"),
        (
            "[widget]\nfollow_monitors = [\"desc:\"]",
            "calendar: widget.follow_monitors",
        ),
    ];
    for (t, want) in cases {
        let e = format!("{:#}", cfg(t).validate().unwrap_err());
        assert!(e.starts_with(want), "{t}: {e}");
    }
    let twice = format!("{ACCOUNT}{ACCOUNT}");
    let e = cfg(&twice).validate().unwrap_err().to_string();
    assert!(e.contains("used twice"), "{e}");
}

#[test]
fn web_url_parses_and_defaults() {
    let set = cfg(
        "[[accounts]]\nname = \"a\"\nurl = \"https://x.invalid/dav\"\nweb_url = \"https://x.invalid/cal\"",
    );
    set.validate().unwrap();
    assert_eq!(
        set.accounts[0].web_url().as_deref(),
        Some("https://x.invalid/cal")
    );
    // Nextcloud: the part before /remote.php/dav, then /apps/calendar/.
    let nc = cfg(
        "[[accounts]]\nname = \"a\"\nurl = \"https://cloud.example.invalid/nc/remote.php/dav/calendars/me/\"",
    );
    assert_eq!(
        nc.accounts[0].web_url().as_deref(),
        Some("https://cloud.example.invalid/nc/apps/calendar/")
    );
    // Anything else: none.
    let other = cfg("[[accounts]]\nname = \"a\"\nurl = \"http://127.0.0.1:5232/me/\"");
    assert_eq!(other.accounts[0].web_url(), None);
    // A local Nextcloud over http: no default (the browser link is https only).
    let local = cfg("[[accounts]]\nname = \"a\"\nurl = \"http://localhost/remote.php/dav\"");
    assert_eq!(local.accounts[0].web_url(), None);
}

#[test]
fn web_url_must_be_https() {
    for (u, want) in [
        (
            "http://x.invalid/cal",
            "calendar: accounts.a: web_url must be https",
        ),
        (
            "http://localhost/cal",
            "calendar: accounts.a: web_url must be https",
        ),
        ("x.invalid", "calendar: accounts.a: web_url must be https"),
        ("https://", "calendar: accounts.a: web_url has no host"),
        (
            "javascript:alert(1)",
            "calendar: accounts.a: web_url must be https",
        ),
    ] {
        let t = format!("[[accounts]]\nname = \"a\"\nurl = \"https://x\"\nweb_url = \"{u}\"");
        let e = format!("{:#}", cfg(&t).validate().unwrap_err());
        assert!(e.starts_with(want), "{u}: {e}");
    }
}
#[test]
fn local_http_is_allowed() {
    for u in [
        "http://127.0.0.1:5232/",
        "http://localhost/dav",
        "http://[::1]:8080",
        "https://cloud.example.invalid:8443/x",
        "https://me@cloud.example.invalid/",
    ] {
        assert_eq!(check_url(u), Ok(()), "{u}");
    }
    assert!(check_url("http://me@127.0.0.1.evil.example/").is_err());
}

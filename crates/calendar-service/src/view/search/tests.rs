use super::*;

fn ev(id: &str, start_ts: i64, title: &str, location: &str, notes: &str) -> CalendarEvent {
    CalendarEvent {
        id: id.into(),
        start_ts,
        end_ts: start_ts + 3600,
        title: title.into(),
        location: location.into(),
        notes: notes.into(),
        ..Default::default()
    }
}

fn all() -> CalendarEvents {
    CalendarEvents {
        events: vec![
            ev("c", 300, "Lunch with Anna", "Café Prückel", ""),
            ev("a", 100, "Dentist", "Praterstraße 1", "bring the card"),
            ev("b", 200, "Team sync", "", "Anna presents"),
        ],
        hidden: false,
    }
}

fn ids(f: &CalendarFound) -> Vec<&str> {
    f.events.iter().map(|e| e.id.as_str()).collect()
}

fn find(text: &str, limit: Option<usize>) -> CalendarFound {
    search(&all(), "none", "r".into(), text.into(), limit)
}

#[test]
fn every_term_in_any_field_any_case() {
    assert_eq!(ids(&find("anna", None)), ["b", "c"]);
    assert_eq!(ids(&find("ANNA lunch", None)), ["c"]);
    assert_eq!(ids(&find("anna prückel", None)), ["c"]);
    assert_eq!(ids(&find("card", None)), ["a"]);
    assert_eq!(ids(&find("praterstraße", None)), ["a"]);
    assert!(ids(&find("anna dentist", None)).is_empty());
    let f = find("  lunch  ", None);
    assert_eq!((f.req.as_str(), f.text.as_str()), ("r", "  lunch  "));
    assert!(!f.hidden && !f.more);
}

#[test]
fn sorted_by_start() {
    assert_eq!(ids(&find("a", None)), ["a", "b", "c"]);
}

#[test]
fn empty_text_finds_nothing() {
    assert!(find("", None).events.is_empty());
    assert!(find(" \t ", None).events.is_empty());
}

#[test]
fn limit_cuts_and_says_more() {
    let f = find("a", Some(2));
    assert_eq!(ids(&f), ["a", "b"]);
    assert!(f.more);
    assert!(!find("a", Some(3)).more);
    // 0 counts as 1; past the maximum is the maximum.
    assert_eq!(find("a", Some(0)).events.len(), 1);
    let many = CalendarEvents {
        events: (0..600)
            .map(|i| ev(&format!("{i:03}"), i, "x", "", ""))
            .collect(),
        hidden: false,
    };
    let f = search(&many, "none", "r".into(), "x".into(), Some(10_000));
    assert_eq!((f.events.len(), f.more), (MAX_LIMIT, true));
    let f = search(&many, "none", "r".into(), "x".into(), None);
    assert_eq!((f.events.len(), f.more), (DEFAULT_LIMIT, true));
}

#[test]
fn nothing_while_sharing() {
    for p in ["busy", "hidden"] {
        let f = search(&all(), p, "r".into(), "anna".into(), None);
        assert!(f.hidden, "{p}");
        assert!(f.events.is_empty(), "{p}");
    }
    let hidden = CalendarEvents {
        events: all().events,
        hidden: true,
    };
    let f = search(&hidden, "none", "r".into(), "anna".into(), None);
    assert!(f.hidden && f.events.is_empty());
}

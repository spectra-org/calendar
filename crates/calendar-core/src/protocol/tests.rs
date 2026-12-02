//! The service's lines.

use super::*;
use crate::model::{CalendarFound, CalendarInfo, CalendarParsed, CalendarWriteResult};

#[test]
fn service_lines() {
    assert_eq!(
        line(&ClientMsg::Host { sharing: true }),
        "{\"type\":\"host\",\"sharing\":true}\n"
    );
    assert_eq!(
        serde_json::from_str::<ClientMsg>(r#"{"type":"quit"}"#).unwrap(),
        ClientMsg::Quit
    );
    assert_eq!(
        serde_json::from_str::<ClientMsg>(r#"{"type":"hello"}"#).unwrap(),
        ClientMsg::Hello {
            client: String::new()
        }
    );
    let s = line(&ServerMsg::State {
        calendar: Box::new(CalendarInfo::default()),
    });
    assert!(
        s.starts_with("{\"type\":\"state\",\"calendar\":{\"enable\":false"),
        "{s}"
    );
    assert_eq!(line(&ServerMsg::Bye), "{\"type\":\"bye\"}\n");
    assert_eq!(
        line(&ServerMsg::Error {
            message: "calendar: x".into()
        }),
        "{\"type\":\"error\",\"message\":\"calendar: x\"}\n"
    );
    let h: ServerMsg = serde_json::from_str(r#"{"type":"hello","version":1,"pid":7}"#).unwrap();
    assert!(matches!(
        h,
        ServerMsg::Hello {
            version: 1,
            pid: 7,
            ..
        }
    ));
    assert!(serde_json::from_str::<ClientMsg>(r#"{"type":"dance"}"#).is_err());
}

#[test]
fn client_msg_calendar() {
    let m: ClientMsg =
        serde_json::from_str(r#"{"type":"calendar","from":"2026-11-01","to":"2026-12-07"}"#)
            .unwrap();
    assert_eq!(
        m,
        ClientMsg::Calendar {
            from: "2026-11-01".into(),
            to: "2026-12-07".into()
        }
    );
    let m: ClientMsg = serde_json::from_str(r#"{"type":"calendar_sync"}"#).unwrap();
    assert_eq!(m, ClientMsg::CalendarSync);
    let m: ClientMsg =
        serde_json::from_str(r#"{"type":"calendar_show","calendar":"work","shown":false}"#)
            .unwrap();
    assert_eq!(
        m,
        ClientMsg::CalendarShow {
            account: None,
            calendar: "work".into(),
            shown: false
        }
    );
    let m: ClientMsg = serde_json::from_str(
        r#"{"type":"calendar_show","account":"cloud","calendar":"work","shown":true}"#,
    )
    .unwrap();
    assert!(
        matches!(m, ClientMsg::CalendarShow { account: Some(a), shown: true, .. } if a == "cloud")
    );
}

#[test]
fn calendar_reply_shape() {
    use crate::model::{CalendarEvent, CalendarRange};
    let s = serde_json::to_string(&ServerMsg::Calendar(CalendarRange {
        from: "2026-11-01".into(),
        to: "2026-11-02".into(),
        hidden: false,
        events: vec![CalendarEvent {
            id: "a".into(),
            account: "cloud".into(),
            calendar: "personal".into(),
            start: "2026-11-01T14:00:00+01:00".into(),
            end: "2026-11-01T15:00:00+01:00".into(),
            all_day: false,
            title: "Fake".into(),
            location: String::new(),
            notes: String::new(),
            recurring: true,
            color: "blue".into(),
            start_ts: 1,
            end_ts: 2,
            ..Default::default()
        }],
    }))
    .unwrap();
    assert_eq!(
        s,
        r#"{"type":"calendar","from":"2026-11-01","to":"2026-11-02","hidden":false,"events":[{"id":"a","account":"cloud","calendar":"personal","start":"2026-11-01T14:00:00+01:00","end":"2026-11-01T15:00:00+01:00","all_day":false,"title":"Fake","location":"","notes":"","recurring":true,"color":"blue","editable":false}]}"#
    );
}

#[test]
fn client_msg_calendar_writes() {
    let m: ClientMsg = serde_json::from_str(
        r#"{"type":"calendar_create","req":"r1","account":"cloud","calendar":"personal","event":{"title":"T","start":"2026-11-21T13:00:00+01:00","end":"2026-11-21T14:00:00+01:00","all_day":false,"location":"","notes":"","repeat":"weekly"}}"#,
    )
    .unwrap();
    let ClientMsg::CalendarCreate {
        req,
        account,
        calendar,
        event,
    } = m
    else {
        panic!("create")
    };
    assert_eq!((req.as_str(), account.as_str()), ("r1", "cloud"));
    assert_eq!(calendar, "personal");
    assert_eq!(event.repeat.as_deref(), Some("weekly"));
    assert_eq!(event.account, None);
    // Optional fields may be left out.
    let m: ClientMsg = serde_json::from_str(
        r#"{"type":"calendar_update","req":"r2","id":"x","event":{"title":"T","start":"2026-11-21","end":"2026-11-22","all_day":true,"calendar":"work"}}"#,
    )
    .unwrap();
    let ClientMsg::CalendarUpdate {
        id, event, force, ..
    } = m
    else {
        panic!("update")
    };
    assert_eq!(id, "x");
    assert!(!force && event.all_day && event.location.is_empty());
    assert_eq!(event.calendar.as_deref(), Some("work"));
    let m: ClientMsg =
        serde_json::from_str(r#"{"type":"calendar_delete","req":"r3","id":"x"}"#).unwrap();
    assert_eq!(
        m,
        ClientMsg::CalendarDelete {
            req: "r3".into(),
            id: "x".into(),
            series: false
        }
    );
    let m: ClientMsg =
        serde_json::from_str(r#"{"type":"calendar_delete","req":"r3","id":"x","series":true}"#)
            .unwrap();
    assert!(matches!(m, ClientMsg::CalendarDelete { series: true, .. }));
    let m: ClientMsg = serde_json::from_str(r#"{"type":"calendar_undo","req":"r3"}"#).unwrap();
    assert_eq!(m, ClientMsg::CalendarUndo { req: "r3".into() });
    let m: ClientMsg =
        serde_json::from_str(r#"{"type":"calendar_parse","req":"r4","text":"Lunch"}"#).unwrap();
    assert_eq!(
        m,
        ClientMsg::CalendarParse {
            req: "r4".into(),
            text: "Lunch".into()
        }
    );
    assert!(serde_json::from_str::<ClientMsg>(r#"{"type":"calendar_undo"}"#).is_err());
}

#[test]
fn calendar_write_replies() {
    let s = serde_json::to_string(&ServerMsg::CalendarWrite(CalendarWriteResult {
        req: "r1".into(),
        ok: true,
        error: None,
        id: Some("abc".into()),
        undo_until: None,
    }))
    .unwrap();
    assert_eq!(
        s,
        r#"{"type":"calendar_write","req":"r1","ok":true,"error":null,"id":"abc","undo_until":null}"#
    );
    let s = serde_json::to_string(&ServerMsg::CalendarParsed(CalendarParsed {
        req: "r4".into(),
        title: "Lunch with Anna".into(),
        start: "2026-11-21T13:00:00+01:00".into(),
        end: "2026-11-21T14:00:00+01:00".into(),
        all_day: false,
        location: "Café Central".into(),
        account: Some("cloud".into()),
        calendar: None,
    }))
    .unwrap();
    assert_eq!(
        s,
        r#"{"type":"calendar_parsed","req":"r4","title":"Lunch with Anna","start":"2026-11-21T13:00:00+01:00","end":"2026-11-21T14:00:00+01:00","all_day":false,"location":"Café Central","account":"cloud","calendar":null}"#
    );
}

#[test]
fn calendar_info_edit_fields() {
    let v = serde_json::to_value(crate::model::CalendarInfo {
        default: Some(crate::model::CalendarRef {
            account: "cloud".into(),
            calendar: "personal".into(),
        }),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(v["edit"], true);
    assert_eq!(v["undo_sec"], 6);
    assert_eq!(v["default"]["account"], "cloud");
    assert_eq!(v["default"]["calendar"], "personal");
    assert_eq!(v["widget"]["toggles"], "sheet");
}

#[test]
fn calendar_shared_fields() {
    use crate::model::{CalendarCalInfo, CalendarShared};
    let v = serde_json::to_value(crate::model::CalendarInfo::default()).unwrap();
    assert_eq!(v["widget"]["shared_mark"], "end");
    let c = CalendarCalInfo {
        id: "family".into(),
        name: "Family".into(),
        color: "blue".into(),
        enable: true,
        shown: true,
        writable: true,
        shared: Some(CalendarShared {
            by: "other".into(),
            owner: Some("Anna".into()),
            with: None,
        }),
    };
    let s = serde_json::to_string(&c).unwrap();
    assert!(
        s.ends_with(r#""shared":{"by":"other","owner":"Anna","with":null}}"#),
        "{s}"
    );
    // Older senders: no `shared`, no `shared_mark`.
    let old: CalendarCalInfo = serde_json::from_str(
        r#"{"id":"a","name":"A","color":"blue","enable":true,"shown":true,"writable":true}"#,
    )
    .unwrap();
    assert_eq!(old.shared, None);
    let mut w = serde_json::to_value(crate::model::CalendarWidgetInfo::default()).unwrap();
    w.as_object_mut().unwrap().remove("shared_mark");
    let w: crate::model::CalendarWidgetInfo = serde_json::from_value(w).unwrap();
    assert_eq!(w.shared_mark, "end");
}

/// Text search over the events, to the asker only.
#[test]
fn calendar_search_lines() {
    let m: ClientMsg =
        serde_json::from_str(r#"{"type":"calendar_search","req":"s1","text":"lunch anna"}"#)
            .unwrap();
    assert_eq!(
        m,
        ClientMsg::CalendarSearch {
            req: "s1".into(),
            text: "lunch anna".into(),
            limit: None
        }
    );
    let m: ClientMsg =
        serde_json::from_str(r#"{"type":"calendar_search","req":"s2","text":"x","limit":20}"#)
            .unwrap();
    assert!(matches!(
        m,
        ClientMsg::CalendarSearch {
            limit: Some(20),
            ..
        }
    ));
    let s = line(&ServerMsg::CalendarFound(CalendarFound {
        req: "s1".into(),
        text: "lunch".into(),
        hidden: false,
        more: true,
        events: vec![],
    }));
    assert_eq!(
        s,
        "{\"type\":\"calendar_found\",\"req\":\"s1\",\"text\":\"lunch\",\"hidden\":false,\"more\":true,\"events\":[]}\n"
    );
    let back: ServerMsg = serde_json::from_str(&s).unwrap();
    assert!(matches!(back, ServerMsg::CalendarFound(f) if f.more && f.req == "s1"));
}

#[test]
fn account_lines() {
    let m: ClientMsg = serde_json::from_str(
        r#"{"type":"account_add","req":"r1","form":{"kind":"nextcloud","name":"cloud","url":"https://c.example"}}"#,
    )
    .unwrap();
    let ClientMsg::AccountAdd { req, form } = m else {
        panic!("{m:?}")
    };
    assert_eq!((req.as_str(), form.kind.as_str()), ("r1", "nextcloud"));
    assert_eq!(
        serde_json::from_str::<ClientMsg>(r#"{"type":"account_test","account":"cloud"}"#).unwrap(),
        ClientMsg::AccountTest {
            req: String::new(),
            account: Some("cloud".into()),
            form: None
        }
    );
    assert!(serde_json::from_str::<ClientMsg>(r#"{"type":"account_cancel"}"#).is_ok());
    assert_eq!(
        line(&ServerMsg::CalendarDone {
            req: "r1".into(),
            ok: false,
            error: Some("taken".into())
        }),
        "{\"type\":\"calendar_done\",\"req\":\"r1\",\"ok\":false,\"error\":\"taken\"}\n"
    );
}

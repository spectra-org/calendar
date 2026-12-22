use super::fake::*;
use super::*;
use spectra_dav::last_segment;

fn dav(s: &std::sync::Arc<Server>) -> Dav {
    Dav::new(
        s.transport(),
        Some(Auth {
            user: "me".into(),
            password: "fake-pw".into(),
        }),
    )
}

#[test]
fn urls() {
    assert_eq!(origin("https://a.b:8443/x/y"), Some("https://a.b:8443"));
    assert_eq!(origin("http://127.0.0.1"), Some("http://127.0.0.1"));
    assert_eq!(
        resolve("https://a.b/dav/x/", "/dav/y/").as_deref(),
        Some("https://a.b/dav/y/")
    );
    assert_eq!(
        resolve("https://a.b/dav/x/", "y.ics").as_deref(),
        Some("https://a.b/dav/x/y.ics")
    );
    assert_eq!(
        resolve("https://a.b", "y/").as_deref(),
        Some("https://a.b/y/")
    );
    assert_eq!(resolve("https://a.b/dav/", "https://evil.example/x"), None);
    assert_eq!(resolve("https://a.b/dav/", "http://a.b/x"), None);
    assert_eq!(normalize_color("#0082C9FF").as_deref(), Some("#0082c9"));
    assert_eq!(normalize_color("#abc"), None);
    assert_eq!(last_segment("https://a.b/c/personal/"), "personal");
}

#[spectra_rt::test]
async fn discovers_from_the_server_root_via_well_known() {
    let s = nextcloud();
    let home = dav(&s).discover(BASE).await.unwrap();
    assert_eq!(home.home, format!("{BASE}/remote.php/dav/calendars/me/"));
    assert_eq!(
        home.principal,
        format!("{BASE}/remote.php/dav/principals/users/me/")
    );
    let paths: Vec<String> = s.requests().into_iter().map(|(_, u)| u).collect();
    assert_eq!(
        paths,
        vec![
            BASE.to_string(),
            format!("{BASE}/.well-known/caldav"),
            format!("{BASE}/remote.php/dav/"),
            format!("{BASE}/remote.php/dav/principals/users/me/"),
        ]
    );
}

#[spectra_rt::test]
async fn discovers_from_the_dav_url_directly() {
    let s = nextcloud();
    let home = dav(&s)
        .discover(&format!("{BASE}/remote.php/dav/"))
        .await
        .unwrap();
    assert!(home.home.ends_with("/calendars/me/"));
    assert_eq!(s.requests().len(), 2);
}

#[spectra_rt::test]
async fn lists_event_calendars_only() {
    let s = nextcloud();
    let cals = dav(&s)
        .calendars(&format!("{BASE}/remote.php/dav/calendars/me/"))
        .await
        .unwrap();
    assert_eq!(cals.len(), 1);
    assert_eq!(cals[0].id, "personal");
    assert_eq!(cals[0].name.as_deref(), Some("Personal"));
    assert_eq!(cals[0].color.as_deref(), Some("#0082c9"));
    assert_eq!(cals[0].ctag.as_deref(), Some("c1"));
    assert_eq!(
        cals[0].url,
        format!("{BASE}/remote.php/dav/calendars/me/personal/")
    );
}

#[spectra_rt::test]
async fn report_returns_items_with_etags() {
    let s = nextcloud();
    let ics = event("u1", "20261120T130000Z", "20261120T140000Z", "Fake & co");
    s.route(
        "REPORT",
        "/remote.php/dav/calendars/me/personal/",
        207,
        &report(&[(
            "/remote.php/dav/calendars/me/personal/u1.ics",
            "\"e1\"",
            &ics,
        )]),
    );
    let items = dav(&s)
        .events(
            &format!("{BASE}/remote.php/dav/calendars/me/personal/"),
            "20260901T000000Z",
            "20271201T000000Z",
        )
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].etag.as_deref(), Some("\"e1\""));
    assert_eq!(items[0].ics, ics);
    let log = s.log.lock().unwrap();
    let body = log.last().unwrap().body.clone().unwrap();
    assert!(body.contains(r#"start="20260901T000000Z""#));
    assert_eq!(log.last().unwrap().depth, Some("1"));
}

#[spectra_rt::test]
async fn errors_by_kind() {
    let s = nextcloud();
    let wrong = Dav::new(
        s.transport(),
        Some(Auth {
            user: "me".into(),
            password: "wrong".into(),
        }),
    );
    assert_eq!(wrong.discover(BASE).await.unwrap_err(), DavError::Auth);
    *s.offline.lock().unwrap() = true;
    let e = dav(&s).discover(BASE).await.unwrap_err();
    assert!(e.offline());
    assert_eq!(e.kind(), "network");
    *s.offline.lock().unwrap() = false;
    s.route("PROPFIND", "/remote.php/dav/calendars/me/", 207, "<not xml");
    assert_eq!(
        dav(&s)
            .calendars(&format!("{BASE}/remote.php/dav/calendars/me/"))
            .await
            .unwrap_err(),
        DavError::BadReply
    );
    let empty = std::sync::Arc::new(Server::default());
    assert_eq!(
        dav(&empty).discover(BASE).await.unwrap_err(),
        DavError::NoHome(spectra_dav::Service::CalDav)
    );
}

#[spectra_rt::test]
async fn privileges_decide_writable() {
    let s = std::sync::Arc::new(Server::default());
    s.route(
        "PROPFIND",
        "/h/",
        207,
        &calendars_privs(
            "/h/",
            &[
                ("/h/a/", "A", "#000000", "1", "VEVENT", "read,write"),
                ("/h/b/", "B", "#000000", "1", "VEVENT", "read"),
                ("/h/c/", "C", "#000000", "1", "VEVENT", ""),
                ("/h/d/", "D", "#000000", "1", "VEVENT", "read,write-content"),
                ("/h/e/", "E", "#000000", "1", "VEVENT", "all"),
                (
                    "/h/f/",
                    "F",
                    "#000000",
                    "1",
                    "VEVENT",
                    "read,write-properties",
                ),
            ],
        ),
    );
    let cals = dav(&s).calendars(&format!("{BASE}/h/")).await.unwrap();
    let w: Vec<(&str, bool)> = cals.iter().map(|c| (c.id.as_str(), c.writable)).collect();
    assert_eq!(
        w,
        vec![
            ("a", true),
            ("b", false),
            ("c", true),
            ("d", true),
            ("e", true),
            ("f", false)
        ]
    );
    let body = s.log.lock().unwrap()[0].body.clone().unwrap();
    assert!(body.contains("<d:current-user-privilege-set/>"));
}

#[spectra_rt::test]
async fn put_and_delete_with_preconditions() {
    let s = std::sync::Arc::new(Server::default());
    let url = format!("{BASE}/c/u.ics");
    let d = dav(&s);
    let e1 = d.put(&url, "ONE", Put::Create).await.unwrap().unwrap();
    assert_eq!(s.object("/c/u.ics").unwrap().1, "ONE");
    {
        let log = s.log.lock().unwrap();
        let r = log.last().unwrap();
        assert!(r.if_none_match && r.if_match.is_none());
        assert_eq!(r.content_type, Some("text/calendar; charset=utf-8"));
    }
    // Create over an existing one: conflict.
    assert_eq!(
        d.put(&url, "TWO", Put::Create).await.unwrap_err(),
        DavError::Conflict
    );
    let e2 = d
        .put(&url, "TWO", Put::Over(e1.clone()))
        .await
        .unwrap()
        .unwrap();
    assert_ne!(e1, e2);
    // The old version is gone: 412.
    assert_eq!(
        d.put(&url, "THREE", Put::Over(e1.clone()))
            .await
            .unwrap_err(),
        DavError::Conflict
    );
    assert_eq!(DavError::Conflict.kind(), "conflict");
    // Force writes regardless.
    let e3 = d.put(&url, "FOUR", Put::Force).await.unwrap().unwrap();
    assert_eq!(s.object("/c/u.ics").unwrap().1, "FOUR");
    assert_eq!(
        d.delete(&url, Some(&e2)).await.unwrap_err(),
        DavError::Conflict
    );
    d.delete(&url, Some(&e3)).await.unwrap();
    assert!(s.object("/c/u.ics").is_none());
    assert_eq!(s.log.lock().unwrap().last().unwrap().if_match, Some(e3));
    // Gone already: fine.
    d.delete(&url, None).await.unwrap();
    s.read_only.lock().unwrap().push("/ro/".into());
    assert_eq!(
        d.put(&format!("{BASE}/ro/x.ics"), "X", Put::Create)
            .await
            .unwrap_err(),
        DavError::Forbidden
    );
}

#[test]
fn principals_compare_by_path() {
    let me = "https://a.b/remote.php/dav/principals/users/me/";
    assert!(same_principal(me, "principals/users/me"));
    assert!(same_principal(me, "/remote.php/dav/principals/users/me"));
    assert!(same_principal(me, "principal:principals/users/me/"));
    assert!(same_principal("principals/users/me", me));
    assert!(!same_principal(me, "principals/users/anna"));
    // Not on a segment boundary.
    assert!(!same_principal(me, "users/xme"));
    assert!(!same_principal(me, "s/me"));
    assert!(!same_principal(me, ""));
    assert_eq!(
        principal_url(me, "principals/users/anna").as_deref(),
        Some("https://a.b/remote.php/dav/principals/users/anna/")
    );
    assert_eq!(
        principal_url(me, "/remote.php/dav/principals/users/anna/").as_deref(),
        Some("https://a.b/remote.php/dav/principals/users/anna/")
    );
    assert_eq!(principal_url(me, "https://evil.example/p/"), None);
    assert_eq!(
        principal_url("https://a.b/dav/me/", "anna/").as_deref(),
        Some("https://a.b/anna/")
    );
}

type ShareRow<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Option<u32>, bool);

#[spectra_rt::test]
async fn lists_sharing_properties() {
    let s = nextcloud_shared();
    let cals = dav(&s)
        .calendars(&format!("{BASE}/remote.php/dav/calendars/me/"))
        .await
        .unwrap();
    let got: Vec<ShareRow> = cals
        .iter()
        .map(|c| {
            (
                c.id.as_str(),
                c.owner.as_deref(),
                c.owner_name.as_deref(),
                c.invites,
                c.published,
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "personal",
                Some("principals/users/me"),
                None,
                Some(0),
                false
            ),
            (
                "family_shared_by_anna",
                Some("principals/users/anna"),
                None,
                Some(1),
                false
            ),
            ("team", Some("principals/users/me"), None, Some(2), false),
            ("public", Some("principals/users/me"), None, Some(0), true),
            (
                "club_shared_by_dan",
                Some("principals/users/dan"),
                Some("Dan D."),
                None,
                false
            ),
        ]
    );
    let body = s.log.lock().unwrap()[0].body.clone().unwrap();
    for p in [
        "<oc:owner-principal/>",
        "<d:owner/>",
        "<oc:invite/>",
        "<cs:publish-url/>",
        "<nc:owner-displayname/>",
    ] {
        assert!(body.contains(p), "{p}");
    }
    // A plain server: none of it.
    let plain = nextcloud();
    let c = &dav(&plain)
        .calendars(&format!("{BASE}/remote.php/dav/calendars/me/"))
        .await
        .unwrap()[0];
    assert_eq!((&c.owner, c.invites, c.published), (&None, None, false));
}

#[spectra_rt::test]
async fn reads_a_principals_display_name() {
    let s = nextcloud_shared();
    let d = dav(&s);
    assert_eq!(
        d.display_name(&format!("{BASE}/remote.php/dav/principals/users/anna/"))
            .await
            .unwrap()
            .as_deref(),
        Some("Anna")
    );
    assert_eq!(
        d.display_name(&format!("{BASE}/remote.php/dav/principals/users/x/"))
            .await
            .unwrap_err(),
        DavError::NotFound
    );
}

#[spectra_rt::test]
async fn cross_origin_redirect_is_refused() {
    let s = std::sync::Arc::new(Server::default());
    s.redirect("PROPFIND", "", "https://evil.example/dav/");
    assert_eq!(
        dav(&s).discover(BASE).await.unwrap_err(),
        DavError::Redirect
    );
    assert!(s.requests().iter().all(|(_, u)| u.starts_with(BASE)));
}

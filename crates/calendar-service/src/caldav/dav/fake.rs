//! The kit's fake DAV server with Nextcloud-shaped calendar homes for the
//! calendar's tests.

use std::sync::Arc;

use spectra_dav::Service;
pub use spectra_dav::fake::{BASE, PASSWORD, Server, principal};

pub fn home(href: &str, home: &str) -> String {
    spectra_dav::fake::home_set(Service::CalDav, href, home)
}

/// `(href, name, color, ctag, comps)`
pub fn calendars(home: &str, cals: &[(&str, &str, &str, &str, &str)]) -> String {
    let with: Vec<_> = cals
        .iter()
        .map(|(a, b, c, d, e)| (*a, *b, *c, *d, *e, ""))
        .collect();
    calendars_privs(home, &with)
}

/// As `calendars`, plus the privileges (comma-separated DAV names; empty:
/// no `current-user-privilege-set`).
pub fn calendars_privs(home: &str, cals: &[(&str, &str, &str, &str, &str, &str)]) -> String {
    let mut s = format!(
        r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:a="http://apple.com/ns/ical/"><d:response><d:href>{home}</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#
    );
    for (href, name, color, ctag, comps, privs) in cals {
        let privs = if privs.is_empty() {
            String::new()
        } else {
            let p: String = privs
                .split(',')
                .map(|p| format!("<d:privilege><d:{p}/></d:privilege>"))
                .collect();
            format!("<d:current-user-privilege-set>{p}</d:current-user-privilege-set>")
        };
        let comps: String = comps
            .split(',')
            .map(|c| format!(r#"<c:comp name="{c}"/>"#))
            .collect();
        s.push_str(&format!(
            r#"<d:response><d:href>{href}</d:href><d:propstat><d:prop><d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>{name}</d:displayname><a:calendar-color>{color}</a:calendar-color><cs:getctag>{ctag}</cs:getctag><c:supported-calendar-component-set>{comps}</c:supported-calendar-component-set>{privs}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#
        ));
    }
    s.push_str("</d:multistatus>");
    s
}

/// `(href, etag, ics)`
pub fn report(items: &[(&str, &str, &str)]) -> String {
    spectra_dav::fake::report(Service::CalDav, items)
}
pub fn event(uid: &str, start: &str, end: &str, title: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:{start}\r\nDTEND:{end}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

/// A Nextcloud calendar listing with sharing properties:
/// `(href, name, extra props in the oc/nc/cs namespaces)`.
pub fn calendars_shared(home: &str, cals: &[(&str, &str, &str)]) -> String {
    let mut s = format!(
        r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.com/ns"><d:response><d:href>{home}</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#
    );
    for (href, name, extra) in cals {
        s.push_str(&format!(
            r#"<d:response><d:href>{href}</d:href><d:propstat><d:prop><d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>{name}</d:displayname><cs:getctag>{name}-1</cs:getctag>{extra}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop><cs:publish-url/><nc:owner-displayname/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response>"#
        ));
    }
    s.push_str("</d:multistatus>");
    s
}

/// An `oc:invite` with these `(principal, common name)` sharees.
pub fn invite(users: &[(&str, &str)]) -> String {
    let u: String = users
        .iter()
        .map(|(p, n)| format!("<oc:user><d:href>principal:{p}</d:href><oc:common-name>{n}</oc:common-name><oc:invite-accepted/><oc:access><oc:read-write/></oc:access></oc:user>"))
        .collect();
    format!("<oc:invite>{u}</oc:invite>")
}

/// `nextcloud()` whose home holds, as Nextcloud sends them:
/// `personal` (mine, not shared), `family` (Anna's, shared with me),
/// `team` (mine, shared with Bob and Carol), `public` (mine, a public
/// link), `club` (Dan's, his name given as `nc:owner-displayname`).
/// Anna's principal answers `displayname` "Anna".
pub fn nextcloud_shared() -> Arc<Server> {
    let s = nextcloud();
    let h = "/remote.php/dav/calendars/me/";
    let mine = "<oc:owner-principal>principals/users/me</oc:owner-principal>";
    s.route(
        "PROPFIND",
        h,
        207,
        &calendars_shared(
            h,
            &[
                (
                    "/remote.php/dav/calendars/me/personal/",
                    "Personal",
                    &format!("{mine}<oc:invite/>"),
                ),
                (
                    "/remote.php/dav/calendars/me/family_shared_by_anna/",
                    "Family",
                    &format!(
                        "<oc:owner-principal>principals/users/anna</oc:owner-principal><d:owner><d:href>/remote.php/dav/principals/users/anna/</d:href></d:owner>{}",
                        invite(&[("principals/users/me", "Me")])
                    ),
                ),
                (
                    "/remote.php/dav/calendars/me/team/",
                    "Team",
                    &format!(
                        "{mine}{}",
                        invite(&[
                            ("principals/users/bob", "Bob"),
                            ("principals/users/carol", "Carol")
                        ])
                    ),
                ),
                (
                    "/remote.php/dav/calendars/me/public/",
                    "Public",
                    &format!(
                        "{mine}<oc:invite/><cs:publish-url><d:href>https://cal.example.invalid/remote.php/dav/public-calendars/x1</d:href></cs:publish-url>"
                    ),
                ),
                (
                    "/remote.php/dav/calendars/me/club_shared_by_dan/",
                    "Club",
                    "<oc:owner-principal>principals/users/dan</oc:owner-principal><nc:owner-displayname>Dan D.</nc:owner-displayname>",
                ),
            ],
        ),
    );
    s.route(
        "PROPFIND",
        "/remote.php/dav/principals/users/anna/",
        207,
        r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/remote.php/dav/principals/users/anna/</d:href><d:propstat><d:prop><d:displayname>Anna</d:displayname></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#,
    );
    s
}

/// A Nextcloud-shaped server: principal at /remote.php/dav/, home with
/// `personal` (events) and `tasks` (VTODO only).
pub fn nextcloud() -> Arc<Server> {
    let s = Arc::new(Server::default());
    s.redirect("PROPFIND", "/.well-known/caldav", "/remote.php/dav/");
    s.route(
        "PROPFIND",
        "/remote.php/dav/",
        207,
        &principal("/remote.php/dav/", "/remote.php/dav/principals/users/me/"),
    );
    s.route(
        "PROPFIND",
        "/remote.php/dav/principals/users/me/",
        207,
        &home(
            "/remote.php/dav/principals/users/me/",
            "/remote.php/dav/calendars/me/",
        ),
    );
    s.route(
        "PROPFIND",
        "/remote.php/dav/calendars/me/",
        207,
        &calendars(
            "/remote.php/dav/calendars/me/",
            &[
                (
                    "/remote.php/dav/calendars/me/personal/",
                    "Personal",
                    "#0082C9FF",
                    "c1",
                    "VEVENT",
                ),
                (
                    "/remote.php/dav/calendars/me/tasks/",
                    "Tasks",
                    "#FF0000",
                    "t1",
                    "VTODO",
                ),
            ],
        ),
    );
    s
}

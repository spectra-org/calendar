//! The kit's multistatus reader and namespaces, plus the calendar's
//! request bodies.

pub use spectra_dav::xml::*;

pub const PROPFIND_CALENDARS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:a="http://apple.com/ns/ical/" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.com/ns"><d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><cs:getctag/><d:sync-token/><c:supported-calendar-component-set/><d:current-user-privilege-set/><d:owner/><oc:owner-principal/><nc:owner-displayname/><oc:invite/><cs:publish-url/></d:prop></d:propfind>"#;

/// Events overlapping `start`..`end` (UTC, `YYYYMMDDTHHMMSSZ`), with their
/// ETags and data.
pub fn calendar_query(start: &str, end: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{}" end="{}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#,
        escape(start),
        escape(end)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_escapes() {
        let q = calendar_query("20260901T000000Z", "20271201T000000Z");
        assert!(q.contains(r#"<c:time-range start="20260901T000000Z" end="20271201T000000Z"/>"#));
    }
}

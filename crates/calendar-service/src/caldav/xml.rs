//! WebDAV request bodies and the `multistatus` reply, namespace-aware.

use std::collections::BTreeMap;

use quick_xml::NsReader;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;

pub const DAV: &str = "DAV:";
pub const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
pub const CS: &str = "http://calendarserver.org/ns/";
pub const APPLE: &str = "http://apple.com/ns/ical/";
pub const OC: &str = "http://owncloud.org/ns";
pub const NC: &str = "http://nextcloud.com/ns";

/// One property of a response, as far as CalDAV needs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prop {
    /// Text directly inside, unescaped (whitespace kept; callers trim).
    pub text: String,
    /// `DAV:href` texts anywhere inside.
    pub hrefs: Vec<String>,
    /// Child elements as `{ns}local`.
    pub children: Vec<String>,
    /// `name` attributes of `comp` children (supported-calendar-component-set).
    pub comps: Vec<String>,
}

/// A `response`: its `href` and the properties found (status 200 only).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DavResponse {
    pub href: String,
    /// The response-level status, when the server gave one (deleted items).
    pub status: Option<u16>,
    pub props: BTreeMap<String, Prop>,
}

impl DavResponse {
    pub fn prop(&self, ns: &str, local: &str) -> Option<&Prop> {
        self.props.get(&key(ns, local))
    }

    pub fn text(&self, ns: &str, local: &str) -> Option<String> {
        self.prop(ns, local)
            .map(|p| p.text.trim().to_string())
            .filter(|t| !t.is_empty())
    }

    pub fn href_in(&self, ns: &str, local: &str) -> Option<String> {
        self.prop(ns, local)
            .and_then(|p| p.hrefs.first())
            .map(|h| h.trim().to_string())
    }
}

pub fn key(ns: &str, local: &str) -> String {
    format!("{{{ns}}}{local}")
}

/// The multistatus could not be read. Never carries the body's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlError;

fn name_of(ns: &ResolveResult, e: &BytesStart) -> String {
    let local = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
    match ns {
        ResolveResult::Bound(n) => key(&String::from_utf8_lossy(n.as_ref()), &local),
        _ => key("", &local),
    }
}

fn status_code(line: &str) -> Option<u16> {
    // "HTTP/1.1 200 OK"
    line.split_whitespace().nth(1)?.parse().ok()
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        _ => return None,
    })
}

/// Reads a `multistatus` body.
pub fn multistatus(body: &str) -> Result<Vec<DavResponse>, XmlError> {
    let mut r = NsReader::from_str(body);
    let mut out = Vec::new();
    // The element names from the root down.
    let mut path: Vec<String> = Vec::new();
    let mut cur: Option<DavResponse> = None;
    let mut stat_props: BTreeMap<String, Prop> = BTreeMap::new();
    let mut stat_code: Option<u16> = None;
    let mut prop: Option<(String, Prop)> = None;
    let mut text = String::new();
    let href = key(DAV, "href");
    loop {
        let (ns, ev) = r.read_resolved_event().map_err(|_| XmlError)?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                let name = name_of(&ns, e);
                let parent = path.last().cloned().unwrap_or_default();
                text.clear();
                if name == key(DAV, "response") {
                    cur = Some(DavResponse::default());
                } else if name == key(DAV, "propstat") {
                    stat_props.clear();
                    stat_code = None;
                } else if parent == key(DAV, "prop") && cur.is_some() {
                    prop = Some((name.clone(), Prop::default()));
                } else if let Some((_, p)) = &mut prop {
                    p.children.push(name.clone());
                    if name == key(CALDAV, "comp")
                        && let Ok(Some(a)) = e.try_get_attribute("name")
                    {
                        p.comps
                            .push(String::from_utf8_lossy(&a.value).to_ascii_uppercase());
                    }
                }
                if empty {
                    // Closes at once: run the end logic.
                    end(
                        &name,
                        &path,
                        &mut cur,
                        &mut prop,
                        &mut stat_props,
                        &mut stat_code,
                        &mut out,
                        &text,
                    );
                } else {
                    path.push(name);
                }
            }
            Event::Text(t) => {
                text.push_str(&t.decode().map_err(|_| XmlError)?);
            }
            Event::CData(t) => {
                text.push_str(&t.decode().map_err(|_| XmlError)?);
            }
            Event::GeneralRef(g) => {
                let c = match g.resolve_char_ref().map_err(|_| XmlError)? {
                    Some(c) => c,
                    None => entity(&g.decode().map_err(|_| XmlError)?).ok_or(XmlError)?,
                };
                text.push(c);
            }
            Event::End(_) => {
                let name = path.pop().ok_or(XmlError)?;
                if name == href
                    && let Some((_, p)) = &mut prop
                {
                    p.hrefs.push(text.trim().to_string());
                }
                end(
                    &name,
                    &path,
                    &mut cur,
                    &mut prop,
                    &mut stat_props,
                    &mut stat_code,
                    &mut out,
                    &text,
                );
                if prop.is_none() {
                    text.clear();
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !path.is_empty() {
        return Err(XmlError);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn end(
    name: &str,
    path: &[String],
    cur: &mut Option<DavResponse>,
    prop: &mut Option<(String, Prop)>,
    stat_props: &mut BTreeMap<String, Prop>,
    stat_code: &mut Option<u16>,
    out: &mut Vec<DavResponse>,
    text: &str,
) {
    let parent = path.last().map(String::as_str).unwrap_or("");
    let in_prop = parent == key(DAV, "prop");
    if in_prop && prop.as_ref().is_some_and(|(n, _)| n == name) {
        let (n, mut p) = prop.take().expect("checked");
        if p.children.is_empty() || !text.trim().is_empty() {
            p.text = text.to_string();
        }
        stat_props.insert(n, p);
    } else if prop.is_some() {
        // Inside a property: keep its text going.
    } else if name == key(DAV, "href") && parent == key(DAV, "response") {
        if let Some(c) = cur {
            c.href = text.trim().to_string();
        }
    } else if name == key(DAV, "status") {
        if parent == key(DAV, "propstat") {
            *stat_code = status_code(text);
        } else if parent == key(DAV, "response")
            && let Some(c) = cur
        {
            c.status = status_code(text);
        }
    } else if name == key(DAV, "propstat") {
        if let Some(c) = cur
            && matches!(*stat_code, Some(200..=299))
        {
            c.props.append(stat_props);
        }
        stat_props.clear();
    } else if name == key(DAV, "response")
        && let Some(c) = cur.take()
    {
        out.push(c);
    }
}

pub fn escape(s: &str) -> String {
    quick_xml::escape::escape(s).to_string()
}

pub const PROPFIND_PRINCIPAL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/><d:resourcetype/></d:prop></d:propfind>"#;

pub const PROPFIND_HOME: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>"#;

pub const PROPFIND_CALENDARS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:a="http://apple.com/ns/ical/" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.com/ns"><d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><cs:getctag/><d:sync-token/><c:supported-calendar-component-set/><d:current-user-privilege-set/><d:owner/><oc:owner-principal/><nc:owner-displayname/><oc:invite/><cs:publish-url/></d:prop></d:propfind>"#;

/// A principal's display name (a shared calendar's owner).
pub const PROPFIND_DISPLAYNAME: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:"><d:prop><d:displayname/></d:prop></d:propfind>"#;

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

    const HOME: &str = r##"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:x1="http://apple.com/ns/ical/">
 <d:response>
  <d:href>/remote.php/dav/calendars/me/</d:href>
  <d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
 </d:response>
 <d:response>
  <d:href>/remote.php/dav/calendars/me/personal/</d:href>
  <d:propstat>
   <d:prop>
    <d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>
    <d:displayname>Personal &amp; Work</d:displayname>
    <x1:calendar-color>#0082C9FF</x1:calendar-color>
    <cs:getctag>"ctag-1"</cs:getctag>
    <d:sync-token>http://sabre.io/ns/sync/7</d:sync-token>
    <cal:supported-calendar-component-set><cal:comp name="VEVENT"/><cal:comp name="VTODO"/></cal:supported-calendar-component-set>
   </d:prop>
   <d:status>HTTP/1.1 200 OK</d:status>
  </d:propstat>
  <d:propstat><d:prop><d:other/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>
 </d:response>
</d:multistatus>"##;

    #[test]
    fn reads_calendar_list() {
        let r = multistatus(HOME).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].href, "/remote.php/dav/calendars/me/");
        assert_eq!(
            r[0].prop(DAV, "resourcetype").unwrap().children,
            vec![key(DAV, "collection")]
        );
        let c = &r[1];
        assert!(
            c.prop(DAV, "resourcetype")
                .unwrap()
                .children
                .contains(&key(CALDAV, "calendar"))
        );
        assert_eq!(c.text(DAV, "displayname").unwrap(), "Personal & Work");
        assert_eq!(c.text(APPLE, "calendar-color").unwrap(), "#0082C9FF");
        assert_eq!(c.text(CS, "getctag").unwrap(), "\"ctag-1\"");
        assert_eq!(
            c.text(DAV, "sync-token").unwrap(),
            "http://sabre.io/ns/sync/7"
        );
        assert_eq!(
            c.prop(CALDAV, "supported-calendar-component-set")
                .unwrap()
                .comps,
            vec!["VEVENT", "VTODO"]
        );
        assert!(c.prop(DAV, "other").is_none(), "404 propstat ignored");
    }

    #[test]
    fn reads_hrefs_inside_props_and_default_namespaces() {
        let body = r#"<multistatus xmlns="DAV:"><response><href>/dav/</href><propstat><prop>
<current-user-principal><href>/dav/principals/me/</href></current-user-principal>
<C:calendar-home-set xmlns:C="urn:ietf:params:xml:ns:caldav"><href>/dav/calendars/me/</href></C:calendar-home-set>
</prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;
        let r = multistatus(body).unwrap();
        assert_eq!(r[0].href, "/dav/");
        assert_eq!(
            r[0].href_in(DAV, "current-user-principal").unwrap(),
            "/dav/principals/me/"
        );
        assert_eq!(
            r[0].href_in(CALDAV, "calendar-home-set").unwrap(),
            "/dav/calendars/me/"
        );
    }

    #[test]
    fn reads_calendar_data_escaped_and_cdata() {
        let body = "<d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\">\
<d:response><d:href>/c/a.ics</d:href><d:propstat><d:prop><d:getetag>\"e1\"</d:getetag>\
<c:calendar-data>BEGIN:VCALENDAR\r\nSUMMARY:A &amp; B &#60;x&#x3E;\r\nEND:VCALENDAR\r\n</c:calendar-data>\
</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>\
<d:response><d:href>/c/b.ics</d:href><d:propstat><d:prop><d:getetag>\"e2\"</d:getetag>\
<c:calendar-data><![CDATA[BEGIN:VCALENDAR\nSUMMARY:<raw>\nEND:VCALENDAR]]></c:calendar-data>\
</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>\
<d:response><d:href>/c/gone.ics</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>\
</d:multistatus>";
        let r = multistatus(body).unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].text(DAV, "getetag").unwrap(), "\"e1\"");
        assert_eq!(
            r[0].prop(CALDAV, "calendar-data").unwrap().text,
            "BEGIN:VCALENDAR\r\nSUMMARY:A & B <x>\r\nEND:VCALENDAR\r\n"
        );
        assert_eq!(
            r[1].prop(CALDAV, "calendar-data").unwrap().text,
            "BEGIN:VCALENDAR\nSUMMARY:<raw>\nEND:VCALENDAR"
        );
        assert_eq!(r[2].status, Some(404));
        assert!(r[2].props.is_empty());
    }

    #[test]
    fn broken_xml_is_an_error() {
        assert_eq!(
            multistatus("<d:multistatus xmlns:d=\"DAV:\"><d:response>"),
            Err(XmlError)
        );
        assert_eq!(multistatus("<a></b>"), Err(XmlError));
    }

    #[test]
    fn query_escapes() {
        let q = calendar_query("20260901T000000Z", "20271201T000000Z");
        assert!(q.contains(r#"<c:time-range start="20260901T000000Z" end="20271201T000000Z"/>"#));
    }
}

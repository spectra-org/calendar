//! CalDAV client: discovery (current-user-principal, calendar-home-set,
//! `.well-known/caldav`), the calendar list with ctags, and a calendar-query
//! REPORT for a time window. Every request carries basic auth; redirects are
//! followed only within the same origin, so the password never leaves it.

use std::fmt;

use crate::http::{Auth, NetError, Request, Response, Transport};
use crate::xml::{self, APPLE, CALDAV, CS, DAV, DavResponse, NC, OC};

/// Why a sync failed. Kinds only: no URL, server text or secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DavError {
    /// 401: wrong user or app password (revoked?).
    Auth,
    /// 403.
    Forbidden,
    /// 404 where the account's address should be.
    NotFound,
    /// Another status.
    Status(u16),
    /// The server's reply could not be read.
    BadReply,
    /// No calendar home found from the account's address.
    NoCalendars,
    /// 412 on a write: the resource changed on the server, or (create)
    /// one exists already.
    Conflict,
    /// A redirect to another origin or too many of them.
    Redirect,
    /// No answer: offline, DNS, refused, TLS, timeout.
    Net(NetError),
}

impl DavError {
    /// The kind for `state`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Auth => "auth",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not_found",
            Self::Status(_) => "server",
            Self::BadReply => "bad_reply",
            Self::NoCalendars => "no_calendars",
            Self::Redirect => "redirect",
            Self::Conflict => "conflict",
            Self::Net(NetError::Timeout) => "timeout",
            Self::Net(_) => "network",
        }
    }

    /// The server could not be reached (as opposed to it saying no).
    pub fn offline(&self) -> bool {
        matches!(self, Self::Net(_))
    }
}

impl fmt::Display for DavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Auth => f.write_str("login refused (401): wrong user or app password"),
            Self::Forbidden => f.write_str("access refused (403)"),
            Self::NotFound => f.write_str("not found (404): check the account url"),
            Self::Status(s) => write!(f, "server answered HTTP {s}"),
            Self::BadReply => f.write_str("the server's reply could not be read"),
            Self::NoCalendars => f.write_str("no calendars found at the account url"),
            Self::Redirect => f.write_str("redirected to another server; refused"),
            Self::Conflict => f.write_str("changed on the server (412)"),
            Self::Net(e) => write!(f, "unreachable ({e})"),
        }
    }
}

/// A calendar collection on the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCal {
    /// Absolute URL.
    pub url: String,
    /// The last part of its path: the key in config.
    pub id: String,
    pub name: Option<String>,
    /// `#rrggbb`.
    pub color: Option<String>,
    pub ctag: Option<String>,
    pub sync_token: Option<String>,
    /// From `current-user-privilege-set`: `write`, `write-content` or `all`;
    /// `true` when the server does not say.
    pub writable: bool,
    /// The owner's principal as the server gives it: Nextcloud's
    /// `oc:owner-principal`, else DAV `owner`.
    pub owner: Option<String>,
    /// Nextcloud's `nc:owner-displayname`.
    pub owner_name: Option<String>,
    /// How many sharees `oc:invite` lists; `None` without the property.
    pub invites: Option<u32>,
    /// A public link exists (`cs:publish-url`).
    pub published: bool,
}

/// One calendar object resource.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub href: String,
    pub etag: Option<String>,
    pub ics: String,
}

/// `scheme://host[:port]` of an absolute URL.
pub fn origin(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    Some(&url[..scheme.len() + 3 + end])
}

/// `href` (absolute, absolute-path or relative) against `base`; `None` for
/// another origin.
pub fn resolve(base: &str, href: &str) -> Option<String> {
    let o = origin(base)?;
    let abs = if href.contains("://") {
        href.to_string()
    } else if href.starts_with('/') {
        format!("{o}{href}")
    } else {
        let path_end = base
            .rfind('/')
            .filter(|i| *i >= o.len())
            .unwrap_or(base.len());
        let dir = &base[..path_end];
        format!("{dir}/{href}")
    };
    (origin(&abs)? == o).then_some(abs)
}

fn last_segment(url: &str) -> String {
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string()
}

/// `#rrggbb` from `#RRGGBB` or `#RRGGBBAA`.
pub fn normalize_color(c: &str) -> Option<String> {
    let h = c.trim().strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.chars().all(|x| x.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", h[..6].to_ascii_lowercase()))
}

/// Whether a calendar's `current-user-privilege-set` allows writing events;
/// no such property: assume yes (the server says no at the write).
fn writable(x: &DavResponse) -> bool {
    let Some(p) = x.prop(DAV, "current-user-privilege-set") else {
        return true;
    };
    ["write", "write-content", "all"]
        .iter()
        .any(|w| p.children.contains(&xml::key(DAV, w)))
}

/// A principal reference's path for comparing: no scheme, host,
/// `principal:` prefix or outer slashes.
fn principal_path(p: &str) -> &str {
    let p = p.trim();
    let p = p.strip_prefix("principal:").unwrap_or(p);
    let p = match p.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("", |i| &rest[i..]),
        None => p,
    };
    p.trim_matches('/')
}

/// Whether two principal references name the same principal.
/// Nextcloud's `oc:owner-principal` is relative to its DAV root
/// (`principals/users/me`) while `current-user-principal` is an absolute
/// path, so one may end the other on a `/` boundary.
pub fn same_principal(a: &str, b: &str) -> bool {
    let (a, b) = (principal_path(a), principal_path(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let tail = |long: &str, short: &str| {
        long.strip_suffix(short)
            .is_some_and(|head| head.ends_with('/'))
    };
    a == b || tail(a, b) || tail(b, a)
}

/// An absolute URL for the principal `owner`, against the user's own
/// principal URL `me`; `None` for another origin.
pub fn principal_url(me: &str, owner: &str) -> Option<String> {
    let owner = owner.trim();
    let owner = owner.strip_prefix("principal:").unwrap_or(owner);
    if owner.contains("://") || owner.starts_with('/') {
        return resolve(me, owner);
    }
    // Relative to the DAV root: the part of `me` before `principals/`.
    let root = me.find("/principals/").map_or_else(
        || origin(me).map(|o| format!("{o}/")),
        |i| Some(me[..=i].to_string()),
    )?;
    // Principals are collections: Nextcloud names them with a slash.
    let slash = if owner.ends_with('/') { "" } else { "/" };
    resolve(me, &format!("{root}{owner}{slash}"))
}

/// Where discovery led: the user's principal and calendar home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    pub principal: String,
    pub home: String,
}

/// The precondition of a PUT.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Put {
    /// `If-None-Match: *`: only if nothing is there.
    Create,
    /// `If-Match`: only over this version.
    Over(String),
    /// Unconditional (overwrite).
    Force,
}

pub struct Dav {
    transport: Transport,
    auth: Option<Auth>,
}

const MAX_REDIRECTS: usize = 3;

impl Dav {
    pub fn new(transport: Transport, auth: Option<Auth>) -> Self {
        Self { transport, auth }
    }

    /// Sends `req`, following same-origin redirects; 2xx (and 207) is Ok.
    async fn send(&self, mut req: Request) -> Result<(String, Response), DavError> {
        req.auth = self.auth.clone();
        for _ in 0..=MAX_REDIRECTS {
            let url = req.url.clone();
            let resp = (self.transport)(req.clone()).await.map_err(DavError::Net)?;
            match resp.status {
                200..=299 => return Ok((url, resp)),
                301 | 302 | 303 | 307 | 308 => {
                    let to = resp.location.as_deref().ok_or(DavError::Redirect)?;
                    req.url = resolve(&url, to).ok_or(DavError::Redirect)?;
                }
                401 => return Err(DavError::Auth),
                403 => return Err(DavError::Forbidden),
                404 => return Err(DavError::NotFound),
                412 => return Err(DavError::Conflict),
                s => return Err(DavError::Status(s)),
            }
        }
        Err(DavError::Redirect)
    }

    async fn propfind(
        &self,
        url: &str,
        depth: &'static str,
        body: &str,
    ) -> Result<(String, Vec<DavResponse>), DavError> {
        let (at, resp) = self
            .send(Request::new("PROPFIND", url).xml(depth, body))
            .await?;
        let r = xml::multistatus(&resp.body).map_err(|_| DavError::BadReply)?;
        Ok((at, r))
    }

    /// The principal URL from `url`, if it names one.
    async fn principal_at(&self, url: &str) -> Result<Option<String>, DavError> {
        let (at, r) = self.propfind(url, "0", xml::PROPFIND_PRINCIPAL).await?;
        Ok(r.iter()
            .find_map(|x| x.href_in(DAV, "current-user-principal"))
            .and_then(|h| resolve(&at, &h)))
    }

    /// The principal and calendar home from the account's address.
    pub async fn discover(&self, url: &str) -> Result<Home, DavError> {
        let principal = match self.principal_at(url).await {
            Ok(Some(p)) => p,
            Ok(None) | Err(DavError::NotFound) | Err(DavError::Status(_)) => {
                let o = origin(url).ok_or(DavError::NoCalendars)?;
                let wk = format!("{o}/.well-known/caldav");
                match self.principal_at(&wk).await {
                    Ok(Some(p)) => p,
                    Ok(None) | Err(DavError::NotFound) => return Err(DavError::NoCalendars),
                    Err(e) => return Err(e),
                }
            }
            Err(e) => return Err(e),
        };
        let (at, r) = self.propfind(&principal, "0", xml::PROPFIND_HOME).await?;
        let home = r
            .iter()
            .find_map(|x| x.href_in(CALDAV, "calendar-home-set"))
            .and_then(|h| resolve(&at, &h))
            .ok_or(DavError::NoCalendars)?;
        Ok(Home { principal, home })
    }

    /// A principal's `displayname`; `None` when it has none.
    pub async fn display_name(&self, url: &str) -> Result<Option<String>, DavError> {
        let (_, r) = self.propfind(url, "0", xml::PROPFIND_DISPLAYNAME).await?;
        Ok(r.iter().find_map(|x| x.text(DAV, "displayname")))
    }

    /// The event calendars in `home`, with their ctags.
    pub async fn calendars(&self, home: &str) -> Result<Vec<RemoteCal>, DavError> {
        let (at, r) = self.propfind(home, "1", xml::PROPFIND_CALENDARS).await?;
        let cal = xml::key(CALDAV, "calendar");
        Ok(r.iter()
            .filter(|x| {
                x.prop(DAV, "resourcetype")
                    .is_some_and(|p| p.children.contains(&cal))
            })
            .filter(|x| {
                x.prop(CALDAV, "supported-calendar-component-set")
                    .is_none_or(|p| p.comps.is_empty() || p.comps.iter().any(|c| c == "VEVENT"))
            })
            .filter_map(|x| {
                let url = resolve(&at, &x.href)?;
                Some(RemoteCal {
                    id: last_segment(&url),
                    url,
                    name: x.text(DAV, "displayname"),
                    color: x
                        .text(APPLE, "calendar-color")
                        .and_then(|c| normalize_color(&c)),
                    ctag: x.text(CS, "getctag"),
                    sync_token: x.text(DAV, "sync-token"),
                    writable: writable(x),
                    owner: x
                        .text(OC, "owner-principal")
                        .or_else(|| x.href_in(DAV, "owner")),
                    owner_name: x.text(NC, "owner-displayname"),
                    invites: x.prop(OC, "invite").map(|p| {
                        let user = xml::key(OC, "user");
                        p.children.iter().filter(|c| **c == user).count() as u32
                    }),
                    published: x.href_in(CS, "publish-url").is_some_and(|h| !h.is_empty()),
                })
            })
            .filter(|c| !c.id.is_empty())
            .collect())
    }

    /// The events overlapping `start`..`end` (`YYYYMMDDTHHMMSSZ`).
    pub async fn events(&self, cal: &str, start: &str, end: &str) -> Result<Vec<Item>, DavError> {
        let body = xml::calendar_query(start, end);
        let (at, resp) = self
            .send(Request::new("REPORT", cal).xml("1", body))
            .await?;
        let r = xml::multistatus(&resp.body).map_err(|_| DavError::BadReply)?;
        Ok(r.into_iter()
            .filter_map(|x| {
                let ics = x.prop(CALDAV, "calendar-data")?.text.clone();
                let href = resolve(&at, &x.href).unwrap_or(x.href.clone());
                Some(Item {
                    etag: x.text(DAV, "getetag"),
                    href,
                    ics,
                })
            })
            .collect())
    }

    /// Writes one calendar object; the new ETag when the server
    /// gives one (it may not, if it changed the data).
    pub async fn put(&self, url: &str, ics: &str, cond: Put) -> Result<Option<String>, DavError> {
        let mut req = Request::new("PUT", url);
        req.content_type = Some("text/calendar; charset=utf-8");
        req.body = Some(ics.to_string());
        match cond {
            Put::Create => req.if_none_match = true,
            Put::Over(e) => req.if_match = Some(e),
            Put::Force => {}
        }
        let (_, resp) = self.send(req).await?;
        Ok(resp.etag)
    }

    /// Deletes one calendar object, only if it is still `etag` when
    /// given. Already gone counts as done.
    pub async fn delete(&self, url: &str, etag: Option<&str>) -> Result<(), DavError> {
        let mut req = Request::new("DELETE", url);
        req.if_match = etag.map(str::to_string);
        match self.send(req).await {
            Ok(_) | Err(DavError::NotFound) => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// A fake CalDAV server for tests: canned replies by method and path.
#[cfg(test)]
pub mod fake {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    use super::*;

    pub const BASE: &str = "https://cal.example.invalid";

    #[derive(Default)]
    pub struct Server {
        pub routes: Mutex<BTreeMap<(String, String), Response>>,
        pub log: Mutex<Vec<Request>>,
        pub offline: Mutex<bool>,
        /// Calendar objects by path: (etag, ics). PUT, DELETE and GET work
        /// on them with ETag preconditions; a REPORT without a route lists
        /// those under its path.
        pub objects: Mutex<BTreeMap<String, (String, String)>>,
        /// Path prefixes where writes get 403.
        pub read_only: Mutex<Vec<String>>,
        pub etags: Mutex<u64>,
    }

    impl Server {
        pub fn put_object(&self, path: &str, etag: &str, ics: &str) {
            self.objects
                .lock()
                .unwrap()
                .insert(path.into(), (etag.into(), ics.into()));
        }

        pub fn object(&self, path: &str) -> Option<(String, String)> {
            self.objects.lock().unwrap().get(path).cloned()
        }

        /// What a real server does with writes and reports on objects.
        fn store(&self, req: &Request, path: &str) -> Option<Response> {
            let status = |status: u16| {
                Some(Response {
                    status,
                    ..Default::default()
                })
            };
            let mut objects = self.objects.lock().unwrap();
            let have = objects.get(path).cloned();
            let ro = self
                .read_only
                .lock()
                .unwrap()
                .iter()
                .any(|p| path.starts_with(p.as_str()));
            let precondition = || match (&req.if_match, req.if_none_match, &have) {
                (Some(_), _, None) => false,
                (Some(m), _, Some((e, _))) => m == e,
                (None, true, Some(_)) => false,
                _ => true,
            };
            match req.method {
                "PUT" => {
                    if ro {
                        return status(403);
                    }
                    if !precondition() {
                        return status(412);
                    }
                    let mut n = self.etags.lock().unwrap();
                    *n += 1;
                    let etag = format!("\"w{n}\"");
                    objects.insert(
                        path.into(),
                        (etag.clone(), req.body.clone().unwrap_or_default()),
                    );
                    Some(Response {
                        status: if have.is_some() { 204 } else { 201 },
                        etag: Some(etag),
                        ..Default::default()
                    })
                }
                "DELETE" => {
                    if ro {
                        return status(403);
                    }
                    if have.is_none() {
                        return status(404);
                    }
                    if !precondition() {
                        return status(412);
                    }
                    objects.remove(path);
                    status(204)
                }
                "GET" => have.map(|(e, ics)| Response {
                    status: 200,
                    etag: Some(e),
                    body: ics,
                    ..Default::default()
                }),
                "REPORT" => {
                    let items: Vec<(String, String, String)> = objects
                        .iter()
                        .filter(|(p, _)| p.starts_with(path))
                        .map(|(p, (e, i))| (p.clone(), e.clone(), i.clone()))
                        .collect();
                    let refs: Vec<(&str, &str, &str)> = items
                        .iter()
                        .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
                        .collect();
                    Some(Response {
                        status: 207,
                        body: report(&refs),
                        ..Default::default()
                    })
                }
                _ => None,
            }
        }

        pub fn route(&self, method: &str, path: &str, status: u16, body: &str) {
            self.routes.lock().unwrap().insert(
                (method.into(), path.into()),
                Response {
                    status,
                    body: body.into(),
                    ..Default::default()
                },
            );
        }

        pub fn redirect(&self, method: &str, path: &str, to: &str) {
            self.routes.lock().unwrap().insert(
                (method.into(), path.into()),
                Response {
                    status: 301,
                    location: Some(to.into()),
                    ..Default::default()
                },
            );
        }

        pub fn requests(&self) -> Vec<(String, String)> {
            self.log
                .lock()
                .unwrap()
                .iter()
                .map(|r| (r.method.to_string(), r.url.clone()))
                .collect()
        }

        pub fn count(&self, method: &str) -> usize {
            self.log
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.method == method)
                .count()
        }

        pub fn transport(self: &Arc<Self>) -> Transport {
            let s = self.clone();
            Arc::new(move |req: Request| {
                let s = s.clone();
                Box::pin(async move {
                    s.log.lock().unwrap().push(req.clone());
                    if *s.offline.lock().unwrap() {
                        return Err(NetError::Network("connection error"));
                    }
                    if req.auth.as_ref().map(|a| a.password.as_str()) != Some("fake-pw") {
                        return Ok(Response {
                            status: 401,
                            ..Default::default()
                        });
                    }
                    let path = req.url.strip_prefix(BASE).unwrap_or(&req.url).to_string();
                    let r = s
                        .routes
                        .lock()
                        .unwrap()
                        .get(&(req.method.into(), path.clone()))
                        .cloned()
                        .or_else(|| s.store(&req, &path));
                    Ok(r.unwrap_or(Response {
                        status: 404,
                        ..Default::default()
                    }))
                })
            })
        }
    }

    pub fn principal(href: &str, principal: &str) -> String {
        format!(
            r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>{href}</d:href><d:propstat><d:prop><d:current-user-principal><d:href>{principal}</d:href></d:current-user-principal></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#
        )
    }

    pub fn home(href: &str, home: &str) -> String {
        format!(
            r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:response><d:href>{href}</d:href><d:propstat><d:prop><c:calendar-home-set><d:href>{home}</d:href></c:calendar-home-set></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#
        )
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
        let mut s = String::from(
            r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">"#,
        );
        for (href, etag, ics) in items {
            s.push_str(&format!(
                r#"<d:response><d:href>{href}</d:href><d:propstat><d:prop><d:getetag>{etag}</d:getetag><c:calendar-data>{}</c:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#,
                crate::xml::escape(ics)
            ));
        }
        s.push_str("</d:multistatus>");
        s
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
}

#[cfg(test)]
mod tests {
    use super::fake::*;
    use super::*;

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
            DavError::NoCalendars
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
}

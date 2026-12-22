//! CalDAV over the kit's WebDAV client (`spectra-dav`): discovery of the
//! calendar home, the calendar list with ctags, sharing properties and
//! privileges, a calendar-query REPORT for a time window, and writes of
//! iCalendar objects.

pub use spectra_dav::{
    DavError, Home, Put, Service, origin, principal_url, resolve, same_principal,
};
use spectra_dav::{last_segment, writable};

use crate::http::{Auth, Transport};
use crate::xml::{self, APPLE, CALDAV, CS, DAV, NC, OC};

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

/// `#rrggbb` from `#RRGGBB` or `#RRGGBBAA`.
pub fn normalize_color(c: &str) -> Option<String> {
    let h = c.trim().strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.chars().all(|x| x.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", h[..6].to_ascii_lowercase()))
}

/// The kit's client, speaking CalDAV.
pub struct Dav {
    dav: spectra_dav::Dav,
}

impl Dav {
    pub fn new(transport: Transport, auth: Option<Auth>) -> Self {
        Self {
            dav: spectra_dav::Dav::new(transport, auth),
        }
    }

    /// The principal and calendar home from the account's address.
    pub async fn discover(&self, url: &str) -> Result<Home, DavError> {
        self.dav.discover(url, Service::CalDav).await
    }

    /// A principal's `displayname`; `None` when it has none.
    pub async fn display_name(&self, url: &str) -> Result<Option<String>, DavError> {
        self.dav.display_name(url).await
    }

    /// The event calendars in `home`, with their ctags.
    pub async fn calendars(&self, home: &str) -> Result<Vec<RemoteCal>, DavError> {
        let (at, r) = self
            .dav
            .propfind(home, "1", xml::PROPFIND_CALENDARS)
            .await?;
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
        let (at, r) = self.dav.report(cal, "1", &body).await?;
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
        let ct = "text/calendar; charset=utf-8";
        self.dav.put(url, ct, ics, cond).await
    }

    /// Deletes one calendar object, only if it is still `etag` when
    /// given. Already gone counts as done.
    pub async fn delete(&self, url: &str, etag: Option<&str>) -> Result<(), DavError> {
        self.dav.delete(url, etag).await
    }
}

/// A fake CalDAV server for tests: the kit's, with calendar homes.
#[cfg(test)]
pub mod fake;

#[cfg(test)]
mod tests;

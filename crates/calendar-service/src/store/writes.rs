//! The network side of writes and the deletes held for undo, kept
//! in `<state>/calendar/pending.json` so a stop or crash inside the window
//! still sends them (at the next start). The file holds addresses and
//! ETags, never event text.

use std::path::Path;

use serde::{Deserialize, Serialize};
use spectra_servicekit::fsutil::write_atomic;

use crate::config::Account;
use crate::dav::{Dav, DavError, Item, Put};
use crate::http::{Auth, Transport};
use crate::run::Fail;
use crate::secret::{SecretStore, password};

pub const PENDING: &str = "pending.json";

/// What a finished write changes in the cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheOp {
    Upsert {
        account: String,
        calendar: String,
        item: Item,
    },
    Remove {
        account: String,
        calendar: String,
        href: String,
    },
}

/// A delete waiting for its undo window or being sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingDelete {
    pub account: String,
    pub calendar: String,
    pub href: String,
    pub etag: Option<String>,
}

/// The protocol's error kind for a failed write.
pub fn kind(f: &Fail) -> &'static str {
    match f {
        Fail::Password(_) => "auth",
        Fail::Dav(d) => match d {
            DavError::Auth => "auth",
            DavError::Forbidden => "read_only",
            DavError::NotFound => "not_found",
            DavError::Conflict => "conflict",
            DavError::Net(_) => "offline",
            DavError::Status(_)
            | DavError::BadReply
            | DavError::Redirect
            | DavError::NoCalendars => "server",
        },
    }
}

/// A client for `a`, with its password.
pub async fn connect(
    a: &Account,
    secrets: &std::sync::Arc<dyn SecretStore>,
    transport: Transport,
) -> Result<Dav, Fail> {
    let pw = password(a, secrets).await.map_err(Fail::Password)?;
    let user = a.username.clone().unwrap_or_else(|| a.name.clone());
    Ok(Dav::new(transport, Some(Auth { user, password: pw })))
}

/// PUTs `ics` at `href` and returns the cache entry for it.
pub async fn put(dav: &Dav, href: &str, ics: String, cond: Put) -> Result<Item, Fail> {
    let etag = dav.put(href, &ics, cond).await.map_err(Fail::Dav)?;
    Ok(Item {
        href: href.to_string(),
        etag,
        ics,
    })
}

pub async fn delete(dav: &Dav, d: &PendingDelete) -> Result<(), Fail> {
    dav.delete(&d.href, d.etag.as_deref())
        .await
        .map_err(Fail::Dav)
}

pub fn load_pending(dir: &Path) -> Vec<PendingDelete> {
    std::fs::read_to_string(dir.join(PENDING))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Writes the list, or removes the file when it is empty.
pub fn save_pending(dir: &Path, list: &[PendingDelete]) {
    let path = dir.join(PENDING);
    if list.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let written = crate::cache::private_dir(dir)
        .map_err(|e| e.kind().to_string())
        .and_then(|()| serde_json::to_string(list).map_err(|_| "serialize failed".to_string()))
        .and_then(|s| write_atomic(&path, &s).map_err(|e| e.kind().to_string()));
    if let Err(e) = written {
        eprintln!("calendar: cannot save the held deletes ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_round_trip_and_empty_removes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("calendar");
        assert!(load_pending(&dir).is_empty());
        let p = PendingDelete {
            account: "cloud".into(),
            calendar: "personal".into(),
            href: "https://x.invalid/a.ics".into(),
            etag: Some("\"e\"".into()),
        };
        save_pending(&dir, std::slice::from_ref(&p));
        assert_eq!(load_pending(&dir), vec![p]);
        save_pending(&dir, &[]);
        assert!(!dir.join(PENDING).exists());
    }

    #[test]
    fn error_kinds() {
        use crate::http::NetError;
        assert_eq!(kind(&Fail::Dav(DavError::Conflict)), "conflict");
        assert_eq!(kind(&Fail::Dav(DavError::Forbidden)), "read_only");
        assert_eq!(
            kind(&Fail::Dav(DavError::Net(NetError::Timeout))),
            "offline"
        );
        assert_eq!(kind(&Fail::Dav(DavError::Status(500))), "server");
        assert_eq!(kind(&Fail::Dav(DavError::Auth)), "auth");
    }
}

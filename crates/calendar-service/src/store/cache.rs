//! One file per calendar in `<state>/calendar/`, so a restart shows events
//! before the network answers. Named by a hash of account and calendar id,
//! the folder is private (0700): the files hold event text.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use spectra_servicekit::fsutil::write_atomic;

use crate::dav::Item;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalFile {
    pub account: String,
    pub id: String,
    pub url: String,
    /// Place in the server's list.
    pub pos: usize,
    pub name: Option<String>,
    /// The server's colour, `#rrggbb`.
    pub color: Option<String>,
    pub ctag: Option<String>,
    /// Kept for step 2 (sync-collection, writes).
    pub sync_token: Option<String>,
    /// The window the items were fetched for (`Window::key`).
    pub window: String,
    pub items: Vec<Item>,
    /// The user may write events here; cache files without it: yes.
    #[serde(default = "yes")]
    pub writable: bool,
    /// Shared with others or by someone else, owner name included,
    /// so a restart needs no look-up.
    #[serde(default)]
    pub shared: Option<crate::share::Share>,
}

fn yes() -> bool {
    true
}

/// FNV-1a, 64 bit: stable across runs and builds.
pub fn fnv(parts: &[&str]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.bytes().chain(std::iter::once(0)) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

pub fn path(dir: &Path, account: &str, id: &str) -> PathBuf {
    dir.join(format!("{:016x}.json", fnv(&[account, id])))
}

pub(crate) fn private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// Every readable calendar file; damaged ones are skipped with a log line
/// that quotes nothing from them.
pub fn load_all(dir: &Path) -> Vec<CalFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json")
            || matches!(
                p.file_name().and_then(|x| x.to_str()),
                Some("synced.json" | "accounts.json" | crate::shown::FILE | crate::writes::PENDING)
            )
        {
            continue;
        }
        match std::fs::read_to_string(&p)
            .ok()
            .and_then(|t| serde_json::from_str::<CalFile>(&t).ok())
        {
            Some(f) => out.push(f),
            None => eprintln!("calendar: a cache file is damaged, ignoring it"),
        }
    }
    out.sort_by(|a, b| (&a.account, a.pos, &a.id).cmp(&(&b.account, b.pos, &b.id)));
    out
}

/// A write error is logged and changes nothing else.
pub fn save(dir: &Path, f: &CalFile) {
    let written = private_dir(dir)
        .map_err(|e| e.kind().to_string())
        .and_then(|()| serde_json::to_string(f).map_err(|_| "serialize failed".to_string()))
        .and_then(|s| {
            write_atomic(&path(dir, &f.account, &f.id), &s).map_err(|e| e.kind().to_string())
        });
    if let Err(e) = written {
        eprintln!("calendar: cannot save the cache ({e})");
    }
}

/// When each account last synced, so a restart still says how fresh the cache is.
pub fn load_synced(dir: &Path) -> std::collections::BTreeMap<String, u64> {
    std::fs::read_to_string(dir.join("synced.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_synced(dir: &Path, m: &std::collections::BTreeMap<String, u64>) {
    let written = private_dir(dir)
        .map_err(|e| e.kind().to_string())
        .and_then(|()| serde_json::to_string(m).map_err(|_| "serialize failed".to_string()))
        .and_then(|s| write_atomic(&dir.join("synced.json"), &s).map_err(|e| e.kind().to_string()));
    if let Err(e) = written {
        eprintln!("calendar: cannot save the cache ({e})");
    }
}

pub fn remove(dir: &Path, account: &str, id: &str) {
    let _ = std::fs::remove_file(path(dir, account, id));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(account: &str, id: &str, pos: usize) -> CalFile {
        CalFile {
            account: account.into(),
            id: id.into(),
            url: format!("https://x.invalid/{id}/"),
            pos,
            name: Some("Fake".into()),
            color: None,
            ctag: Some("c".into()),
            sync_token: None,
            window: "w".into(),
            items: vec![Item {
                href: "/a.ics".into(),
                etag: Some("\"e\"".into()),
                ics: "BEGIN:VCALENDAR".into(),
            }],
            writable: true,
            shared: None,
        }
    }

    #[test]
    fn round_trip_private_and_sorted() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("calendar");
        save(&dir, &file("b", "x", 0));
        save(&dir, &file("a", "y", 1));
        save(&dir, &file("a", "z", 0));
        std::fs::write(dir.join("junk.json"), "{").unwrap();
        let all = load_all(&dir);
        let ids: Vec<&str> = all.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["z", "y", "x"]);
        assert_eq!(all[0], file("a", "z", 0));
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        remove(&dir, "a", "y");
        assert_eq!(load_all(&dir).len(), 2);
        assert!(load_all(&tmp.path().join("none")).is_empty());
        let mut m = std::collections::BTreeMap::new();
        m.insert("a".to_string(), 7u64);
        save_synced(&dir, &m);
        assert_eq!(load_synced(&dir), m);
        assert_eq!(load_all(&dir).len(), 2, "synced.json is not a calendar");
    }

    #[test]
    fn names_hide_the_ids() {
        let p = path(Path::new("/s"), "cloud", "therapy");
        let name = p.file_name().unwrap().to_str().unwrap();
        assert!(!name.contains("therapy") && !name.contains("cloud"));
        assert_ne!(fnv(&["a", "bc"]), fnv(&["ab", "c"]));
    }
}

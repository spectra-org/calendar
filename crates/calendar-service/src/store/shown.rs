//! Which calendars the user hid or showed: `<state>/calendar/
//! shown.json`, `{"<account>": {"<calendar id>": bool}}`. Only explicit
//! choices are kept; a calendar without one is shown when it is enabled.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use spectra_servicekit::fsutil::write_atomic;

pub const FILE: &str = "shown.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Shown(BTreeMap<String, BTreeMap<String, bool>>);

impl Shown {
    pub fn get(&self, account: &str, id: &str) -> Option<bool> {
        self.0.get(account).and_then(|m| m.get(id)).copied()
    }

    pub fn set(&mut self, account: &str, id: &str, shown: bool) {
        self.0
            .entry(account.to_string())
            .or_default()
            .insert(id.to_string(), shown);
    }

    /// Shown in the views: enabled in the config and not hidden.
    pub fn is_shown(&self, account: &str, id: &str, enable: bool) -> bool {
        enable && self.get(account, id).unwrap_or(true)
    }
}

/// A missing or damaged file is no choice at all (logged without content).
pub fn load(dir: &Path) -> Shown {
    match std::fs::read_to_string(dir.join(FILE)) {
        Ok(t) => serde_json::from_str(&t).unwrap_or_else(|_| {
            eprintln!("calendar: {FILE} is damaged, showing every calendar");
            Shown::default()
        }),
        Err(_) => Shown::default(),
    }
}

/// A write error is logged and changes nothing else.
pub fn save(dir: &Path, s: &Shown) {
    let written = crate::cache::private_dir(dir)
        .map_err(|e| e.kind().to_string())
        .and_then(|()| serde_json::to_string(s).map_err(|_| "serialize failed".to_string()))
        .and_then(|t| write_atomic(&dir.join(FILE), &t).map_err(|e| e.kind().to_string()));
    if let Err(e) = written {
        eprintln!("calendar: cannot save {FILE} ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("calendar");
        assert_eq!(load(&dir), Shown::default());
        let mut s = Shown::default();
        assert!(s.is_shown("cloud", "work", true));
        assert!(!s.is_shown("cloud", "work", false));
        s.set("cloud", "work", false);
        s.set("cloud", "home", true);
        assert!(!s.is_shown("cloud", "work", true));
        assert!(!s.is_shown("cloud", "home", false), "enable = false wins");
        save(&dir, &s);
        assert_eq!(load(&dir), s);
        let t = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(t, r#"{"cloud":{"home":true,"work":false}}"#);
        assert!(crate::cache::load_all(&dir).is_empty(), "not a calendar");
        std::fs::write(dir.join(FILE), "{").unwrap();
        assert_eq!(load(&dir), Shown::default());
    }
}

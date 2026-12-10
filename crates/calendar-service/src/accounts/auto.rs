//! A calendar with no account (none in the config, none added in the app)
//! uses the shared Nextcloud account by itself, so signing in once (the
//! welcome, the Nextcloud window) is enough. Once per shared account
//! (`calendar/shared-used.json`): removed from Calendar, it stays removed.
//! Never beside an account the user or the config set; writes only
//! Calendar's own accounts.json, never the shared file or the keyring.

use std::path::Path;

use serde::{Deserialize, Serialize};
use spectra_accounts::flow::share::use_shared;
use spectra_accounts::shared;
use spectra_accounts::store::{self, Stored};
use spectra_calendar_core::accounts as core;
use spectra_calendar_core::config::Config;

/// The shared accounts Calendar used by itself once, in its state dir.
pub const USED: &str = "shared-used.json";

#[derive(Serialize, Deserialize)]
struct Used {
    version: u32,
    used: Vec<String>,
}

fn read_used(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Used>(&t).ok())
        .map(|u| u.used)
        .unwrap_or_default()
}

/// Adds an account using the shared Nextcloud account when `cfg` (the
/// config as loaded) and the app have none and that shared account was
/// never used so before. Returns the new account's name.
pub fn use_shared_if_none(dir: &Path, cfg: &Config) -> Option<String> {
    let file = core::file(dir);
    // A broken file is no "no account": never written over.
    let s = store::read(&file).ok()?;
    if !core::merged(cfg, &s).is_empty() {
        return None;
    }
    let shared_file = core::shared_file(dir);
    let sf = shared::read(&shared_file).ok()?;
    let sh = sf.first(core::SHARED_KIND)?;
    let used_file = dir.join(USED);
    let mut used = read_used(&used_file);
    if used.contains(&sh.name) {
        return None;
    }
    // As the window names it: the user, else the shared name.
    let name = if store::valid_name(&sh.user) {
        sh.user.clone()
    } else {
        sh.name.clone()
    };
    let add = Stored::using_shared(&name, "caldav", &sh.name);
    if let Err(e) = use_shared(&file, &shared_file, add, &sh.name) {
        eprintln!(
            "calendar: could not use the shared account {:?}: {e}",
            sh.name
        );
        return None;
    }
    used.push(sh.name.clone());
    let text = serde_json::to_string_pretty(&Used { version: 1, used }).unwrap_or_default();
    if let Err(e) = std::fs::write(&used_file, text) {
        eprintln!("calendar: {}: {e}", used_file.display());
    }
    eprintln!(
        "calendar: no account of its own; {name} uses the shared account {}",
        sh.name
    );
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectra_accounts::Shared;
    use spectra_calendar_core::config::file::parse_calendar_toml;

    fn dirs() -> (tempfile::TempDir, std::path::PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("spectra").join("calendar");
        std::fs::create_dir_all(&d).unwrap();
        (t, d)
    }

    fn sign_in(dir: &Path, user: &str) {
        shared::edit(&core::shared_file(dir), |f| {
            f.put(Shared::new(
                "nextcloud",
                "nextcloud",
                "https://c.example",
                user,
            ))
        })
        .unwrap()
        .unwrap();
    }

    fn names(dir: &Path) -> Vec<String> {
        store::read(&core::file(dir))
            .unwrap()
            .added
            .iter()
            .map(|a| a.name.clone())
            .collect()
    }

    #[test]
    fn uses_it_once_when_there_is_none() {
        let (_t, d) = dirs();
        let c = Config::default();
        assert_eq!(use_shared_if_none(&d, &c), None);
        sign_in(&d, "alice");
        assert_eq!(use_shared_if_none(&d, &c).as_deref(), Some("alice"));
        let s = store::read(&core::file(&d)).unwrap();
        assert_eq!(s.added[0].shared(), Some("nextcloud"));
        // There now: nothing more.
        assert_eq!(use_shared_if_none(&d, &c), None);
        // Removed: stays removed.
        store::edit(&core::file(&d), |s| s.remove("alice")).unwrap();
        assert_eq!(use_shared_if_none(&d, &c), None);
        assert!(names(&d).is_empty());
    }

    #[test]
    fn never_beside_an_account_of_its_own() {
        let (_t, d) = dirs();
        sign_in(&d, "alice");
        // One in the config.
        let c = parse_calendar_toml(
            "[[accounts]]\nname = \"work\"\nurl = \"https://w.example/dav\"\nusername = \"me\"\n",
        )
        .unwrap();
        assert_eq!(use_shared_if_none(&d, &c), None);
        // One added in the app.
        let mut a = Stored {
            name: "own".into(),
            kind: "caldav".into(),
            ..Default::default()
        };
        a.fields
            .insert("url".into(), "https://w.example/dav".into());
        store::edit(&core::file(&d), |s| s.add(a)).unwrap().unwrap();
        assert_eq!(use_shared_if_none(&d, &Config::default()), None);
        assert_eq!(names(&d), ["own"]);
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        let (_t, d) = dirs();
        sign_in(&d, "alice");
        std::fs::write(core::file(&d), "{broken").unwrap();
        assert_eq!(use_shared_if_none(&d, &Config::default()), None);
        assert_eq!(std::fs::read_to_string(core::file(&d)).unwrap(), "{broken");
    }

    #[test]
    fn a_user_name_unfit_for_an_account_takes_the_shared_name() {
        let (_t, d) = dirs();
        sign_in(&d, "alice@c.example");
        assert_eq!(
            use_shared_if_none(&d, &Config::default()).as_deref(),
            Some("nextcloud")
        );
    }
}

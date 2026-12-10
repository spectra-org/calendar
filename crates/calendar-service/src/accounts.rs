//! The calendar's accounts in the app (the accounts kit): accounts
//! added in the app live in `<state>/calendar/accounts.json`, those of the
//! config (`[[calendar.accounts]]`) are managed by it (locked here). The
//! service runs the accounts page's actions (`actor`, `actions`): sign-ins
//! behind the kit's `LoginFlow` (`nextcloud`: Login Flow v2; `password`: a
//! CalDAV password), Test connection behind `ConnectionTest` (`test`), and
//! their part of `state.calendar` (`view`), and the shared Nextcloud
//! account (`shared`: use it, or let a sign-in become it). Passwords only in
//! the keyring, under the account's name (a shared one's at
//! `spectra/<shared name>`), or where the config points.

use std::path::{Path, PathBuf};

use spectra_accounts::Declared;
use spectra_accounts::adopt::at_start;
use spectra_accounts::adopt::earlier::{self as copies, Earlier, Parse};
#[cfg(test)]
use spectra_accounts::store;
use spectra_calendar_core::accounts::{self as core, declared};
use spectra_calendar_core::config::file::{parse_calendar_toml, parse_spectra_toml};
use spectra_calendar_core::config::{Config, Source};

mod actions;
mod actor;
mod auto;
mod keep;
pub mod nextcloud;
pub mod password;
mod shared;
pub mod test;
pub mod view;

pub use actor::{Ctx, Handle, Msg, spawn};
pub use auto::use_shared_if_none;
pub use view::{AccountsState, compose};

/// An account's keyring key: its name (`spectra-calendar login` stores it
/// so), so existing sign-ins keep working.
pub fn key(name: &str) -> &str {
    name
}

/// The calendar ran here before: its state dir holds a sync's traces.
pub fn used_before(dir: &Path) -> bool {
    dir.join("synced.json").exists() || !crate::cache::load_all(dir).is_empty()
}

/// The one-time move of the config's accounts into the app, at the
/// service's start with a config that loaded. Never writes the config.
pub fn adopt_at_start(dir: &Path, cfg: &Config, src: &Source) {
    at_start(
        "calendar",
        &core::file(dir),
        &declared(cfg),
        || earlier(src),
        used_before(dir),
        &core::managed_by(src),
    );
}

/// The earlier copies of calendar.toml and config.toml next to `src`'s
/// file (home-manager's `*.hm-backup`), newest first.
pub fn earlier(src: &Source) -> Vec<Earlier> {
    let Some(dir) = src.path().and_then(Path::parent) else {
        return Vec::new();
    };
    let own = |t: &str| -> Result<Vec<Declared>, String> {
        parse_calendar_toml(t)
            .map(|c| declared(&c))
            .map_err(|e| format!("{e:#}"))
    };
    let spectra = |t: &str| -> Result<Vec<Declared>, String> {
        parse_spectra_toml(t)
            .map(|c| declared(&c))
            .map_err(|e| format!("{e:#}"))
    };
    let files: [(PathBuf, Parse<'_>); 2] = [
        (dir.join("calendar.toml"), &own),
        (dir.join("config.toml"), &spectra),
    ];
    copies::read("calendar", &files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectra_calendar_core::config::file::parse_calendar_toml;

    fn cfg() -> Config {
        parse_calendar_toml(
            "[[accounts]]\nname = \"cloud\"\nurl = \"https://c.example/remote.php/dav\"\nusername = \"me\"\n",
        )
        .unwrap()
    }

    #[test]
    fn adopts_once_where_the_calendar_ran() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path();
        let src = Source::App(dir.join("calendar.toml"));
        // A fresh install: marked, nothing copied (stays managed by config).
        adopt_at_start(dir, &cfg(), &src);
        let s = store::read(&core::file(dir)).unwrap();
        assert!(s.adopted && s.added.is_empty());

        let t = tempfile::tempdir().unwrap();
        let dir = t.path();
        std::fs::write(dir.join("synced.json"), "{\"cloud\":1}").unwrap();
        assert!(used_before(dir));
        adopt_at_start(dir, &cfg(), &src);
        let s = store::read(&core::file(dir)).unwrap();
        let a = s.find("cloud").unwrap();
        assert!(a.adopted);
        assert_eq!(a.fields["username"], "me");
        // The config no longer declares it: it carries on from the app.
        let e = core::effective(&Config::default(), &s, &Default::default());
        assert_eq!(e.accounts[0].name, "cloud");
        // Never again.
        std::fs::write(core::file(dir), "{\"version\":1,\"adopted\":true}").unwrap();
        adopt_at_start(dir, &cfg(), &src);
        assert!(store::read(&core::file(dir)).unwrap().added.is_empty());
    }

    /// home-manager replaced config.toml before adoption ran:
    /// the account comes back from config.toml.hm-backup's [calendar].
    #[test]
    fn a_lost_account_comes_back_from_the_hm_backup() {
        let t = tempfile::tempdir().unwrap();
        let cfg_dir = t.path().join("spectra");
        let state = t.path().join("calendar");
        std::fs::create_dir_all(&cfg_dir).unwrap();
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(cfg_dir.join("config.toml"), "[calendar]\nenable = true\n").unwrap();
        std::fs::write(
            cfg_dir.join("config.toml.hm-backup"),
            "[bar]\n\n[calendar]\nenable = true\n\n[[calendar.accounts]]\nname = \"nextcloud\"\nkind = \"caldav\"\nurl = \"https://c.example/remote.php/dav\"\nusername = \"me\"\n",
        )
        .unwrap();
        std::fs::write(state.join("synced.json"), "{}").unwrap();
        std::fs::write(core::file(&state), "{\"version\":1,\"adopted\":true}").unwrap();
        let src = Source::Spectra(cfg_dir.join("config.toml"));
        let c = spectra_calendar_core::config::load(&src).unwrap();
        adopt_at_start(&state, &c, &src);
        let s = store::read(&core::file(&state)).unwrap();
        let a = s.find("nextcloud").unwrap();
        assert!(a.adopted && s.restored);
        assert_eq!(a.fields["username"], "me");
        assert_eq!(
            core::effective(&c, &s, &Default::default()).accounts.len(),
            1
        );
        // Removed in the app later: stays removed.
        store::edit(&core::file(&state), |s| s.remove("nextcloud")).unwrap();
        adopt_at_start(&state, &c, &src);
        assert!(store::read(&core::file(&state)).unwrap().added.is_empty());
    }

    /// The user's calendar state (adopted fine): nothing changes.
    #[test]
    fn an_adopted_account_is_left_alone() {
        let t = tempfile::tempdir().unwrap();
        let state = t.path();
        std::fs::write(state.join("synced.json"), "{}").unwrap();
        std::fs::write(
            core::file(state),
            "{\"version\":1,\"added\":[{\"name\":\"nextcloud\",\"kind\":\"caldav\",\"adopted\":true,\"url\":\"https://c.example\"}],\"adopted\":true}",
        )
        .unwrap();
        std::fs::write(
            state.join("calendar.toml.hm-backup"),
            "[[accounts]]\nname = \"other\"\nurl = \"https://o.example\"\n",
        )
        .unwrap();
        let src = Source::App(state.join("calendar.toml"));
        adopt_at_start(state, &Config::default(), &src);
        let s = store::read(&core::file(state)).unwrap();
        assert_eq!(s.added.len(), 1);
        assert!(s.restored);
    }
}

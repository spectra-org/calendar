//! `login` and `logout`: Nextcloud Login Flow v2 in the browser, the
//! app password into the keyring. The account goes to the app's
//! accounts (`<state>/calendar/accounts.json`); one the config declares
//! stays the config's (only the keyring changes). Never writes the config.

use std::path::Path;
use std::sync::Arc;

use spectra_accounts::store::{self, Stored};
use spectra_calendar_core::config::{self, Config};
use spectra_calendar_core::{accounts, paths};

use crate::SecretStore;
use crate::login::{self, LoggedIn};

fn keyring() -> Arc<dyn SecretStore> {
    Arc::new(crate::secret::keyring())
}

/// Where a login's account went.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    /// The config declares it: managed there, only the keyring changed.
    Config,
    /// The app had it already: signed in again.
    Again,
    /// Added to the app's accounts.
    Added,
}

/// Keeps a login's account in the app's file.
pub fn keep(dir: &Path, cfg: &Config, done: &LoggedIn) -> std::io::Result<Kept> {
    if cfg.accounts.iter().any(|a| a.name == done.name) {
        return Ok(Kept::Config);
    }
    store::edit(&accounts::file(dir), |s| {
        if s.find(&done.name).is_some() {
            return Kept::Again;
        }
        let mut fields = spectra_accounts::Fields::new();
        fields.insert("url".into(), done.url.clone().into());
        fields.insert("username".into(), done.user.clone().into());
        let _ = s.add(Stored {
            name: done.name.clone(),
            kind: "caldav".into(),
            adopted: false,
            fields,
        });
        Kept::Added
    })
}

pub async fn login(url: &str, name: &str) -> anyhow::Result<()> {
    let dir = paths::state_dir(&paths::env)
        .ok_or_else(|| anyhow::anyhow!("HOME is unset; set XDG_STATE_HOME"))?;
    let src = config::source(&paths::env);
    let cfg = config::load(&src)?;
    let done = login::login(
        &login::post(crate::system_transport()),
        &keyring(),
        &login::xdg_open,
        &login::rt_sleep(),
        url,
        name,
        &mut |s: &str| println!("{s}"),
    )
    .await?;
    println!(
        "\nLogged in as {}. The app password is in your keyring (account \"{}\").",
        done.user, done.name
    );
    match keep(&dir, &cfg, &done)? {
        Kept::Config => println!(
            "\"{}\" is managed by {}; nothing else changed.",
            done.name,
            accounts::managed_by(&src)
        ),
        Kept::Again => println!(
            "\"{}\" was in the calendar app already: signed in again.",
            done.name
        ),
        Kept::Added => println!(
            "Added \"{}\" to the calendar app ({}); the calendar picks it up by itself.",
            done.name,
            accounts::file(&dir).display()
        ),
    }
    Ok(())
}

pub async fn logout(name: &str) -> anyhow::Result<()> {
    if login::logout(&keyring(), name).await? {
        println!(
            "Removed the app password of \"{name}\" from the keyring.\nAlso revoke it in Nextcloud: Settings, Security, Devices & sessions, \"Spectra calendar\", Revoke."
        );
    } else {
        println!("No app password for \"{name}\" in the keyring.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(name: &str) -> LoggedIn {
        LoggedIn {
            name: name.into(),
            user: "me".into(),
            url: "https://c.example/remote.php/dav".into(),
            config: String::new(),
        }
    }

    #[test]
    fn a_login_lands_in_the_app_unless_the_config_has_it() {
        let t = tempfile::tempdir().unwrap();
        let cfg = config::file::parse_calendar_toml(
            "[[accounts]]\nname = \"cloud\"\nurl = \"https://c.example/remote.php/dav\"\n",
        )
        .unwrap();
        assert_eq!(keep(t.path(), &cfg, &done("cloud")).unwrap(), Kept::Config);
        assert!(!accounts::file(t.path()).exists(), "nothing written");
        assert_eq!(keep(t.path(), &cfg, &done("work")).unwrap(), Kept::Added);
        assert_eq!(keep(t.path(), &cfg, &done("work")).unwrap(), Kept::Again);
        let s = store::read(&accounts::file(t.path())).unwrap();
        let w = s.find("work").unwrap();
        assert_eq!(w.fields["url"], "https://c.example/remote.php/dav");
        assert_eq!(w.fields["username"], "me");
        let e = accounts::effective(&cfg, &s, &Default::default());
        assert_eq!(e.accounts.len(), 2);
    }
}

//! Checks of the calendar config: names, addresses, colours and
//! ranges.

use std::collections::BTreeSet;

use anyhow::{anyhow, bail};

use super::widget::{check_follow_monitors, check_place};
use super::{Account, Config, MAX_HEIGHT, MAX_UNDO_SEC, MIN_HEIGHT, PALETTE};

/// `#rrggbb` (any case) or a palette role name.
pub fn valid_color(c: &str) -> bool {
    PALETTE.contains(&c)
        || (c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit()))
}

/// Letters, digits, `.`, `_`, `-`; 1-64. Names go into the keyring and logs.
pub fn valid_name(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// `https://`, or `http://` to this machine only (basic auth in the clear
/// must not cross a network).
pub fn check_url(url: &str) -> Result<(), String> {
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err("must start with https://".into());
    };
    let host = host_of(rest);
    if host.is_empty() {
        return Err("has no host".into());
    }
    match scheme {
        "https" => Ok(()),
        "http" if matches!(host, "127.0.0.1" | "localhost" | "[::1]") => Ok(()),
        "http" => Err("must be https:// (plain http only to localhost)".into()),
        _ => Err("must start with https://".into()),
    }
}

impl Account {
    /// The web calendar to open in a browser: `web_url`, else Nextcloud's
    /// (`<base>/apps/calendar/` when `url` holds `/remote.php/dav` and is
    /// https), else none.
    pub fn web_url(&self) -> Option<String> {
        if let Some(u) = &self.web_url {
            return Some(u.clone());
        }
        let (base, _) = self.url.split_once("/remote.php/dav")?;
        base.starts_with("https://")
            .then(|| format!("{base}/apps/calendar/"))
    }
}

/// A browser link: `https://` with a host.
pub fn check_web_url(url: &str) -> Result<(), String> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Err("must be https://".into());
    };
    if host_of(rest).is_empty() {
        return Err("has no host".into());
    }
    Ok(())
}
/// The host of `host[:port]/path` (IPv6 in brackets kept), without user info.
fn host_of(rest: &str) -> &str {
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    if auth.starts_with('[') {
        return auth.split_inclusive(']').next().unwrap_or(auth);
    }
    auth.split(':').next().unwrap_or(auth)
}

impl Config {
    pub fn validate(&self) -> anyhow::Result<()> {
        self.validate_inner().map_err(|e| anyhow!("calendar: {e}"))
    }

    fn validate_inner(&self) -> anyhow::Result<()> {
        if !(5..=240).contains(&self.refresh_min) {
            bail!("refresh_min must be 5-240, got {}", self.refresh_min);
        }
        if self.undo_sec > MAX_UNDO_SEC {
            bail!("undo_sec must be 0-{MAX_UNDO_SEC}, got {}", self.undo_sec);
        }
        let mut names = BTreeSet::new();
        for a in &self.accounts {
            if !valid_name(&a.name) {
                bail!(
                    "accounts: name {:?} must be 1-64 letters, digits, '.', '_' or '-'",
                    a.name
                );
            }
            if !names.insert(a.name.as_str()) {
                bail!("accounts: name {:?} is used twice", a.name);
            }
            check_url(&a.url).map_err(|e| anyhow!("accounts.{}: url {e}", a.name))?;
            if let Some(w) = &a.web_url {
                check_web_url(w).map_err(|e| anyhow!("accounts.{}: web_url {e}", a.name))?;
            }
            if a.username.as_ref().is_some_and(|u| u.is_empty()) {
                bail!("accounts.{}: username must not be empty", a.name);
            }
            if a.password_file
                .as_ref()
                .is_some_and(|p| p.as_os_str().is_empty())
            {
                bail!("accounts.{}: password_file must not be empty", a.name);
            }
            if a.password_command
                .as_ref()
                .is_some_and(|c| c.trim().is_empty())
            {
                bail!("accounts.{}: password_command must not be empty", a.name);
            }
            for (id, c) in &a.calendars {
                if id.is_empty() {
                    bail!("accounts.{}: calendars: an empty id", a.name);
                }
                if c.name.as_ref().is_some_and(|n| n.trim().is_empty()) {
                    bail!(
                        "accounts.{}: calendars.{id}: name must not be empty",
                        a.name
                    );
                }
                if let Some(col) = &c.color
                    && !valid_color(col)
                {
                    bail!(
                        "accounts.{}: calendars.{id}: color {col:?} must be #rrggbb or one of {}",
                        a.name,
                        PALETTE.join(", ")
                    );
                }
            }
        }
        let m = &self.widget.monitor;
        if m.is_empty() || m == "desc:" {
            bail!("widget.monitor {m:?} must be a role, a port or a desc: spec");
        }
        if let Some(h) = self.widget.height
            && !(MIN_HEIGHT..=MAX_HEIGHT).contains(&h)
        {
            bail!("widget.height {h} must be {MIN_HEIGHT}-{MAX_HEIGHT} (logical px)");
        }
        if let Some(d) = &self.default_calendar {
            let ok = d
                .split_once('/')
                .is_some_and(|(a, c)| !c.is_empty() && self.accounts.iter().any(|x| x.name == a));
            if !ok {
                bail!(
                    "default_calendar {d:?} must be \"<account>/<calendar id>\" with a configured account"
                );
            }
        }
        check_follow_monitors(&self.widget.follow_monitors).map_err(|e| anyhow!(e))?;
        check_place(self.widget.place, self.widget.position).map_err(|e| anyhow!(e))?;
        Ok(())
    }
}

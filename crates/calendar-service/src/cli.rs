//! `spectra-calendar` (090): the service and its command line, the same
//! commands `spectra calendar` had (067; it runs this now). Arguments are
//! read by hand (a handful of words, as `spectra-music`).

mod app;
mod control;
mod format;
mod login;

use anyhow::{Context, bail};
use spectra_calendar_core::paths;

pub use format::{format_list, format_status};

pub const USAGE: &str = "\
spectra-calendar: Spectra's calendar and its service (067, 090)

usage: spectra-calendar <command>
  serve                    run the service (Spectra starts it)
  app [open|toggle|close|quit] [--qs <path>] [--shell-dir <dir>]
                           the calendar window (started when none runs;
                           close hides it, quit ends the app)
  login <url> [--name <n>] log in to a Nextcloud in the browser; stores an
                           app password in the keyring (default name
                           nextcloud) and adds the account to the app
                           (accounts.json; one in the config stays there)
  logout <name>            delete an account's app password from the keyring
  list                     accounts and calendars, with the ids for
                           [calendar.accounts.calendars]
  sync                     sync every account now and wait for it
  status                   how the last syncs went
  show <id> [--account <n>]
                           show a hidden calendar again in the widget and
                           the lock entry
  hide <id> [--account <n>]
                           hide a calendar from the widget and the lock
                           entry (it still syncs)
  quit                     stop the service (held deletes go out first)
  restart                  stop it and start a new one (a rebuilt binary;
                           spectra-org/shell/tools/dev does this)

config: SPECTRA_CALENDAR_CONFIG, else ~/.config/spectra/calendar.toml, else
the [calendar] table of Spectra's ~/.config/spectra/config.toml
";

#[derive(Debug, PartialEq)]
pub enum Cmd {
    Serve,
    /// `app …` (103): the calendar window.
    App(spectra_qsapp::Args),
    Login {
        url: String,
        name: String,
    },
    Logout {
        name: String,
    },
    List,
    Sync,
    Status,
    Show {
        id: String,
        account: Option<String>,
        shown: bool,
    },
    Quit,
    Restart,
    Help,
}

pub fn parse(args: Vec<String>) -> anyhow::Result<Cmd> {
    let mut it = args.into_iter();
    let Some(cmd) = it.next() else {
        return Ok(Cmd::Help);
    };
    let c = match cmd.as_str() {
        "-h" | "--help" | "help" => Cmd::Help,
        "serve" => Cmd::Serve,
        "app" => Cmd::App(spectra_qsapp::Args::parse(it.by_ref())?),
        "login" => {
            let mut url = None;
            let mut name = "nextcloud".to_string();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--name" => name = it.next().context("--name needs a value")?,
                    s if s.starts_with('-') => bail!("login: unknown option {s}"),
                    _ if url.is_none() => url = Some(a),
                    _ => bail!("login: one address only"),
                }
            }
            Cmd::Login {
                url: url.context("login needs the Nextcloud address")?,
                name,
            }
        }
        "logout" => Cmd::Logout {
            name: it.next().context("logout needs the account name")?,
        },
        "list" => Cmd::List,
        "sync" => Cmd::Sync,
        "status" => Cmd::Status,
        "show" | "hide" => {
            let mut id = None;
            let mut account = None;
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--account" => account = Some(it.next().context("--account needs a value")?),
                    s if s.starts_with('-') => bail!("{cmd}: unknown option {s}"),
                    _ if id.is_none() => id = Some(a),
                    _ => bail!("{cmd}: one calendar id only"),
                }
            }
            Cmd::Show {
                id: id.with_context(|| format!("{cmd} needs a calendar id"))?,
                account,
                shown: cmd == "show",
            }
        }
        "quit" => Cmd::Quit,
        "restart" => Cmd::Restart,
        other => bail!("unknown command {other:?}\n\n{USAGE}"),
    };
    if let Some(extra) = it.next() {
        bail!("{cmd}: unexpected {extra:?}");
    }
    Ok(c)
}

/// The service's socket.
pub fn socket() -> anyhow::Result<std::path::PathBuf> {
    paths::socket(&paths::env).context("XDG_RUNTIME_DIR is unset (or set SPECTRA_SOCKET)")
}

pub async fn run(cmd: Cmd) -> anyhow::Result<()> {
    match cmd {
        Cmd::Help => {
            print!("{USAGE}");
            Ok(())
        }
        Cmd::Serve => bail!("serve runs in main"),
        Cmd::App(args) => app::run(args),
        Cmd::Login { url, name } => login::login(&url, &name).await,
        Cmd::Logout { name } => login::logout(&name).await,
        Cmd::List => control::list().await,
        Cmd::Sync => control::sync().await,
        Cmd::Status => control::status().await,
        Cmd::Show { id, account, shown } => control::show(account.as_deref(), &id, shown).await,
        Cmd::Quit => control::quit().await,
        Cmd::Restart => control::restart().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &[&str]) -> anyhow::Result<Cmd> {
        parse(a.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn commands_parse() {
        assert_eq!(p(&[]).unwrap(), Cmd::Help);
        assert_eq!(p(&["serve"]).unwrap(), Cmd::Serve);
        assert_eq!(
            p(&["login", "https://c.example"]).unwrap(),
            Cmd::Login {
                url: "https://c.example".into(),
                name: "nextcloud".into()
            }
        );
        assert_eq!(
            p(&["login", "https://c.example", "--name", "work"]).unwrap(),
            Cmd::Login {
                url: "https://c.example".into(),
                name: "work".into()
            }
        );
        for sub in ["list", "sync", "status", "quit", "restart"] {
            assert!(p(&[sub]).is_ok(), "{sub}");
        }
        assert_eq!(
            p(&["hide", "work"]).unwrap(),
            Cmd::Show {
                id: "work".into(),
                account: None,
                shown: false
            }
        );
        assert_eq!(
            p(&["show", "work", "--account", "cloud"]).unwrap(),
            Cmd::Show {
                id: "work".into(),
                account: Some("cloud".into()),
                shown: true
            }
        );
        assert_eq!(
            p(&["app"]).unwrap(),
            Cmd::App(spectra_qsapp::Args {
                verb: spectra_qsapp::Verb::Open,
                qs: None,
                shell_dir: None
            })
        );
        assert_eq!(
            p(&["app", "toggle", "--qs", "/q", "--shell-dir", "/s"]).unwrap(),
            Cmd::App(spectra_qsapp::Args {
                verb: spectra_qsapp::Verb::Toggle,
                qs: Some("/q".into()),
                shell_dir: Some("/s".into())
            })
        );
        assert!(matches!(
            p(&["app", "quit"]).unwrap(),
            Cmd::App(spectra_qsapp::Args {
                verb: spectra_qsapp::Verb::Quit,
                ..
            })
        ));
        assert!(p(&["app", "dance"]).is_err());
        assert!(p(&["app", "--qs"]).is_err());
        assert!(p(&["show"]).is_err());
        assert!(p(&["logout"]).is_err());
        assert!(p(&["login"]).is_err());
        assert!(p(&["status", "x"]).is_err());
        assert!(p(&["dance"]).is_err());
    }
}

//! Talking to the running service (090): list, status, sync, show, hide,
//! quit. A service that does not answer is started when the calendar is on
//! with an account (as the daemon would); off, the note says why.

use std::time::Duration;

use anyhow::{Context, bail};
use spectra_calendar_core::model::CalendarInfo;
use spectra_calendar_core::protocol::{ClientMsg, ServerMsg};
use spectra_calendar_core::{config, launch, paths};
use spectra_rt::io::NextLine;
use spectra_rt::time::timeout;
use spectra_servicekit::link::Link;

use super::format::{format_list, format_status, off_note};

async fn connect() -> std::io::Result<Link> {
    let sock = super::socket().map_err(std::io::Error::other)?;
    let mut l = Link::connect(&sock).await?;
    l.send(&ClientMsg::Hello {
        client: "cli".into(),
    })
    .await
    .map_err(std::io::Error::other)?;
    Ok(l)
}

/// The next state the service sends.
async fn info(l: &mut Link) -> anyhow::Result<CalendarInfo> {
    l.until(|m| match m {
        ServerMsg::State { calendar } => Some(*calendar),
        _ => None,
    })
    .await
}

/// The running service, else one started now when the calendar is on with
/// an account; `Err(info)`: off (what the config says, for the note).
async fn link() -> anyhow::Result<Result<Link, CalendarInfo>> {
    if let Ok(l) = connect().await {
        return Ok(Ok(l));
    }
    let cfg = config::load(&config::source(&paths::env))?;
    if !cfg.enable || cfg.accounts.is_empty() {
        return Ok(Err(CalendarInfo {
            enable: cfg.enable,
            ..Default::default()
        }));
    }
    let bin = launch::service_binary(&paths::env, launch::own_dir().as_deref());
    let log = paths::state_dir(&paths::env)
        .context("HOME is unset")?
        .join("service.log");
    launch::start_service(&paths::env, &bin, &["serve"], &log)?;
    for _ in 0..50 {
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
        if let Ok(l) = connect().await {
            return Ok(Ok(l));
        }
    }
    bail!("the service did not start (see service.log in the state dir)")
}

/// The state now, from the service or (off) the config.
async fn info_now() -> anyhow::Result<CalendarInfo> {
    match link().await? {
        Ok(mut l) => info(&mut l).await,
        Err(off) => Ok(off),
    }
}

pub async fn list() -> anyhow::Result<()> {
    print!("{}", format_list(&info_now().await?));
    Ok(())
}

pub async fn status() -> anyhow::Result<()> {
    print!("{}", format_status(&info_now().await?));
    Ok(())
}

/// A link with the state it started with; the off note as an error.
async fn on() -> anyhow::Result<(Link, CalendarInfo)> {
    match link().await? {
        Ok(mut l) => {
            let i = info(&mut l).await?;
            Ok((l, i))
        }
        Err(off) => bail!("{}", off_note(&off).unwrap_or("calendar is off")),
    }
}

/// Shows or hides a calendar in every view and the lock entry (CT1) and
/// waits until the service has it.
pub async fn show(account: Option<&str>, id: &str, shown: bool) -> anyhow::Result<()> {
    let (mut l, now) = on().await?;
    let before = targets(&now, account, id)?;
    let word = if shown { "shown" } else { "hidden" };
    let names = |t: &[(String, bool)]| {
        t.iter()
            .map(|(a, _)| format!("{a}/{id}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if before.iter().all(|(_, s)| *s == shown) {
        println!("{}: already {word}", names(&before));
        return Ok(());
    }
    l.send(&ClientMsg::CalendarShow {
        account: account.map(Into::into),
        calendar: id.into(),
        shown,
    })
    .await?;
    let done = timeout(Duration::from_secs(5), async {
        loop {
            let t = targets(&info(&mut l).await?, account, id)?;
            if t.iter().all(|(_, s)| *s == shown) {
                return anyhow::Ok(t);
            }
        }
    })
    .await
    .map_err(|_| anyhow::anyhow!("the service did not take it within 5 s"))??;
    println!("{}: {word}", names(&done));
    Ok(())
}

/// Each account's sync, to tell a finished sync from the state before it.
fn marks(c: &CalendarInfo) -> Vec<(String, Option<u64>, Option<u64>)> {
    c.accounts
        .iter()
        .map(|a| (a.status.clone(), a.last_sync, a.offline_since))
        .collect()
}

/// Asks for a sync now and waits until every account has finished one.
pub async fn sync() -> anyhow::Result<()> {
    let (mut l, before) = on().await?;
    if let Some(n) = off_note(&before) {
        bail!("{n}");
    }
    l.send(&ClientMsg::CalendarSync).await?;
    let start = marks(&before);
    let done = timeout(Duration::from_secs(120), async {
        let mut seen_syncing = false;
        loop {
            let c = info(&mut l).await?;
            seen_syncing |= c.accounts.iter().any(|a| a.status == "syncing");
            let busy = c.accounts.iter().any(|a| a.status == "syncing");
            if !busy && (seen_syncing || marks(&c) != start) {
                return anyhow::Ok(c);
            }
        }
    })
    .await
    .map_err(|_| anyhow::anyhow!("the sync did not finish within 2 minutes"))??;
    print!("{}", format_status(&done));
    Ok(())
}

/// Stops the service (held deletes go out first); waits for its `bye`.
pub async fn quit() -> anyhow::Result<()> {
    let Ok(mut l) = connect().await else {
        println!("no service runs");
        return Ok(());
    };
    l.send(&ClientMsg::Quit).await?;
    let wait = async {
        while let Ok(Some(line)) = l.lines.next_line().await {
            if matches!(serde_json::from_str(&line), Ok(ServerMsg::Bye)) {
                break;
            }
        }
    };
    let _ = timeout(Duration::from_secs(8), wait).await;
    Ok(())
}

/// Stops the running service (held deletes go out first), waits until it
/// is gone and starts a new one when the calendar is on with an account
/// (spectra-org/shell/tools/dev after a rebuild, 2026-11-22). Clients reconnect by
/// themselves; a `bye` they got holds only until this one answers.
pub async fn restart() -> anyhow::Result<()> {
    if connect().await.is_ok() {
        quit().await?;
        // A stopping service still accepts (and closes) for a moment.
        let gone = async {
            while connect().await.is_ok() {
                spectra_rt::time::sleep(Duration::from_millis(50)).await;
            }
        };
        if timeout(Duration::from_secs(8), gone).await.is_err() {
            bail!("the old service did not stop");
        }
    }
    match link().await? {
        Ok(_) => println!("calendar service restarted"),
        Err(off) => println!(
            "stopped; not started again: {}",
            off_note(&off).unwrap_or("calendar is off")
        ),
    }
    Ok(())
}

/// The accounts whose enabled calendar `id` matches, each with whether it is
/// shown now.
fn targets(
    c: &CalendarInfo,
    account: Option<&str>,
    id: &str,
) -> anyhow::Result<Vec<(String, bool)>> {
    if let Some(n) = off_note(c) {
        anyhow::bail!("{n}");
    }
    let mut off = false;
    let mut out = Vec::new();
    for a in c
        .accounts
        .iter()
        .filter(|a| account.is_none_or(|n| n == a.name))
    {
        for x in a.calendars.iter().filter(|x| x.id == id) {
            if x.enable {
                out.push((a.name.clone(), x.shown));
            } else {
                off = true;
            }
        }
    }
    if out.is_empty() {
        if off {
            anyhow::bail!("calendar {id:?} is switched off in the config (enable = false)");
        }
        anyhow::bail!("no calendar {id:?}; the ids are in `spectra calendar list`");
    }
    Ok(out)
}

#[cfg(test)]
mod show_tests {
    use spectra_calendar_core::model::{CalendarAccountInfo, CalendarCalInfo, CalendarInfo};

    use super::*;

    fn cal(id: &str, enable: bool, shown: bool) -> CalendarCalInfo {
        CalendarCalInfo {
            id: id.into(),
            name: id.into(),
            color: "blue".into(),
            enable,
            shown,
            writable: true,
            shared: None,
        }
    }

    fn acct(name: &str, cals: Vec<CalendarCalInfo>) -> CalendarAccountInfo {
        CalendarAccountInfo {
            name: name.into(),
            status: "ok".into(),
            error: None,
            offline_since: None,
            last_sync: Some(1),
            web_url: None,
            calendars: cals,
            ..Default::default()
        }
    }

    fn info() -> CalendarInfo {
        CalendarInfo {
            enable: true,
            accounts: vec![
                acct(
                    "cloud",
                    vec![cal("work", true, false), cal("old", false, false)],
                ),
                acct("other", vec![cal("work", true, true)]),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn targets_match_enabled_calendars() {
        let c = info();
        assert_eq!(
            targets(&c, None, "work").unwrap(),
            vec![("cloud".to_string(), false), ("other".to_string(), true)]
        );
        assert_eq!(
            targets(&c, Some("other"), "work").unwrap(),
            vec![("other".to_string(), true)]
        );
        let e = targets(&c, None, "old").unwrap_err().to_string();
        assert!(e.contains("switched off in the config"), "{e}");
        let e = targets(&c, None, "nope").unwrap_err().to_string();
        assert!(e.contains("spectra calendar list"), "{e}");
        assert!(targets(&CalendarInfo::default(), None, "work").is_err());
    }

    #[test]
    fn list_marks_hidden() {
        let out = format_list(&info());
        assert!(out.contains("work  blue  work  (hidden)"), "{out}");
        assert!(out.contains("old   blue  old  (off)"), "{out}");
    }
}

//! The calendar service (090): `spectra-calendar serve`. One per socket; it
//! runs the calendar loop (`run`, 067) on its own bus and answers clients
//! (`clients`). Config: calendar.toml or Spectra's `[calendar]`, watched; a
//! valid change sends held deletes, then restarts the loop (the host's
//! privacy is kept). Stops on `quit`, SIGTERM/SIGINT (held deletes go out
//! first, up to `FLUSH_WAIT`), or once no client was connected for `IDLE`
//! with nothing held.

mod ask;
mod clients;
mod feed;

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use spectra_accounts::{shared, store};
use spectra_calendar_core::accounts as core_accounts;
use spectra_calendar_core::config::{self, Config, Source};
use spectra_calendar_core::protocol::{self, ServerMsg};
use spectra_rt::sync::{mpsc, watch as wch};
use spectra_rt::time::Instant;

use crate::accounts;
use crate::hub::{Bus, Event};
use clients::Control;
use feed::feed;

const IDLE: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_millis(500);

/// The socket, ours; `None`: another service has it (or holds its lock for 3 s).
pub async fn claim(
    sock: &std::path::Path,
) -> std::io::Result<Option<spectra_servicekit::socket::Bound>> {
    spectra_servicekit::socket::claim(sock, Duration::from_secs(3)).await
}
/// How long held deletes may take to go out when stopping or reloading.
pub const FLUSH_WAIT: Duration = Duration::from_secs(5);

pub struct Opts {
    pub socket: PathBuf,
    /// A fresh set of deps per loop run.
    pub deps: Box<dyn Fn() -> crate::Deps + Send>,
    /// Where the config is now (looked at every tick).
    pub source: Box<dyn Fn() -> Source + Send>,
    /// The state dir (cache, hidden calendars, held deletes).
    pub dir: PathBuf,
    pub shutdown: Pin<Box<dyn Future<Output = ()>>>,
}

fn load(src: &Source) -> Option<Config> {
    match config::load(src) {
        // 106 fix: the service is the installed app; a config that does not
        // set `enable` means on (a fresh install opens Add account).
        Ok(mut c) => {
            if !c.enable_set {
                c.enable = true;
            }
            Some(c)
        }
        Err(e) => {
            eprintln!("calendar: config: {e:#}");
            None
        }
    }
}

/// With something held, asks the loop to send it now and waits for
/// `FlushHold(false)`, `FLUSH_WAIT` at most.
async fn flush(bus: &Bus, hold: &wch::Receiver<bool>) {
    if !*hold.borrow() {
        return;
    }
    let mut h = hold.clone();
    bus.publish(Event::Flush);
    let done = async {
        while *h.borrow_and_update() {
            if h.changed().await.is_err() {
                return;
            }
        }
    };
    if spectra_rt::time::timeout(FLUSH_WAIT, done).await.is_err() {
        eprintln!("calendar: held deletes not confirmed; they go out at the next start");
    }
}

fn start(bus: &Bus, cfg: &Config, o: &Opts, sharing: bool) -> spectra_rt::JoinHandle<()> {
    // `run` subscribes when called, so the host's privacy below reaches it.
    let fut = crate::run(bus.clone(), cfg.clone(), (o.deps)(), o.dir.clone());
    bus.publish(Event::Sharing(sharing));
    spectra_rt::spawn(async move {
        if let Err(e) = fut.await {
            eprintln!("calendar: {e:#}");
        }
    })
}

pub async fn serve(mut o: Opts) -> anyhow::Result<()> {
    let Some(bound) = claim(&o.socket).await? else {
        eprintln!("calendar: one is already running ({})", o.socket.display());
        return Ok(());
    };
    eprintln!(
        "calendar: service {} on {}",
        std::process::id(),
        o.socket.display()
    );
    let bus = Bus::new();
    let (info, events, hold) = feed(&bus);
    let (bye_tx, bye) = wch::channel(false);
    let (control, mut from) = mpsc::unbounded_channel();
    let mut src = (o.source)();
    let loaded = load(&src);
    // 106: the config's accounts move into the app once (a config that loaded).
    if let Some(c) = &loaded {
        accounts::adopt_at_start(&o.dir, c, &src);
        // No account at all: the shared Nextcloud account, if signed in.
        accounts::use_shared_if_none(&o.dir, c);
    }
    // Only a config that loaded tells whether it has accounts.
    let mut cfg_ok = loaded.is_some();
    let mut raw = loaded.unwrap_or_default();
    let acc_file = core_accounts::file(&o.dir);
    let mut acc_watch = store::Watch::new(&acc_file);
    // The shared accounts (a sign-in in another app, signed out everywhere).
    let shared_file = core_accounts::shared_file(&o.dir);
    let mut shared_watch = shared::Watch::new(&shared_file);
    let effective = |raw: &Config| {
        core_accounts::effective(
            raw,
            &store::load(&acc_file, "calendar"),
            &shared::load(&shared_file, "calendar"),
        )
    };
    let mut cfg = effective(&raw);
    let accts = {
        let d = (o.deps)();
        let changed = control.clone();
        accounts::spawn(
            accounts::Ctx {
                dir: o.dir.clone(),
                transport: d.transport,
                secrets: d.secrets,
                sleep: crate::login::rt_sleep(),
                bus: bus.clone(),
                changed: Box::new(move || {
                    let _ = changed.send(Control::Accounts);
                }),
            },
            raw.clone(),
            core_accounts::managed_by(&src),
        )
    };
    // Which build this is (108): clients replace another install.
    let me = spectra_calendar_core::launch::Build::running();
    let ctx = Arc::new(clients::Ctx {
        bus: bus.clone(),
        info,
        events,
        bye,
        control,
        accounts: accts.clone(),
        hello: protocol::line(&ServerMsg::Hello {
            version: protocol::VERSION,
            pid: std::process::id(),
            build: me.id,
            exe: me.exe,
        }),
        clients: Default::default(),
        closing: Default::default(),
    });
    let server = spectra_rt::spawn(clients::serve(bound.listener.clone(), ctx.clone()));
    let mut watch = spectra_servicekit::watch::Watch::new(src.clone(), None);
    // The last host's word; kept when it goes (a crash while sharing stays hidden).
    let mut sharing = false;
    let mut worker = start(&bus, &cfg, &o, sharing);
    let mut alone_since: Option<Instant> = None;
    let mut quit = false;
    loop {
        spectra_rt::select! {
            m = from.recv() => match m {
                Some(Control::Host(s)) => {
                    sharing = s;
                    bus.publish(Event::Sharing(s));
                }
                Some(Control::Quit) => {
                    eprintln!("calendar: quit");
                    quit = true;
                    break;
                }
                // The accounts side wrote accounts.json: the new accounts now.
                Some(Control::Accounts) => {
                    acc_watch.mark();
                    shared_watch.mark();
                    cfg = effective(&raw);
                    flush(&bus, &hold).await;
                    worker.abort();
                    worker = start(&bus, &cfg, &o, sharing);
                }
                None => break,
            },
            () = spectra_rt::time::sleep(TICK) => {
                let reloaded = match watch.tick((o.source)()) {
                    Some(new) => load(&new).map(|c| (new, c)),
                    None => None,
                };
                let mut restart = false;
                if let Some((new, c)) = reloaded {
                    src = new;
                    raw = c;
                    cfg_ok = true;
                    restart = true;
                    eprintln!("calendar: config reloaded ({})", src.path().map_or("defaults".into(), |p| p.display().to_string()));
                }
                // Another process wrote it (the CLI's login), or the config changed.
                if acc_watch.changed() {
                    restart = true;
                    eprintln!("calendar: accounts changed");
                }
                // Another app signed the shared account in or out.
                if shared_watch.changed() {
                    restart = true;
                    eprintln!("calendar: shared accounts changed");
                    if cfg_ok && accounts::use_shared_if_none(&o.dir, &raw).is_some() {
                        acc_watch.mark();
                    }
                }
                if restart {
                    cfg = effective(&raw);
                    accts.send(accounts::Msg::Reload { cfg: raw.clone(), managed_by: core_accounts::managed_by(&src) });
                    flush(&bus, &hold).await;
                    worker.abort();
                    worker = start(&bus, &cfg, &o, sharing);
                }
                let alone = ctx.clients.load(Ordering::Relaxed) == 0 && !*hold.borrow();
                match (alone, alone_since) {
                    (false, _) => alone_since = None,
                    (true, None) => alone_since = Some(Instant::now()),
                    (true, Some(t)) if t.elapsed() >= IDLE => {
                        eprintln!("calendar: no client; stopping");
                        break;
                    }
                    _ => {}
                }
            },
            () = &mut o.shutdown => {
                eprintln!("calendar: stopping");
                break;
            },
        }
    }
    // Clients from now on are turned away (they start a new service).
    ctx.closing.store(true, Ordering::Relaxed);
    flush(&bus, &hold).await;
    // Only a quit on purpose: clients then leave it stopped.
    bye_tx.send_replace(quit);
    worker.abort();
    // The last lines (`bye`) go out before the connections close.
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    server.abort();
    drop(bound);
    Ok(())
}

#[cfg(test)]
mod tests;

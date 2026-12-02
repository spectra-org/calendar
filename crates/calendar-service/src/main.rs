//! `spectra-calendar` (090): see `cli::USAGE`.

use std::sync::Arc;

use spectra_calendar::cli::{self, Cmd};
use spectra_calendar::{secret, service, system_clock, system_transport};
use spectra_calendar_core::{config, paths};

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = cli::parse(args).and_then(|cmd| {
        spectra_rt::block_on(async move {
            match cmd {
                Cmd::Serve => serve().await,
                other => cli::run(other).await,
            }
        })
    });
    match r {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("spectra-calendar: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn serve() -> anyhow::Result<()> {
    let secrets: Arc<dyn spectra_calendar::SecretStore> = Arc::new(secret::keyring());
    let dir = paths::state_dir(&paths::env)
        .ok_or_else(|| anyhow::anyhow!("HOME is unset; set XDG_STATE_HOME"))?;
    service::serve(service::Opts {
        socket: cli::socket()?,
        deps: Box::new(move || spectra_calendar::Deps {
            transport: system_transport(),
            secrets: secrets.clone(),
            clock: system_clock(),
        }),
        source: Box::new(|| config::source(&paths::env)),
        dir,
        shutdown: spectra_servicekit::signal::shutdown()?,
    })
    .await
}

//! `spectra-calendar app` (103): the calendar window is its own Quickshell
//! process, `qs -p <app dir>/calendar-app.qml` (shell in the
//! repo, share/spectra-calendar/shell in the package), asked over IPC
//! target `calendarapp` or started detached; the work is the kit's
//! (spectra-qsapp, as music). The app gets `SPECTRA_CALENDAR` (this binary)
//! to start the service when none answers.

use anyhow::Context;
use spectra_calendar_core::paths;

pub const SPEC: spectra_qsapp::Spec = spectra_qsapp::Spec {
    name: "calendar app",
    entry: "calendar-app.qml",
    target: "calendarapp",
    shell_id: "spectra-calendar",
    shell_dir_env: "SPECTRA_CALENDAR_SHELL_DIR",
    beside: &["../share/spectra-calendar/shell", "../../shell"],
    fallback: "shell",
    service_env: "SPECTRA_CALENDAR",
};

/// Runs `app …`; the app's output goes to `calendar/app.log` in the state dir.
pub fn run(args: spectra_qsapp::Args) -> anyhow::Result<()> {
    let log = paths::state_dir(&paths::env)
        .context("HOME is unset; set XDG_STATE_HOME")?
        .join("app.log");
    spectra_qsapp::command(&SPEC, args, &log)
}

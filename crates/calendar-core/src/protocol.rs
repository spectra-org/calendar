//! The service protocol: line JSON over the service's Unix socket
//! (`paths::socket`), every message an object with a `type`. The calendar
//! messages keep the shapes Spectra's daemon answered; see
//! docs/protocol.md, "Calendar service".

use serde::{Deserialize, Serialize};

use crate::model::{
    CalendarAccountForm, CalendarEventInput, CalendarFound, CalendarInfo, CalendarParsed,
    CalendarRange, CalendarWriteResult,
};

/// Bumped on any change a peer of another version could misread.
pub const VERSION: u32 = 1;

/// Client → service.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    /// Optional; `client` names it in the log ("shell", "spectra", "cli").
    Hello {
        #[serde(default)]
        client: String,
    },
    /// From a host (the Spectra daemon): a screen is shared (sharing mode
    /// or the share hold), so `[calendar.modes] sharing` applies. Kept
    /// until a host says otherwise.
    Host { sharing: bool },
    /// Events for `from`..`to` (local `YYYY-MM-DD`, `to` exclusive); the
    /// reply is `calendar`, and again whenever that range changes.
    Calendar { from: String, to: String },
    /// Sync every account now.
    CalendarSync,
    /// Show or hide a calendar everywhere; `account`: only that account's.
    CalendarShow {
        #[serde(default)]
        account: Option<String>,
        calendar: String,
        shown: bool,
    },
    /// A new event; reply `calendar_write`.
    CalendarCreate {
        req: String,
        account: String,
        calendar: String,
        event: CalendarEventInput,
    },
    /// Change the instance `id`; `force`: overwrite a newer version.
    CalendarUpdate {
        req: String,
        id: String,
        event: CalendarEventInput,
        #[serde(default)]
        force: bool,
    },
    /// Delete the event of instance `id`, held for `undo_sec`.
    CalendarDelete {
        req: String,
        id: String,
        #[serde(default)]
        series: bool,
    },
    /// Cancel the held delete sent with this `req`.
    CalendarUndo { req: String },
    /// Read quick-add text into fields; reply `calendar_parsed`.
    CalendarParse { req: String, text: String },
    /// Search the events: every whitespace-separated term in the
    /// title, location or notes (any case); reply `calendar_found`, to the
    /// asker only. `limit`: default 200, at most 500.
    CalendarSearch {
        req: String,
        text: String,
        #[serde(default)]
        limit: Option<usize>,
    },
    /// Stop the service (held deletes go out first).
    Quit,
    /// The accounts page (each answered `calendar_done`, to the asker
    /// only; what they start shows in `state.calendar.signin` / `check`).
    /// Add an account: its sign-in starts (Nextcloud: Login Flow v2 in the
    /// browser; CalDAV: the password checked), then it is kept.
    AccountAdd {
        #[serde(default)]
        req: String,
        form: CalendarAccountForm,
    },
    /// Test a form's server (nothing saved), or an account's.
    AccountTest {
        #[serde(default)]
        req: String,
        #[serde(default)]
        account: Option<String>,
        #[serde(default)]
        form: Option<CalendarAccountForm>,
    },
    /// Sign an account in (again): "Sign in needed", "Sign in again".
    AccountLogin {
        #[serde(default)]
        req: String,
        account: String,
        #[serde(default)]
        form: Option<CalendarAccountForm>,
    },
    /// An answer to the running sign-in: a pasted `address`, a `code`, a
    /// `secret` for `field`.
    AccountAnswer {
        #[serde(default)]
        req: String,
        #[serde(default)]
        address: Option<String>,
        #[serde(default)]
        code: Option<String>,
        #[serde(default)]
        field: Option<String>,
        #[serde(default)]
        secret: Option<String>,
    },
    AccountCancel {
        #[serde(default)]
        req: String,
    },
    /// Removes its password from the keyring ("Sign out").
    AccountLogout {
        #[serde(default)]
        req: String,
        account: String,
    },
    /// Removes an account added in the app (and its password); a config
    /// one: `in_config`.
    AccountRemove {
        #[serde(default)]
        req: String,
        account: String,
    },
}

/// Service → client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    /// First on every connection. `build`: which executable runs it.
    Hello {
        version: u32,
        pid: u32,
        #[serde(default)]
        build: String,
        /// The real executable: another install (store path, dev
        /// checkout) differs; see `spectra_build`.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        exe: String,
    },
    /// The whole calendar state (never events), on connect and on change.
    State { calendar: Box<CalendarInfo> },
    /// The events of the client's range, then pushes when it changes.
    Calendar(CalendarRange),
    /// The answer to a write, to the asker only.
    CalendarWrite(CalendarWriteResult),
    /// The answer to `calendar_parse`, to the asker only.
    CalendarParsed(CalendarParsed),
    /// The answer to `calendar_search`, to the asker only.
    CalendarFound(CalendarFound),
    /// The answer to an `account_*` request: started or done (`ok`),
    /// else why not (`error`: a kind).
    CalendarDone {
        req: String,
        ok: bool,
        #[serde(default)]
        error: Option<String>,
    },
    /// A request the service could not take (`calendar: …`).
    Error { message: String },
    /// The service stops because someone asked: clients don't start it
    /// again on their own.
    Bye,
}

pub fn line<T: Serialize>(m: &T) -> String {
    let mut s = serde_json::to_string(m).unwrap_or_default();
    s.push('\n');
    s
}

#[cfg(test)]
mod tests;

//! Events and what clients ask of them.

use serde::{Deserialize, Serialize};

/// One instance of an event, repeating ones expanded. Local times:
/// `start`/`end` are RFC 3339 with offset, or `YYYY-MM-DD` when `all_day`
/// (`end` exclusive). Busy (sharing) instances have no text and no `color`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: String,
    pub account: String,
    pub calendar: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub title: String,
    pub location: String,
    pub notes: String,
    pub recurring: bool,
    pub color: String,
    /// Unix seconds of `start` and `end` (all-day: local midnight), for
    /// cutting ranges; not sent.
    #[serde(skip)]
    pub start_ts: i64,
    #[serde(skip)]
    pub end_ts: i64,
    /// The shell may change and delete it: `edit` on, its calendar
    /// writable, not repeating, no privacy in force.
    #[serde(default)]
    pub editable: bool,
    /// The resource it comes from (absolute URL) and its UID; not sent.
    #[serde(skip)]
    pub href: String,
    #[serde(skip)]
    pub uid: String,
}

/// An event as a client sends it to create or change one. Times as
/// in `CalendarEvent`; `repeat` (`none`, `daily`, `weekly`, `monthly`,
/// `yearly`) only for new events; `account`/`calendar` on an update move it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEventInput {
    pub title: String,
    pub start: String,
    pub end: String,
    #[serde(default)]
    pub all_day: bool,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub repeat: Option<String>,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub calendar: Option<String>,
}

/// What a client asks of the calendar module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalendarOp {
    Create {
        account: String,
        calendar: String,
        event: CalendarEventInput,
    },
    Update {
        id: String,
        event: CalendarEventInput,
        force: bool,
    },
    Delete {
        id: String,
        series: bool,
    },
    /// Cancels the held delete sent with the same `req`.
    Undo,
    Parse {
        text: String,
    },
}

/// The answer to a write. `error`: `conflict`, `read_only`,
/// `recurring`, `not_found`, `offline`, `auth`, `server`, `bad_request`,
/// `disabled` or `private`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarWriteResult {
    pub req: String,
    pub ok: bool,
    pub error: Option<String>,
    /// The new or changed instance's id.
    pub id: Option<String>,
    /// A held delete: unix seconds until which `calendar_undo` cancels it.
    pub undo_until: Option<u64>,
}

/// Quick-add text read into fields. `calendar` `None`: the default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarParsed {
    pub req: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub location: String,
    pub account: Option<String>,
    pub calendar: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalendarReply {
    Write(CalendarWriteResult),
    Parsed(CalendarParsed),
}

/// Every known instance, already filtered for privacy, sorted by
/// start. The server cuts each client's range out of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalendarEvents {
    pub events: Vec<CalendarEvent>,
    /// Sharing with `hidden`: no events at all.
    pub hidden: bool,
}

/// The reply to a `calendar_search`: the matching instances, sorted
/// by start. `hidden`: sharing is on (busy or hidden), so no events at all
/// (never text while sharing). `more`: cut at the limit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarFound {
    pub req: String,
    pub text: String,
    pub hidden: bool,
    pub more: bool,
    pub events: Vec<CalendarEvent>,
}

/// The reply to a `calendar` request: the instances overlapping
/// `from`..`to` (local dates, `to` exclusive).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarRange {
    pub from: String,
    pub to: String,
    pub hidden: bool,
    pub events: Vec<CalendarEvent>,
}

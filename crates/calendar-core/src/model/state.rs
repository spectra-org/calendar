//! What the calendar's clients see: the configuration, accounts and the
//! privacy in force (`state.calendar`).

use serde::{Deserialize, Serialize};

/// Calendar widget configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarWidgetInfo {
    pub enable: bool,
    pub monitor: String,
    pub monitors: Vec<String>,
    pub position: String,
    /// `s` (agenda), `m` (month) or `l` (month and day list).
    pub size: String,
    /// `auto` (by size), `month`, `week`, `agenda`|`year`, `sidebar`, `decorations` `auto`|`app`|`system`|`none`. or `days`.
    pub view: String,
    /// `quiet`, `bold` or `balanced`.
    pub look: String,
    pub expand: bool,
    pub follow: String,
    pub follow_monitors: Vec<String>,
    pub follow_targets: Vec<String>,
    /// `float` or `dock`.
    pub place: String,
    /// `panel` or `card`.
    pub dock: String,
    /// The card height in logical px; `None`: by size.
    pub height: Option<u32>,
    /// How calendars are shown and hidden: `sheet` (default) or `chips`.
    #[serde(default = "default_toggles")]
    pub toggles: String,
    /// The month view: `split`, `bars` or `heat`.
    #[serde(default = "default_month")]
    pub month: String,
    /// Where the share mark sits: `end`, `marker` or `off`.
    #[serde(default = "default_shared_mark")]
    pub shared_mark: String,
}

impl Default for CalendarWidgetInfo {
    fn default() -> Self {
        CalendarWidgetInfo {
            enable: true,
            monitor: "main".into(),
            monitors: Vec::new(),
            position: "top-left".into(),
            size: "m".into(),
            view: "agenda".into(),
            look: "quiet".into(),
            expand: true,
            follow: "covered".into(),
            follow_monitors: Vec::new(),
            follow_targets: Vec::new(),
            place: "float".into(),
            dock: "panel".into(),
            height: None,
            toggles: default_toggles(),
            month: default_month(),
            shared_mark: default_shared_mark(),
        }
    }
}

/// The lock screen entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarLockInfo {
    /// `line+count`, `line`, `two` or `count`.
    pub look: String,
    /// `hidden` or `text`.
    pub empty: String,
}

impl Default for CalendarLockInfo {
    fn default() -> Self {
        CalendarLockInfo {
            look: "line+count".into(),
            empty: "hidden".into(),
        }
    }
}

/// One calendar of an account. `id` is the key for
/// `[calendar.accounts.calendars]`; `color` is `#rrggbb` or a palette role.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarCalInfo {
    pub id: String,
    pub name: String,
    pub color: String,
    pub enable: bool,
    /// Shown in the views: `enable` and not hidden by the user.
    #[serde(default = "default_shown")]
    pub shown: bool,
    /// The user may write to it (DAV `current-user-privilege-set` has
    /// `write`, `write-content` or `all`; `true` when the server doesn't
    /// say).
    #[serde(default = "default_shown")]
    pub writable: bool,
    /// Shared with other people; `None`: not shared, or a privacy is
    /// in force.
    #[serde(default)]
    pub shared: Option<CalendarShared>,
}

/// How a calendar is shared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarShared {
    /// `you` (you own it; others have access or a public link) or `other`
    /// (someone else owns it and shares it with you).
    pub by: String,
    /// The owner's display name (`other`), when the server gives one.
    pub owner: Option<String>,
    /// How many people it is shared with (`you`), when the server says.
    pub with: Option<u32>,
}

fn default_toggles() -> String {
    "sheet".into()
}

fn default_month() -> String {
    "split".into()
}

fn default_shared_mark() -> String {
    "end".into()
}

fn default_shown() -> bool {
    true
}

/// An account and how its syncs go. `status`: `never` (no sync yet),
/// `syncing`, `ok`, `offline` (unreachable; the cache is shown) or `error`
/// (`error` names the kind; never a secret or server text).
///
/// The accounts page's fields (the accounts kit's view): `kind`
/// (`nextcloud` or `caldav`), the server's `url` and `host`, `source`
/// (`config`: managed by `managed_by`, its `locked` fields read-only;
/// `app`), `adopted` (moved from the config once), `login` (`ok`,
/// `needed`: "Sign in needed", `expired`) and `auth` (`device`: Nextcloud's
/// login flow, `password`, `file`: a password file or command). `url` and
/// `host` are empty while a privacy is in force.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarAccountInfo {
    pub name: String,
    pub status: String,
    pub error: Option<String>,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub locked: Vec<String>,
    #[serde(default)]
    pub managed_by: String,
    #[serde(default)]
    pub adopted: bool,
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub auth: String,
    /// The shared account it uses (`<state>/spectra/accounts.json`); empty:
    /// its own login.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shared: String,
    /// Unix seconds of the first failed sync in a row, while failing.
    pub offline_since: Option<u64>,
    /// Unix seconds of the last sync that worked.
    pub last_sync: Option<u64>,
    pub calendars: Vec<CalendarCalInfo>,
    /// The account's web calendar to open in a browser (`web_url`, or
    /// Nextcloud's by default), else `None`.
    #[serde(default)]
    pub web_url: Option<String>,
}

/// Calendar configuration, accounts and the privacy in force.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarInfo {
    pub enable: bool,
    /// `monday` or `sunday`.
    pub week_start: String,
    /// `24h` or `12h`.
    pub time_format: String,
    pub widget: CalendarWidgetInfo,
    pub lock: CalendarLockInfo,
    /// `[calendar.modes] sharing`: `busy`, `hidden` or `shown`.
    pub sharing: String,
    /// What the daemon applies now: `none`, `busy` (events without text or
    /// colour) or `hidden` (no events).
    pub private: String,
    pub accounts: Vec<CalendarAccountInfo>,
    /// The local dates events are known for, `to` exclusive (empty while off).
    pub from: String,
    pub to: String,
    /// `[calendar] edit`: the shell may add, change and delete.
    #[serde(default = "default_shown")]
    pub edit: bool,
    /// `[calendar] undo_sec`: how long a delete is held.
    #[serde(default = "default_undo_sec")]
    pub undo_sec: u32,
    /// Where new events go: `[calendar] default_calendar`, else the first
    /// writable shown calendar, else `None`.
    #[serde(default)]
    pub default: Option<CalendarRef>,
    /// `[calendar.window]`: the calendar window.
    #[serde(default)]
    pub app: CalendarAppInfo,
    /// The sign-in the service runs, shown by the accounts page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signin: Option<super::CalendarSignIn>,
    /// The last connection test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<super::CalendarCheck>,
}

impl CalendarInfo {
    /// What a host (Spectra's daemon) keeps: no server addresses, no
    /// sign-in or test; the accounts page talks to the service itself.
    pub fn for_host(mut self) -> Self {
        for a in &mut self.accounts {
            a.url.clear();
            a.host.clear();
            a.shared.clear();
        }
        self.signin = None;
        self.check = None;
        self
    }
}

/// The calendar window's settings: `window` `float`|`tile`|`rules`,
/// `close` `hide`|`quit`, `view` (the first one) `week`|`day`|`month`|
/// `agenda`|`year`, `sidebar`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarAppInfo {
    pub window: String,
    pub close: String,
    pub view: String,
    pub sidebar: bool,
    pub decorations: String,
}

impl Default for CalendarAppInfo {
    fn default() -> Self {
        CalendarAppInfo {
            window: "float".into(),
            close: "hide".into(),
            view: "week".into(),
            sidebar: true,
            decorations: "auto".into(),
        }
    }
}

fn default_undo_sec() -> u32 {
    6
}

/// An account's calendar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarRef {
    pub account: String,
    pub calendar: String,
}

impl Default for CalendarInfo {
    fn default() -> Self {
        CalendarInfo {
            enable: false,
            week_start: "monday".into(),
            time_format: "24h".into(),
            widget: CalendarWidgetInfo::default(),
            lock: CalendarLockInfo::default(),
            sharing: "busy".into(),
            private: "none".into(),
            accounts: Vec::new(),
            from: String::new(),
            to: String::new(),
            edit: true,
            undo_sec: default_undo_sec(),
            default: None,
            app: CalendarAppInfo::default(),
            signin: None,
            check: None,
        }
    }
}

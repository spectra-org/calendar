//! The calendar config: calendar.toml's keys, or the `[calendar]` table of
//! Spectra's config.toml (`file` says which).

pub mod file;
pub mod info;
mod validate;
pub mod widget;

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub use file::{Source, load, source};
pub use validate::{check_url, check_web_url, valid_color, valid_name};
pub use widget::{DockLook, Follow, Place, Position};

/// Palette roles a calendar colour may name; the shell maps them.
pub const PALETTE: [&str; 9] = [
    "blue", "mauve", "green", "peach", "teal", "pink", "yellow", "sky", "red",
];

macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($v:ident => $s:literal),+ $(,)? } default $d:ident) => {
        $(#[$m])*
        #[derive(Deserialize, serde::Serialize, schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $(
                #[serde(rename = $s)]
                $v,
            )+
        }
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s,)+ }
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::$d
            }
        }
    };
}

str_enum!(
    /// The account type; only CalDAV so far.
    Kind { Caldav => "caldav" } default Caldav
);
str_enum!(
    /// The first day of the week in month and week views.
    WeekStart { Monday => "monday", Sunday => "sunday" } default Monday
);
str_enum!(
    /// How times are shown: 24-hour or 12-hour (am/pm).
    TimeFormat { H24 => "24h", H12 => "12h" } default H24
);
str_enum!(
    /// The widget's size: S 340x520, M 540x540, L 960x600 (month and
    /// day list; never expands).
    Size { S => "s", M => "m", L => "l" } default M
);
str_enum!(
    /// The widget's starting view (`auto` is agenda too);
    /// `days` is a week strip with today's list, only reachable here.
    View { Auto => "auto", Month => "month", Week => "week", Agenda => "agenda", Days => "days" } default Agenda
);
str_enum!(
    /// The month view: `split` (a compact month over the selected day's
    /// list), `bars` (title bars) or `heat` (days tinted by load).
    Month { Split => "split", Bars => "bars", Heat => "heat" } default Split
);
str_enum!(
    /// The widget's detail look: quiet (dots, stripe rows), bold (filled
    /// bars) or balanced.
    Look { Quiet => "quiet", Bold => "bold", Balanced => "balanced" } default Quiet
);
str_enum!(
    /// What a screen share shows.
    Privacy { Busy => "busy", Hidden => "hidden", Shown => "shown" } default Busy
);
str_enum!(
    /// How calendars are shown and hidden in the widget: a sheet behind a
    /// header button or legend chips.
    Toggles { Sheet => "sheet", Chips => "chips" } default Sheet
);
str_enum!(
    /// Where the share mark sits: at the row's end, in place of the
    /// calendar's colour marker, or none.
    SharedMark { End => "end", Marker => "marker", Off => "off" } default End
);
pub mod window;
pub use window::WindowConfig;

str_enum!(
    /// The lock screen entry: the next event and "+N", the next event
    /// alone, the next two or "N more today".
    LockLook { LineCount => "line+count", Line => "line", Two => "two", Count => "count" } default LineCount
);
str_enum!(
    /// With nothing left today, the lock entry is left out or says
    /// "Nothing more today".
    LockEmpty { Hidden => "hidden", Text => "text" } default Hidden
);

/// One calendar of an account, by its id (`[calendar.accounts.calendars]`).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CalendarOverride {
    /// false: the calendar is not used at all.
    pub enable: bool,
    /// Shown instead of the server's name.
    pub name: Option<String>,
    /// A palette role (blue, mauve, green, peach, teal, pink, yellow, sky,
    /// red) or `#rrggbb`, instead of the server's colour.
    pub color: Option<String>,
}

impl Default for CalendarOverride {
    fn default() -> Self {
        Self {
            enable: true,
            name: None,
            color: None,
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Account {
    /// The account's name: unique, 1-64 letters, digits, `.`, `_`, `-`;
    /// also its keyring key.
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    /// The CalDAV address (https; http only to localhost).
    pub url: String,
    /// The CalDAV user.
    #[serde(default)]
    pub username: Option<String>,
    /// A file holding the password (trimmed); else `password_command`,
    /// else the keyring.
    #[serde(default)]
    pub password_file: Option<PathBuf>,
    /// A shell command (`sh -c`) that prints the password.
    #[serde(default)]
    pub password_command: Option<String>,
    /// The account's calendar in a browser (https only). Unset: Nextcloud's
    /// (`/apps/calendar/` next to `/remote.php/dav` in `url`), else none.
    #[serde(default)]
    pub web_url: Option<String>,
    /// By calendar id (the last part of its address, see `spectra calendar list`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub calendars: BTreeMap<String, CalendarOverride>,
    /// The shared account it signs in with (an app account's choice, never
    /// the config's): its server, user and secret.
    #[serde(skip)]
    #[schemars(skip)]
    pub shared: Option<spectra_accounts::Shared>,
}

#[derive(Deserialize, Debug, Clone, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct WidgetConfig {
    /// Show the calendar widget on the desktop.
    pub enable: bool,
    /// The widget's monitor: a role (`main`, `secondary`, `left-of-main`
    /// ...), a `model:`/`serial:`/`make:`/`desc:` spec or a connector. A
    /// default: "Show on" (right-click) is remembered.
    pub monitor: String,
    pub position: Position,
    pub size: Size,
    pub view: View,
    pub look: Look,
    /// A click on the card's empty area grows S/M into the L layout.
    pub expand: bool,
    pub follow: Follow,
    /// Monitors to follow to, in order (roles, ports or `desc:` specs);
    /// empty: home, then every monitor left to right.
    pub follow_monitors: Vec<String>,
    /// On the desktop or docked to the edge of `position`.
    pub place: Place,
    /// The docked shape.
    pub dock: DockLook,
    /// The card height in logical px (default: by size).
    #[schemars(range(min = 240, max = 2000))]
    pub height: Option<u32>,
    pub toggles: Toggles,
    pub month: Month,
    /// Where the share mark of shared calendars and their events sits.
    pub shared_mark: SharedMark,
}

/// `[calendar.widget] height` bounds (logical px).
pub const MIN_HEIGHT: u32 = 240;
pub const MAX_HEIGHT: u32 = 2000;

/// `[calendar] undo_sec` upper bound.
pub const MAX_UNDO_SEC: u32 = 30;

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            enable: true,
            monitor: "main".into(),
            position: Position::TopLeft,
            size: Size::M,
            view: View::Agenda,
            look: Look::Quiet,
            expand: true,
            follow: Follow::Covered,
            follow_monitors: Vec::new(),
            place: Place::Float,
            dock: DockLook::Panel,
            height: None,
            toggles: Toggles::Sheet,
            month: Month::Split,
            shared_mark: SharedMark::End,
        }
    }
}

#[derive(Deserialize, Debug, Clone, Default, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Modes {
    pub sharing: Privacy,
}

#[derive(Deserialize, Debug, Clone, Default, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct LockConfig {
    pub look: LockLook,
    pub empty: LockEmpty,
}

#[derive(Deserialize, Debug, Clone, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Turns the calendar on (the service, the widget, the window). Default:
    /// on in calendar.toml (the app's own file), off as `[calendar]` in config.toml.
    pub enable: bool,
    /// Minutes between syncs, 5-240.
    #[schemars(range(min = 5, max = 240))]
    pub refresh_min: u32,
    pub week_start: WeekStart,
    pub time_format: TimeFormat,
    /// Optional: accounts live in the app (its Accounts page or
    /// `spectra-calendar login`). One declared here is read-only in the
    /// app; with `password_file` / `password_command` it needs no sign-in.
    pub accounts: Vec<Account>,
    /// `[calendar.widget]`: the desktop widget.
    pub widget: WidgetConfig,
    /// `[calendar.modes]`: what each mode shows.
    pub modes: Modes,
    /// `[calendar.lock]`: the lock screen entry.
    pub lock: LockConfig,
    /// The shell may add, change and delete events.
    pub edit: bool,
    /// Seconds a delete is held for undo, 0-30.
    #[schemars(range(min = 0, max = 30))]
    pub undo_sec: u32,
    /// `"<account>/<calendar id>"`: where new events go. Unset: the
    /// first writable shown calendar.
    pub default_calendar: Option<String>,
    /// `[calendar.window]`: the calendar window.
    pub window: WindowConfig,
    /// The file sets `enable`: without it, accounts added in the app
    /// turn the calendar on (`accounts::effective`).
    #[serde(skip)]
    pub enable_set: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enable: false,
            refresh_min: 15,
            week_start: WeekStart::Monday,
            time_format: TimeFormat::H24,
            accounts: Vec::new(),
            widget: WidgetConfig::default(),
            modes: Modes::default(),
            lock: LockConfig::default(),
            edit: true,
            undo_sec: 6,
            default_calendar: None,
            window: WindowConfig::default(),
            enable_set: false,
        }
    }
}

#[cfg(test)]
mod tests;

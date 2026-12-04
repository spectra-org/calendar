//! `[calendar.window]`: the calendar window, its own Quickshell
//! process like the music app (calendar.toml's `[window]`, or
//! `[calendar.window]` in config.toml).

use serde::Deserialize;

use crate::model::CalendarAppInfo;

str_enum!(
    /// How the window is placed: opened about 1760x1040 so Hyprland floats
    /// and centres it, left to Hyprland (tiled), or to the user's rules.
    WindowPlace { Float => "float", Tile => "tile", Rules => "rules" } default Float
);
str_enum!(
    /// Closing hides the window (the process stays) or ends the app.
    Close { Hide => "hide", Quit => "quit" } default Hide
);
/// The view the window opens with the first time (then it remembers).
#[derive(
    Deserialize, serde::Serialize, schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default,
)]
pub enum WindowView {
    /// The Year view was dropped (161); a config that still names it opens Week.
    #[default]
    #[serde(rename = "week", alias = "year")]
    Week,
    #[serde(rename = "day")]
    Day,
    #[serde(rename = "month")]
    Month,
    #[serde(rename = "agenda")]
    Agenda,
}

impl WindowView {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::Day => "day",
            Self::Month => "month",
            Self::Agenda => "agenda",
        }
    }
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct WindowConfig {
    pub window: WindowPlace,
    pub close: Close,
    pub view: WindowView,
    /// Whether the window opens with its sidebar the first time (then it
    /// remembers).
    pub sidebar: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            window: WindowPlace::Float,
            close: Close::Hide,
            view: WindowView::Week,
            sidebar: true,
        }
    }
}

impl WindowConfig {
    /// `state.calendar.app`.
    pub fn info(&self) -> CalendarAppInfo {
        CalendarAppInfo {
            window: self.window.as_str().into(),
            close: self.close.as_str().into(),
            view: self.view.as_str().into(),
            sidebar: self.sidebar,
        }
    }
}

#[cfg(test)]
mod tests;

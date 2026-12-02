//! Where the widget sits: the same words as Spectra's other desktop widgets,
//! copied so the calendar app needs no Spectra crate. Monitor specs are only
//! checked here; Spectra resolves them.

use serde::{Deserialize, Serialize};

/// Widget corner on a monitor.
#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

impl Position {
    pub fn as_str(self) -> &'static str {
        match self {
            Position::TopLeft => "top-left",
            Position::TopRight => "top-right",
            Position::BottomLeft => "bottom-left",
            Position::BottomRight => "bottom-right",
            Position::Center => "center",
        }
    }
}

/// Whether the widget moves away when its spot is covered.
#[derive(
    Deserialize, Serialize, Debug, Clone, Copy, Default, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Follow {
    #[default]
    Covered,
    Busy,
    Off,
}

impl Follow {
    pub fn as_str(self) -> &'static str {
        match self {
            Follow::Covered => "covered",
            Follow::Busy => "busy",
            Follow::Off => "off",
        }
    }
}

/// On the desktop or docked to a screen edge.
#[derive(
    Deserialize, Serialize, Debug, Clone, Copy, Default, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    #[default]
    Float,
    Dock,
}

impl Place {
    pub fn as_str(self) -> &'static str {
        match self {
            Place::Float => "float",
            Place::Dock => "dock",
        }
    }
}

/// A docked widget's shape: full height or as tall as its
/// content.
#[derive(
    Deserialize, Serialize, Debug, Clone, Copy, Default, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum DockLook {
    #[default]
    Panel,
    Card,
}

impl DockLook {
    pub fn as_str(self) -> &'static str {
        match self {
            DockLook::Panel => "panel",
            DockLook::Card => "card",
        }
    }
}

/// A dock's edge comes from a corner, so `center` can't dock.
pub fn check_place(place: Place, position: Position) -> Result<(), String> {
    if place == Place::Dock && position == Position::Center {
        return Err("widget.place = \"dock\" needs a corner position, not \"center\"".into());
    }
    Ok(())
}

/// Each follow target is a role, a port or a `desc:` spec.
pub fn check_follow_monitors(specs: &[String]) -> Result<(), String> {
    match specs.iter().find(|m| m.is_empty() || m.as_str() == "desc:") {
        Some(m) => Err(format!(
            "widget.follow_monitors: {m:?} must be a role, a port or a desc: spec"
        )),
        None => Ok(()),
    }
}

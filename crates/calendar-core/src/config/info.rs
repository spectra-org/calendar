//! What the config alone says of `state.calendar`: the service adds
//! accounts, the window, privacy and the default calendar; a host (Spectra)
//! the widget's monitors. Also what a host shows while no service answers.

use super::{Config, Privacy};
use crate::model::{CalendarInfo, CalendarLockInfo, CalendarWidgetInfo};

impl Config {
    /// The widget as configured; `monitors` and `follow_targets` empty.
    pub fn widget_info(&self) -> CalendarWidgetInfo {
        let w = &self.widget;
        CalendarWidgetInfo {
            // No account yet: no empty card on the desktop (the window
            // opens on Add account).
            enable: w.enable && !self.accounts.is_empty(),
            monitor: w.monitor.clone(),
            monitors: Vec::new(),
            position: w.position.as_str().into(),
            size: w.size.as_str().into(),
            view: w.view.as_str().into(),
            look: w.look.as_str().into(),
            expand: w.expand,
            follow: w.follow.as_str().into(),
            follow_monitors: w.follow_monitors.clone(),
            follow_targets: Vec::new(),
            place: w.place.as_str().into(),
            dock: w.dock.as_str().into(),
            height: w.height,
            toggles: w.toggles.as_str().into(),
            month: w.month.as_str().into(),
            shared_mark: w.shared_mark.as_str().into(),
        }
    }

    /// `state.calendar` from the config: no accounts, no window, no
    /// default; `private` as `sharing` makes it.
    pub fn base_info(&self, sharing: bool) -> CalendarInfo {
        CalendarInfo {
            enable: self.enable,
            week_start: self.week_start.as_str().into(),
            time_format: self.time_format.as_str().into(),
            widget: self.widget_info(),
            lock: CalendarLockInfo {
                look: self.lock.look.as_str().into(),
                empty: self.lock.empty.as_str().into(),
            },
            sharing: self.modes.sharing.as_str().into(),
            private: private_str(self.privacy(sharing)).into(),
            accounts: Vec::new(),
            from: String::new(),
            to: String::new(),
            edit: self.edit,
            undo_sec: self.undo_sec,
            default: None,
            app: self.window.info(),
            signin: None,
            check: None,
        }
    }

    /// What applies now: `Shown` unless a screen is shared.
    pub fn privacy(&self, sharing: bool) -> Privacy {
        if sharing {
            self.modes.sharing
        } else {
            Privacy::Shown
        }
    }
}

/// `private` in `state.calendar`: `none`, `busy` or `hidden`.
pub fn private_str(p: Privacy) -> &'static str {
    match p {
        Privacy::Shown => "none",
        Privacy::Busy => "busy",
        Privacy::Hidden => "hidden",
    }
}

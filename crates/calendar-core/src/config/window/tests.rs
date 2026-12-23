//! `[calendar.window]`.

use super::*;
use crate::config::Config;

fn cfg(t: &str) -> Result<Config, toml::de::Error> {
    toml::from_str(t)
}

#[test]
fn defaults() {
    let c = cfg("").unwrap();
    assert_eq!(c.window, WindowConfig::default());
    let i = c.base_info(false).app;
    assert_eq!(
        (
            i.window.as_str(),
            i.close.as_str(),
            i.view.as_str(),
            i.sidebar,
            i.decorations.as_str()
        ),
        ("float", "hide", "week", true, "auto")
    );
    assert_eq!(crate::model::CalendarAppInfo::default(), i);
}

#[test]
fn every_value_parses() {
    let c =
        cfg("[window]\nwindow = \"tile\"\nclose = \"quit\"\nview = \"agenda\"\nsidebar = false\n")
            .unwrap();
    assert_eq!(
        c.window,
        WindowConfig {
            window: WindowPlace::Tile,
            close: Close::Quit,
            view: WindowView::Agenda,
            sidebar: false,
            decorations: Decorations::Auto,
        }
    );
    c.validate().unwrap();
    for v in ["day", "week", "month", "agenda"] {
        let c = cfg(&format!("[window]\nview = \"{v}\"\n")).unwrap();
        assert_eq!(c.window.view.as_str(), v);
        assert_eq!(c.base_info(false).app.view, v);
    }
    let c = cfg("[window]\nwindow = \"rules\"\n").unwrap();
    assert_eq!(c.base_info(false).app.window, "rules");
}

#[test]
fn the_dropped_year_view_opens_week() {
    let c = cfg("[window]\nview = \"year\"\n").unwrap();
    assert_eq!(c.window.view, WindowView::Week);
    assert_eq!(c.base_info(false).app.view, "week");
}

#[test]
fn bad_values_and_keys_are_refused() {
    for t in [
        "[window]\nwindow = \"drawer\"\n",
        "[window]\nclose = \"minimize\"\n",
        "[window]\nview = \"days\"\n",
        "[window]\nsidebar = \"yes\"\n",
        "[window]\nsize = 3\n",
    ] {
        assert!(cfg(t).is_err(), "{t}");
    }
}

#[test]
fn older_peers_without_app_parse() {
    let mut v = serde_json::to_value(crate::model::CalendarInfo::default()).unwrap();
    assert_eq!(v["app"]["window"], "float");
    v.as_object_mut().unwrap().remove("app");
    let i: crate::model::CalendarInfo = serde_json::from_value(v).unwrap();
    assert_eq!(i.app, crate::model::CalendarAppInfo::default());
}

#[test]
fn the_window_decorations_parse() {
    for v in ["auto", "app", "system", "none"] {
        let c = cfg(&format!("[window]\ndecorations = \"{v}\"\n")).unwrap();
        assert_eq!(c.window.decorations.as_str(), v);
        assert_eq!(c.base_info(false).app.decorations, v);
    }
    assert!(cfg("[window]\ndecorations = \"both\"\n").is_err());
}

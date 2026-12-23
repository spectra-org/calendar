# Generated from Spectra's Rust config types (107). Do not edit by hand:
# run spectra-org/shell/tools/nix-options/gen (the test spectra-org/shell/crates/spectra/tests/nix_options.rs
# fails while this file and the Rust types differ).
{ lib, o }:
let
  t = lib.types;
  d.Account = t.submodule { options = {
    calendars = o.opt { type = (t.attrsOf d.CalendarOverride); description = "By calendar id (the last part of its address, see `spectra calendar list`)."; };
    kind = o.opt { type = d.Kind; description = "The account type; only CalDAV so far."; rust = "caldav"; };
    name = o.req { type = t.str; description = "The account's name: unique, 1-64 letters, digits, `.`, `_`, `-`;\nalso its keyring key."; };
    password_command = o.opt { type = t.str; description = "A shell command (`sh -c`) that prints the password."; rust = null; };
    password_file = o.opt { type = t.str; description = "A file holding the password (trimmed); else `password_command`,\nelse the keyring."; rust = null; };
    url = o.req { type = t.str; description = "The CalDAV address (https; http only to localhost)."; };
    username = o.opt { type = t.str; description = "The CalDAV user."; rust = null; };
    web_url = o.opt { type = t.str; description = "The account's calendar in a browser (https only). Unset: Nextcloud's\n(`/` next to `/remote.php/dav` in `url`), else none."; rust = null; };
  }; };
  d.CalendarOverride = t.submodule { options = {
    color = o.opt { type = t.str; description = "A palette role (blue, mauve, green, peach, teal, pink, yellow, sky,\nred) or `#rrggbb`, instead of the server's colour."; rust = null; };
    enable = o.opt { type = t.bool; description = "false: the calendar is not used at all."; rust = true; };
    name = o.opt { type = t.str; description = "Shown instead of the server's name."; rust = null; };
  }; };
  d.Close = t.enum [ "hide" "quit" ];
  d.Decorations = t.enum [ "auto" "app" "system" "none" ];
  d.DockLook = t.enum [ "panel" "card" ];
  d.Follow = t.enum [ "covered" "busy" "off" ];
  d.Kind = t.enum [ "caldav" ];
  d.LockConfig = t.submodule { options = {
    empty = o.opt { type = d.LockEmpty; description = "With nothing left today, the lock entry is left out or says\n\"Nothing more today\"."; rust = "hidden"; };
    look = o.opt { type = d.LockLook; description = "The lock screen entry: the next event and \"+N\", the next event\nalone, the next two or \"N more today\"."; rust = "line+count"; };
  }; };
  d.LockEmpty = t.enum [ "hidden" "text" ];
  d.LockLook = t.enum [ "line+count" "line" "two" "count" ];
  d.Look = t.enum [ "quiet" "bold" "balanced" ];
  d.Modes = t.submodule { options = {
    sharing = o.opt { type = d.Privacy; description = "What a screen share shows."; rust = "busy"; };
  }; };
  d.Month = t.enum [ "split" "bars" "heat" ];
  d.Place = t.enum [ "float" "dock" ];
  d.Position = t.enum [ "top-left" "top-right" "bottom-left" "bottom-right" "center" ];
  d.Privacy = t.enum [ "busy" "hidden" "shown" ];
  d.SharedMark = t.enum [ "end" "marker" "off" ];
  d.Size = t.enum [ "s" "m" "l" ];
  d.TimeFormat = t.enum [ "24h" "12h" ];
  d.Toggles = t.enum [ "sheet" "chips" ];
  d.View = t.enum [ "auto" "month" "week" "agenda" "days" ];
  d.WeekStart = t.enum [ "monday" "sunday" ];
  d.WidgetConfig = t.submodule { options = {
    dock = o.opt { type = d.DockLook; description = "The docked shape."; rust = "panel"; };
    enable = o.opt { type = t.bool; description = "Show the calendar widget on the desktop."; rust = true; };
    expand = o.opt { type = t.bool; description = "A click on the card's empty area grows S/M into the L layout."; rust = true; };
    follow = o.opt { type = d.Follow; description = "Whether the widget moves away when its spot is covered."; rust = "covered"; };
    follow_monitors = o.opt { type = (t.listOf t.str); description = "Monitors to follow to, in order (roles, ports or `desc:` specs);\nempty: home, then every monitor left to right."; rust = [ ]; };
    height = o.opt { type = (t.ints.between 240 2000); description = "The card height in logical px (default: by size)."; rust = null; };
    look = o.opt { type = d.Look; description = "The widget's detail look: quiet (dots, stripe rows), bold (filled\nbars) or balanced."; rust = "quiet"; };
    monitor = o.opt { type = t.str; description = "The widget's monitor: a role (`main`, `secondary`, `left-of-main`\n...), a `model:`/`serial:`/`make:`/`desc:` spec or a connector. A\ndefault: \"Show on\" (right-click) is remembered."; rust = "main"; };
    month = o.opt { type = d.Month; description = "The month view: `split` (a compact month over the selected day's\nlist), `bars` (title bars) or `heat` (days tinted by load)."; rust = "split"; };
    place = o.opt { type = d.Place; description = "On the desktop or docked to the edge of `position`."; rust = "float"; };
    position = o.opt { type = d.Position; description = "Widget corner on a monitor."; rust = "top-left"; };
    shared_mark = o.opt { type = d.SharedMark; description = "Where the share mark of shared calendars and their events sits."; rust = "end"; };
    size = o.opt { type = d.Size; description = "The widget's size: S 340x520, M 540x540, L 960x600 (month and\nday list; never expands)."; rust = "m"; };
    toggles = o.opt { type = d.Toggles; description = "How calendars are shown and hidden in the widget: a sheet behind a\nheader button or legend chips."; rust = "sheet"; };
    view = o.opt { type = d.View; description = "The widget's starting view (`auto` is agenda too);\n`days` is a week strip with today's list, only reachable here."; rust = "agenda"; };
  }; };
  d.WindowConfig = t.submodule { options = {
    close = o.opt { type = d.Close; description = "Closing hides the window (the process stays) or ends the app."; rust = "hide"; };
    decorations = o.opt { type = d.Decorations; description = "The window's title bar and buttons: `auto` is its own minimize,\nmaximize and close in the header on a floating desktop (KDE, GNOME)\nand nothing on a tiling one (Hyprland, sway, niri, river); `app`\nalways its own buttons (no desktop title bar); `system` the\ndesktop's title bar; `none` neither (the header still moves the\nwindow, the edges resize)."; rust = "auto"; };
    sidebar = o.opt { type = t.bool; description = "Whether the window opens with its sidebar the first time (then it\nremembers)."; rust = true; };
    view = o.opt { type = d.WindowView; description = "The view the window opens with the first time (then it remembers)."; rust = "week"; };
    window = o.opt { type = d.WindowPlace; description = "How the window is placed: opened about 1760x1040 so Hyprland floats\nand centres it, left to Hyprland (tiled), or to the user's rules."; rust = "float"; };
  }; };
  d.WindowPlace = t.enum [ "float" "tile" "rules" ];
  d.WindowView = t.enum [ "week" "day" "month" "agenda" ];
in
{
  accounts = o.opt { type = (t.listOf d.Account); description = "Optional: accounts live in the app (its Accounts page or\n`spectra-calendar login`). One declared here is read-only in the\napp; with `password_file` / `password_command` it needs no sign-in."; rust = [ ]; };
  default_calendar = o.opt { type = t.str; description = "`\"<account>/<calendar id>\"`: where new events go. Unset: the\nfirst writable shown calendar."; rust = null; };
  edit = o.opt { type = t.bool; description = "The shell may add, change and delete events."; rust = true; };
  enable = o.opt { type = t.bool; description = "Turns the calendar on (the service, the widget, the window). Default:\non in calendar.toml (the app's own file), off as `[calendar]` in config.toml."; rust = true; };
  lock = o.opt { type = d.LockConfig; description = "`[calendar.lock]`: the lock screen entry."; };
  modes = o.opt { type = d.Modes; description = "`[calendar.modes]`: what each mode shows."; };
  refresh_min = o.opt { type = (t.ints.between 5 240); description = "Minutes between syncs, 5-240."; rust = 15; };
  time_format = o.opt { type = d.TimeFormat; description = "How times are shown: 24-hour or 12-hour (am/pm)."; rust = "24h"; };
  undo_sec = o.opt { type = (t.ints.between 0 30); description = "Seconds a delete is held for undo, 0-30."; rust = 6; };
  week_start = o.opt { type = d.WeekStart; description = "The first day of the week in month and week views."; rust = "monday"; };
  widget = o.opt { type = d.WidgetConfig; description = "`[calendar.widget]`: the desktop widget."; };
  window = o.opt { type = d.WindowConfig; description = "`[calendar.window]`: the calendar window."; };
}

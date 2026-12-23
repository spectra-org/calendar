# Spectra Calendar: details

For contributors and for setups beyond the README: how it works now, the CLI, per-part setup and where the code is.

CalDAV calendars (Nextcloud and others) for the Spectra shell: part of
Spectra (decisions 067, 069, 070, 087) but optional and self-contained
since 090, like [music](https://github.com/spectra-org/music).

- `crates/calendar-core` (`spectra-calendar-core`): the model (wire types,
  `state.calendar`), the config (`calendar.toml`), the service protocol,
  paths and how to start the service. No runtime; what every client builds
  on.
- `crates/calendar-service` (`spectra-calendar`, binary `spectra-calendar`):
  the service (`src/service/`, its own bus `src/hub.rs`), the calendar loop
  (`src/run/`), CalDAV (`src/caldav/`: client, sharing, sync, Nextcloud
  login), iCalendar (`src/ical/`), what it keeps on disk (`src/store/`),
  quick add (`src/quick.rs`) and the CLI (`src/cli/`).
- `shell/`: the QML packages Spectra's shell links in: `modules/calendar`
  (data; `CalendarLink` is the connection to the service) and
  `designs/minimal/calendar` (agenda, month, week, days, popover, sheet,
  editor, lock entry, and `window/`: the app window, 103), and the
  app entry `calendar-app.qml`. The widget frame lives in Spectra's design.
- `nix/`: the package (`nix build .#spectra-calendar`).

## What it supports

| Server | Sign-in |
| --- | --- |
| Nextcloud | in the browser (Login Flow v2); an app password is made. Or use the Nextcloud account your other Spectra apps share: no sign-in |
| Other CalDAV servers | address, user and password |

Events can be read, added, changed and deleted; tasks (VTODO) are not shown. Passwords go to the keyring, or come from a `password_file` or `password_command`.


## How it works now

- One service per session, `spectra-calendar serve`, does CalDAV discovery, ctag sync, repeat expansion, writes (ETag-checked), the cache and the privacy cut. Socket `$XDG_RUNTIME_DIR/spectra-calendar.sock` (or `<SPECTRA_SOCKET>-calendar`), its own bus (`hub.rs`), log `calendar/service.log` in the state dir.
- Clients: Spectra's shell (`CalendarLink` in `modules/calendar`: the widget, lock entry, sheet, editor), the calendar window (`calendar-app.qml`, its own Quickshell process through `spectra-qsapp`, IPC target `calendarapp`), the CLI (`spectra calendar …` runs the same), and the Spectra daemon ([`shell: crates/calendar-client`](https://github.com/spectra-org/shell/blob/master/crates/calendar-client): keeps the service running, sends the share privacy `host`, mirrors `state.calendar` without events; addresses and sign-ins stripped by `CalendarInfo::for_host`).
- The daemon starts it while the calendar is on (on where installed unless the config sets `enable`; it runs with no account too, the widget then hides); the shell starts it after ~4 s when none answers. A missing binary is logged once.
- Accounts live in the app (`calendar/accounts.json`, the accounts kit); passwords in the keyring under the account name, or `password_file`/`password_command`. An account may instead use the shared Nextcloud account (`<state>/spectra/accounts.json`, watched; shell 174 NA2): its server, user and secret (`spectra/<name>` in the keyring) come from there. Calendar never needs one: its own logins work as before.
- Nextcloud sign-ins run the kit's Login Flow v2 (`flow::login_v2`); the window opens the login page only on Continue or "Open the page again", the CLI `login` opens it itself (the user ran it).
- Config: `SPECTRA_CALENDAR_CONFIG`, else `calendar.toml`, else `[calendar]` in config.toml. Main keys: `refresh_min`, `week_start`, `time_format`, `edit`, `[widget]` (size, view = "agenda" default, month, toggles, shared_mark), `[window]`, `[modes] sharing`, `[lock]`.
- The looks (161): the widget has one header row (the title, ‹ › in Week and Month, the view switch as icons, a ⋯ menu: Today, Calendars, Add event, Open calendar, Open in browser); Week shows as many days as fit at ~110 px (M four from yesterday, S three from today; ‹ › move a day; seven: the week), Month calm dots with the chosen week as a band, Agenda a scrolling list that fades at its end and closes with "Nothing after <day>". The window is three cards (sidebar, main, details; the sidebar stays while details are open); Day and Week fit 08–22 into the height; Day is a 560 px column with the next event, free time, tomorrow and what is done beside it; Month a grid with timed lines and all-day bars ("+N more" opens the day); Agenda a 520 px list with the week, today's free time and what is coming beside it. Under 1100 px the sidebar is a drawer behind the menu button, the view switch a menu and the details a sheet away from the event. Events are tinted blocks with a colour edge, the past at half strength; the sync state shows only while it fails (a chip). Layout helpers: `shell/modules/calendar/layout.js` (tests: `tools/calendar-layout-test`).
- What it keeps in `calendar/` in the state dir: the cache, `shown.json` (hidden calendars), held deletes (sent before a `quit`), `accounts.json`, the logs.
- Updates: a changed unit restarts on `home-manager switch`; the daemon quits and restarts a service of another install (108); `spectra-org/shell/tools/dev --watch` runs `spectra-calendar restart` on each rebuild.
- History: decisions 067 (CalDAV, widget, lock entry), 069 (editing), 070 (share marks), 087 (Agenda default; replaced 067's default view), 090 (its own app), 103 (the window), 106 (accounts in the app), 108 (stale builds), 161 (the redesign; Year dropped), 173 (Fill from vault), 174 (the shared Nextcloud account) ([shell: docs/decisions](https://github.com/spectra-org/shell/blob/master/docs/decisions)).

## Use

```
spectra-calendar login https://cloud.example.com   # Nextcloud in the browser; app password to the keyring; adds the account to the app
spectra-calendar list | sync | status | show <id> | hide <id> [--account <n>] | logout <name> | quit | restart
spectra-calendar app [open|toggle|close|quit] [--qs <path>] [--shell-dir <dir>]   # the calendar window (103)
```

The window (103) is its own Quickshell process, `qs -p shell/calendar-app.qml`
(IPC target `calendarapp`; output in `calendar/app.log` in the state dir),
like the music app; it talks to the service only, so it works without
Spectra. Config `[window]` in calendar.toml (`[calendar.window]` in
config.toml): `window = "float"` (default) | `"tile"` | `"rules"`,
`close = "hide"` (default) | `"quit"`, `view = "week"` (default) | `"day"` |
`"month"` | `"agenda"` (the view it first opens with; the dropped `"year"`
opens Week), `sidebar = true`, `decorations = "auto"` (default) | `"app"` | `"system"` | `"none"`: `auto` puts the window's own minimize, maximize and close in a slim strip above the cards on a floating desktop (KDE, GNOME; the strip also moves the window) and nothing on a tiling one. Clients see them as `state.calendar.app`. In Spectra: the global
`spectra:calendar` (bind it yourself: `hl.bind("<your key>",
(hl.dsp.global("spectra:calendar")))`), `qs ipc call calendar
open|toggle|close`, the launcher row Calendar. Keys: `?` in the window.

## Accounts (106)

Accounts live in the app, not the config: the window's sidebar has
**Accounts** at its foot (the accounts kit's page, as in the music app):
the list, an account's detail (sync, server, sign-in, its calendars, Test
connection, Sign in / Sign out / Remove, open its web calendar) and **Add
account**: Nextcloud (sign in with the browser, Login Flow v2; the app
password goes to the keyring) or CalDAV (address, user, password, checked
with the server). They are kept in `calendar/accounts.json` in the state
dir (never a secret); passwords in the keyring under the account's name (as
before), or where the config points (`password_file`, `password_command`).
`spectra-calendar login` adds to the same file.

**The shared Nextcloud account** (shell 174 NA2): when
`<state>/spectra/accounts.json` has a Nextcloud account (signed in by
another app, or by Calendar with "Let my other apps use this account"),
and Calendar has no account at all (none in the config, none added),
Calendar uses it by itself, at start or as soon as it is signed in
(once per shared account, kept in `calendar/shared-used.json`: removed
from Calendar, it stays removed; never beside an account of its own).
Otherwise Add account → Nextcloud offers **Use your Nextcloud account**
(preselected: added at once, no server or sign-in; named after its user)
or **Sign in separately** (Calendar's own login, as before). With none,
the server step's box (on by default) makes Calendar's sign-in the shared
account: its app password once at `spectra/<name>` in the keyring, the
account in the shared file, Calendar's account only naming it (`shared`).
Such an account shows "your Nextcloud account"; its detail has **Remove
from Calendar** (the shared login stays) and **Manage account** (the
server's settings in the browser) instead of Sign out; Sign in again
renews the shared app password for every app using it. Signed out
everywhere (gone from the file), it needs a sign-in, is left out of the
sync and offers Remove. Calendar's own logins never touch the shared
file and keep their bare-name keyring keys. The CalDAV form's user field
has **Fill from vault** (173 VS1; class `spectra-calendar`) while the
vault answers. Probe: `tools/calendar-accounts-probe/run.sh [<outdir>]`.

`[[accounts]]` in the config still work and stay **managed by config**:
shown with a lock, read-only here; on a fresh install they say "Sign in
needed" until signed in (or just work with a password file or command).
Where the calendar ran before, the config's accounts are copied into the
app once (logged; the config is never written), so they may be removed
there later. Accounts added in the app turn the calendar on unless the
config sets `enable` itself. Code: `crates/calendar-core/src/accounts.rs`
(merge, effective config), `crates/calendar-service/src/accounts/` (the
actions, sign-ins behind the kit's `LoginFlow`, Test connection),
`shell/modules/calendar/CalendarAccounts.qml`,
`shell/designs/minimal/calendar/accounts/`. Gallery page `CalendarAccounts`.

`spectra calendar …` runs the same. Config: `SPECTRA_CALENDAR_CONFIG`, else
`~/.config/spectra/calendar.toml` (the keys of Spectra's `[calendar]` table
at the top level; `enable` defaults to true), else the `[calendar]` table of
Spectra's `config.toml`. Home Manager: `programs.spectra.calendar.enable`
(and `.settings` for calendar.toml).

The service listens on `$XDG_RUNTIME_DIR/spectra-calendar.sock` (protocol in
Spectra's `docs/protocol.md`, "Calendar service") and keeps its cache,
hidden calendars, held deletes and log in `~/.local/state/spectra/calendar/`.
The Spectra daemon starts it while the calendar is on (also with no
account) and tells it when a screen is shared (`host`); without a host it
shows everything. Events never pass through the daemon.

## The shared kit

Rust: `spectra-rt`, `spectra-macros`, `spectra-secret`, `spectra-qsapp`, `spectra-accounts`,
`spectra-servicekit` only. QML: the links in `shell/` into the QML kit [`kit: qml`](https://github.com/spectra-org/kit/blob/master/qml) (`core`,
`modules/windows`, `modules/accounts`, the fonts, and from the minimal design `Look`, `blocks`, `accounts`,
`motion`, `CalendarMenu`, `AppWindow`); `links.txt`
lists the exact set.

## Files

- `crates/calendar-core/`: `model/` (wire types, `state.calendar`, `CalendarInfo::for_host`), `config/`, `protocol/`, `accounts.rs` (merge, effective config), `paths.rs`, `launch.rs`.
- `crates/calendar-service/`: `service/`, `hub.rs`, `run/` (the loop), `caldav/` (dav: CalDAV over the kit's `spectra-dav`, whose fake server the tests use; xml and http: the kit's with the calendar's bodies and user agent; share, sync, login), `ical/` (ics, write), `store/` (cache, shown, writes: held deletes), `view/`, `quick.rs` (quick add), `accounts/`, `secret.rs`, `cli/`.
- `shell/calendar-app.qml`: the window's entry; `shell/modules/calendar/` (data, `CalendarLink`, `CalendarAccounts`), `shell/designs/minimal/calendar/` (views, popover, sheet, editor, lock entry, `window/`, `accounts/`), all linked into Spectra's shell.
- `nix/`: the package.
- Spectra side: [`shell: crates/calendar-client`](https://github.com/spectra-org/shell/blob/master/crates/calendar-client) (the daemon's client); the widget frame `CalendarWidget` and `CalendarMenu` in Spectra's minimal design.
- Probes: `tools/calendar-keys-test/` (window keys); `tools/calendar-accounts-probe/` (the shared account's add steps and detail, Fill from vault); gallery pages `Calendar*` (e.g. CalendarSizes, CalendarViews, CalendarWindow, CalendarAccounts).

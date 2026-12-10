# Spectra Calendar

CalDAV calendars on the desktop: a calendar window (week, day, month, agenda) with event editing, and a background service that syncs. It works on its own or with the [Spectra shell](https://github.com/spectra-org/shell), which adds a desktop widget and your next events on the lock screen.

![The calendar](https://spectra-org.github.io/shots/catppuccin-macchiato/SceneCalendar-filled.webp)

| Server | Sign-in |
| --- | --- |
| Nextcloud | in the browser (Login Flow v2); an app password is made. Or use the Nextcloud account your other Spectra apps share: no sign-in |
| Other CalDAV servers | address, user and password |

Events can be read, added, changed and deleted; tasks (VTODO) are not shown. Passwords go to the keyring, or come from a `password_file` or `password_command`.

## Install

```nix
# flake.nix
inputs.spectra-calendar.url = "github:spectra-org/calendar";

# home-manager
imports = [ inputs.spectra-calendar.homeManagerModules.default ];
programs.spectra.calendar.enable = true;
```

With the Spectra shell's module you need neither line: it includes this app, so `programs.spectra.calendar.enable = true` is enough. Then add an account on the window's Accounts page, or:

```sh
spectra-calendar login https://cloud.example.com
spectra-calendar app
```

Settings go under `programs.spectra.calendar.settings` or in `~/.config/spectra/calendar.toml`. Every setting: https://spectra-org.github.io/apps/calendar. The CLI and how the app works inside: `docs/details.md`.

## Licence

GPL-3.0-only (`LICENSE`). Shared code comes from the [kit](https://github.com/spectra-org/kit).

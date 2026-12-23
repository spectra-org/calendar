# Spectra Calendar

CalDAV calendars on the Linux desktop.

![The calendar](https://spectra-org.github.io/shots/catppuccin-macchiato/SceneCalendar-filled.webp)

## Features

- Week, day, month and agenda views.
- Add, change and delete events. Tasks (VTODO) are not shown.
- Nextcloud sign-in in the browser, or any CalDAV server with a user and password.
- A background service keeps the calendars in sync.
- Works on its own. With the [Spectra shell](https://github.com/spectra-org/shell) you also get a desktop widget and your next events on the lock screen.

## Install

```nix
# flake.nix
inputs.spectra-calendar.url = "github:spectra-org/calendar";

# home-manager
imports = [ inputs.spectra-calendar.homeManagerModules.default ];
programs.spectra.calendar.enable = true;
```

With the Spectra shell's module, `programs.spectra.calendar.enable = true` is enough.

## Usage

```sh
spectra-calendar login https://cloud.example.com   # or the window's Accounts page
spectra-calendar app
```

If another Spectra app already signed in to Nextcloud, the calendar uses that account. Passwords go to the keyring, or come from a `password_file` or `password_command`.

## Configuration

Settings go in `programs.spectra.calendar.settings` or `~/.config/spectra/calendar.toml`. Every setting: [spectra-org.github.io/apps/calendar](https://spectra-org.github.io/apps/calendar). The CLI and how it works: [`docs/details.md`](docs/details.md).

## Development

```sh
nix develop -c cargo test --workspace
nix flake check
```

## License

GPL-3.0-only. Shared code comes from the [kit](https://github.com/spectra-org/kit).

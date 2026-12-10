#!/usr/bin/env bash
# Probe of the accounts page's shared Nextcloud account (shell 174 NA2,
# 173 VS1): the add steps with a shared account (Use your Nextcloud account
# / Sign in separately) and with none (the share box; a CalDAV form with
# Fill from vault against a fake vault socket), and the detail of an
# account using it (Remove from Calendar, Manage account) and of one whose
# shared account is gone. Prints PROBE lines; with an output dir also two
# pictures (shared.png, none.png). Isolated: off-screen, temporary XDG
# dirs and runtime dir, no D-Bus, no service, no real vault.
#   nix develop -c tools/calendar-accounts-probe/run.sh [<outdir>]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
out=${1:-}
qs=${QS:-$(command -v qs || true)}
[ -n "$qs" ] || {
    echo "run.sh: qs not found (run in nix develop or set QS)" >&2
    exit 1
}
[ -e "$repo/shell/core" ] || {
    echo "run.sh: the kit's QML is not linked (tools/kit-link)" >&2
    exit 1
}
rt=$(mktemp -d "${TMPDIR:-/tmp}/calacc.XXXX")
trap 'rm -r -- "$rt"' EXIT
mkdir -p "$rt/s" "$rt/cfg"
# Quickshell loads only files inside its config folder: the probe and a
# link to the calendar's QML (with the kit's linked in).
cp "$here/shell.qml" "$rt/cfg/"
ln -s "$repo/shell" "$rt/cfg/shell"
env -i HOME="$HOME" PATH="$PATH" LANG="${LANG:-C.UTF-8}" XDG_RUNTIME_DIR="$rt" XDG_CACHE_HOME="$rt/c" \
    XDG_STATE_HOME="$rt/s" XDG_CONFIG_HOME="$rt/cfgh" QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
    SPECTRA_FONT_DIR="${SPECTRA_FONT_DIR:-$repo/shell/assets/fonts}" \
    PROBE_OUT="${out:+$(cd "$out" && pwd)}" \
    timeout 60 "$qs" -p "$rt/cfg/shell.qml" >"$rt/log" 2>&1 || true
grep -E "PROBE|WARN|ERROR|TypeError|ReferenceError" "$rt/log" |
    grep -vE "DBus|HYPRLAND|wl_display|IPC server|ServerNotFoundError|window masks" || true
grep -q "PROBE OK" "$rt/log"

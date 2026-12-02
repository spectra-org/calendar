#!/usr/bin/env bash
# Runs the calendar window's keymap tests (actions, the text-field
# rule, the cheat sheet) in qs, off-screen and isolated (no Wayland, D-Bus,
# service or daemon).
# nix develop -c tools/calendar-keys-test/run.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
qs=${QS:-$(command -v qs || true)}
[ -n "$qs" ] || {
    echo "run.sh: qs not found (run in nix develop or set QS)" >&2
    exit 1
}
rt=$(mktemp -d "${TMPDIR:-/tmp}/spectra-calendar-keys.XXXXXX")
trap 'rm -r "$rt"' EXIT
mkdir -p "$rt/cfg/calendar" "$rt/cfg/windows"
cp "$here/shell.qml" "$rt/cfg/"
cp "$here/../../shell/modules/calendar/keys.js" "$rt/cfg/calendar/"
cp "$here/../../shell/modules/windows/keymap.js" "$rt/cfg/windows/"
log=$(env -i HOME="$HOME" PATH="$PATH" XDG_RUNTIME_DIR="$rt" QT_QPA_PLATFORM=offscreen \
    timeout 30 "$qs" -p "$rt/cfg/shell.qml" 2>&1) || true
grep -E "KEYS|ERROR|TypeError|ReferenceError|SyntaxError" <<<"$log" | sed 's/.*KEYS/KEYS/'
grep -q "KEYS OK" <<<"$log"

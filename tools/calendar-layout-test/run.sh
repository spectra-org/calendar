#!/usr/bin/env bash
# Runs the tests of the views' layout helpers (shell/modules/calendar/layout.js)
# in qs, off-screen and isolated (no Wayland, D-Bus, service or daemon).
# nix develop -c tools/calendar-layout-test/run.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
qs=${QS:-$(command -v qs || true)}
[ -n "$qs" ] || {
    echo "run.sh: qs not found (run in nix develop or set QS)" >&2
    exit 1
}
rt=$(mktemp -d "${TMPDIR:-/tmp}/spectra-calendar-layout.XXXXXX")
trap 'rm -r "$rt"' EXIT
mkdir -p "$rt/cfg/calendar"
cp "$here/shell.qml" "$rt/cfg/"
cp "$here/../../shell/modules/calendar/calendar.js" "$here/../../shell/modules/calendar/layout.js" "$rt/cfg/calendar/"
log=$(env -i HOME="$HOME" PATH="$PATH" XDG_RUNTIME_DIR="$rt" QT_QPA_PLATFORM=offscreen TZ=Europe/Vienna \
    timeout 30 "$qs" -p "$rt/cfg/shell.qml" 2>&1) || true
grep -E "LAYOUT|ERROR|TypeError|ReferenceError|SyntaxError" <<<"$log" | sed 's/.*LAYOUT/LAYOUT/'
grep -q "LAYOUT OK" <<<"$log"

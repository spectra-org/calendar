//@ pragma UseQApplication
// The calendar app: `qs -p shell/calendar-app.qml`. Its own
// Quickshell process: a shell restart or crash never closes it, and it needs
// no Spectra: it talks to the calendar service and starts it when none
// answers. The shared kit comes from the QML kit (spectra-org/kit/qml) through the links in
// this directory. The app id is the Hyprland class (matches
// spectra-calendar.desktop); SPECTRA_CALENDAR_APP tells the calendar module
// it is the app.
//@ pragma Env QT_QPA_PLATFORMTHEME=gtk3
//@ pragma Env SPECTRA_CALENDAR_APP=1
//@ pragma AppId spectra-calendar
//@ pragma ShellId spectra-calendar
import Quickshell
import QtQuick

ShellRoot {
    LazyLoader {
        active: true
        source: "designs/" + (Quickshell.env("SPECTRA_DESIGN") || "minimal") + "/CalendarAppMain.qml"
    }
}

import Quickshell
import QtQuick
import "../../../../modules/calendar"
import "../.."
import ".."
import "../../../../core"

// The calendar as an app window: AppWindow titled "Spectra Calendar"
// (class spectra-calendar, the app's own app id) with the window content.
// Float opens it at CalendarLook.floatSize, at most CalendarLook.floatShare
// of the monitor. spectra:calendar while it is open: focused, it closes;
// else it comes to the current workspace and takes the focus. Esc never
// closes it. It opens again the way it was left (AppWindow memory:
// calendar/window.json in the state dir).
//   screen: the screen it opens on (sizes it)
AppWindow {
    id: win

    title: "Spectra Calendar"
    mode: CalendarApp.windowMode
    memory: Paths.stateDir + "/calendar/window.json"
    decorations: CalendarApp.decorations
    escCloses: false
    preferred: Qt.size(Math.round(Math.min(CalendarLook.floatSize.w, (screen?.width ?? CalendarLook.floatSize.w) * CalendarLook.floatShare)), Math.round(Math.min(CalendarLook.floatSize.h, (screen?.height ?? CalendarLook.floatSize.h) * CalendarLook.floatShare)))
    minimum: Qt.size(CalendarLook.windowMin.w, CalendarLook.windowMin.h)
    onCloseRequested: CalendarApp.close()

    Connections {
        target: CalendarApp

        function onWindowRaise() {
            win.hypr.raise();
        }
        function onWindowToggle() {
            if (win.hypr.focused || !win.hypr.found)
                CalendarApp.close();
            else
                win.hypr.raise();
        }
    }

    CalendarWindowContent {
        anchors.fill: parent
        focus: true
    }
}

pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell.Io
import QtQuick
import "../windows"

// The calendar window: its own Quickshell process like the music app
// (`qs -p shell/calendar-app.qml`, AppLink); AppWindowState
// does open/close/toggle. Data only. In the shell: the global
// spectra:calendar and `qs ipc call calendar toggle|open|close`; the
// launcher's Calendar row calls open(). In the app: IPC target
// `calendarapp` (also `quit`). Closing hides it with `[calendar.window]
// close = "hide"` (default) or ends the app ("quit").
//   enabled:    the shell has the calendar (the global does nothing else)
//   view:       the view it opens with the first time; sidebar: shown
AppWindowState {
    id: root

    name: "calendar"
    shortcut: "calendar"
    description: "Toggle the calendar window"
    conf: Calendar.info.app ?? ({})

    readonly property string view: ["day", "week", "month", "agenda", "year"].includes(conf.view) ? conf.view : "week"
    readonly property bool sidebar: conf.sidebar !== false

    IpcHandler {
        target: root.ipcTarget

        function toggle(): void {
            root.toggle();
        }
        function open(): void {
            root.open();
        }
        function close(): void {
            root.close();
        }
        function quit(): void {
            root.quit();
        }
    }
}

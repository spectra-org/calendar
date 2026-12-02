import Quickshell
import QtQuick
import "../../core"
import "../../modules/calendar"
import "calendar"

// The calendar app process's design root: the calendar in its app window.
// First makes sure it is the only app (CalendarApp.link.claim(): an older
// one is raised and this one quits). `close = "hide"` keeps the window and
// its state so reopening is instant; "quit" ends the process.
Scope {
    id: root

    property bool mine: false
    property bool wasOpen: false

    Connections {
        target: CalendarApp.link
        function onClaimed() {
            root.mine = true;
        }
    }

    readonly property bool open: CalendarApp.openOn !== ""
    // Made on the first open, then kept (hidden while closed).
    property bool made: false
    property string lastOn: ""

    LazyLoader {
        active: root.mine && root.made
        CalendarWindow {
            open: root.open
            screen: Quickshell.screens.find(s => s.name === root.lastOn) ?? Quickshell.screens[0]
        }
    }

    onOpenChanged: {
        if (open) {
            wasOpen = true;
            lastOn = CalendarApp.openOn;
            made = true;
        } else if (wasOpen && CalendarApp.closeMode === "quit")
            Qt.callLater(Qt.quit);
    }
    Component.onCompleted: {
        wasOpen = open;
        made = open;
        lastOn = CalendarApp.openOn;
        CalendarLink.autoStart = true;
        CalendarDesk.active = true;
        CalendarApp.link.claim();
    }
}

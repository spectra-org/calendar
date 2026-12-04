pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../blocks"
import ".."

// The calendar window's header, one row of Look.control.md controls in the
// main card: (narrow: the menu button for the sidebar) ‹ Today › as one
// pill, the title ("November 2026" and "week 47"; narrow the short one),
// a chip while sync fails or a screen is shared, the views (Day | Week |
// Month | Agenda; narrow: "Week ▾", a menu) and search (a button until
// used, then the field; /).
//   narrow, busy
//   host: the window content (openMenu)
//   focusSearch(): puts the keyboard into the search field
Item {
    id: head

    property bool narrow: false
    property bool busy: false
    property var host: null

    readonly property var views: [
        {
            key: "day",
            text: "Day"
        },
        {
            key: "week",
            text: "Week"
        },
        {
            key: "month",
            text: "Month"
        },
        {
            key: "agenda",
            text: "Agenda"
        }
    ]
    readonly property int current: CalendarDesk.query !== "" ? -1 : views.findIndex(v => v.key === CalendarDesk.view)
    readonly property bool searchOpen: CalendarDesk.query !== "" || field.focused || wantField
    readonly property var sync: CalendarAccounts.syncStatus
    readonly property bool trouble: !busy && (sync.kind === "error" || sync.kind === "offline")

    property bool wantField: false
    function focusSearch(): void {
        if (busy)
            return;
        wantField = true;
        Qt.callLater(() => field.forceActiveFocus());
    }
    function pick(key: string): void {
        field.text = "";
        CalendarDesk.clearSearch();
        CalendarDesk.setView(key);
    }
    // Esc in the field: the search ends, the keyboard goes back.
    signal done
    signal menuClicked

    implicitHeight: Look.control.md

    Row {
        id: left
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        IconButton {
            visible: head.narrow
            anchors.verticalCenter: parent.verticalCenter
            icon: "menu"
            accessibleName: "Sidebar"
            onClicked: head.menuClicked()
        }
        // ‹ Today ›: one pill.
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: nav.implicitWidth + 2 * Look.space.xs
            height: Look.control.md
            radius: Look.radiusFull
            color: Theme.surfaceContainerHigh

            Row {
                id: nav
                x: Look.space.xs
                anchors.verticalCenter: parent.verticalCenter

                IconButton {
                    anchors.verticalCenter: parent.verticalCenter
                    icon: "chevron_left"
                    kind: "plain"
                    size: "sm"
                    accessibleName: "Previous"
                    onClicked: CalendarDesk.step(-1)
                }
                Item {
                    anchors.verticalCenter: parent.verticalCenter
                    width: todayText.implicitWidth + 2 * Look.space.md
                    height: Look.control.sm

                    Accessible.role: Accessible.Button
                    Accessible.name: "Today"

                    Rectangle {
                        anchors.fill: parent
                        radius: Look.radiusFull
                        color: todayHover.hovered ? Qt.alpha(Theme.onSurface, Look.stateLayer.hover) : "transparent"
                    }
                    Label {
                        id: todayText
                        anchors.centerIn: parent
                        role: "bodyStrong"
                        text: "Today"
                    }
                    HoverHandler {
                        id: todayHover
                        cursorShape: Qt.PointingHandCursor
                    }
                    TapHandler {
                        onTapped: CalendarDesk.goToday()
                    }
                }
                IconButton {
                    anchors.verticalCenter: parent.verticalCenter
                    icon: "chevron_right"
                    kind: "plain"
                    size: "sm"
                    accessibleName: "Next"
                    onClicked: CalendarDesk.step(1)
                }
            }
        }
        Item {
            width: Look.space.xs
            height: 1
        }
        Label {
            id: title
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, right.x - left.x - x - Look.space.md)
            role: "headline"
            elide: Text.ElideRight
            text: CalendarDesk.query !== "" ? "Search" : head.narrow ? CalendarDesk.shortTitle : CalendarDesk.title
        }
        Label {
            anchors.baseline: title.baseline
            role: "caption"
            color: Theme.onSurfaceVariant
            visible: text !== "" && !head.narrow && title.width === title.implicitWidth && x + implicitWidth < right.x - left.x - Look.space.md
            text: CalendarDesk.query !== "" ? "" : CalendarDesk.subtitle
        }
    }

    Row {
        id: right
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Chip {
            visible: head.busy
            anchors.verticalCenter: parent.verticalCenter
            kind: "accent"
            icon: "screen_share"
            text: head.narrow ? "" : "Sharing · busy only"
        }
        Chip {
            visible: head.trouble
            anchors.verticalCenter: parent.verticalCenter
            kind: "surface"
            icon: CalendarFormat.syncIcon(head.sync)
            text: head.narrow ? "" : (head.sync.kind === "offline" ? "Offline" : "Not synced")
        }
        Segmented {
            visible: !head.narrow
            anchors.verticalCenter: parent.verticalCenter
            interactive: true
            options: head.views.map(v => ({
                        icon: "",
                        text: v.text
                    }))
            current: head.current
            onPicked: i => head.pick(head.views[i].key)
        }
        // Narrow: the view as a menu.
        Button {
            id: viewMenu
            visible: head.narrow
            anchors.verticalCenter: parent.verticalCenter
            kind: "tonal"
            icon: "expand_more"
            text: head.views[head.current]?.text ?? "View"
            onClicked: head.host?.openMenu(head.views.map(v => ({
                        key: v.key,
                        text: v.text,
                        icon: v.key === CalendarDesk.view ? "check" : ""
                    })), viewMenu, key => head.pick(key))
        }
        IconButton {
            visible: !head.busy && !head.searchOpen
            anchors.verticalCenter: parent.verticalCenter
            icon: "search"
            accessibleName: "Search events"
            onClicked: head.focusSearch()
        }
        Field {
            id: field
            visible: !head.busy && head.searchOpen
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(CalendarLook.search, head.width / 3)
            icon: "search"
            placeholder: "Search events"
            hint: CalendarDesk.searching ? "…" : text === "" && !focused ? "/" : ""
            onTextChanged: pause.restart()
            onAccepted: {
                pause.stop();
                CalendarDesk.search(text);
            }
            onFocusedChanged: {
                if (!focused)
                    head.wantField = false;
            }
            onKeyPressed: e => {
                if (e.key === Qt.Key_Escape) {
                    e.accepted = true;
                    pause.stop();
                    field.text = "";
                    CalendarDesk.clearSearch();
                    head.wantField = false;
                    head.done();
                }
            }
        }
    }

    // Searches as you type, after a short pause.
    Timer {
        id: pause
        interval: 250
        onTriggered: CalendarDesk.search(field.text)
    }
    Connections {
        target: CalendarDesk
        function onQueryChanged() {
            if (CalendarDesk.query === "" && field.text !== "")
                field.text = "";
        }
    }
}

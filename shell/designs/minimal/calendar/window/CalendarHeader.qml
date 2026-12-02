pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../blocks"
import ".."

// The calendar window's header: the sidebar button, ‹ › Today,
// the range as title ("November 2026", "Week 48 · 23 – 29 Nov"), then the
// search field (/), the views (Day | Week | Month | Agenda | Year).
// compact (the side pane is open): the search as a button until used.
// While a screen is shared: a "Sharing" chip instead of search.
//   compact, busy
//   focusSearch(): puts the keyboard into the search field
Item {
    id: head

    property bool compact: false
    property bool busy: false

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
        },
        {
            key: "year",
            text: "Year"
        }
    ]
    readonly property bool searchOpen: !compact || CalendarDesk.query !== "" || field.focused || wantField

    property bool wantField: false
    function focusSearch(): void {
        if (busy)
            return;
        wantField = true;
        Qt.callLater(() => field.forceActiveFocus());
    }
    // Esc in the field: the search ends, the keyboard goes back.
    signal done

    implicitHeight: Look.control.lg

    Row {
        id: left
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "menu"
            kind: "plain"
            accessibleName: CalendarDesk.sidebar ? "Hide the sidebar" : "Show the sidebar"
            onClicked: CalendarDesk.toggleSidebar()
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "chevron_left"
            accessibleName: "Previous"
            onClicked: CalendarDesk.step(-1)
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "chevron_right"
            accessibleName: "Next"
            onClicked: CalendarDesk.step(1)
        }
        Button {
            anchors.verticalCenter: parent.verticalCenter
            kind: "tonal"
            text: "Today"
            onClicked: CalendarDesk.goToday()
        }
        Item {
            width: Look.space.xs
            height: 1
        }
        Label {
            id: title
            anchors.verticalCenter: parent.verticalCenter
            role: "headline"
            text: CalendarDesk.query !== "" ? "Search" : CalendarDesk.title
        }
        Label {
            anchors.baseline: title.baseline
            role: "body"
            color: Theme.onSurfaceVariant
            visible: text !== "" && head.width > 1100
            text: CalendarDesk.query !== "" ? "" : CalendarDesk.subtitle
        }
    }

    Row {
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Chip {
            visible: head.busy
            anchors.verticalCenter: parent.verticalCenter
            kind: "accent"
            icon: "screen_share"
            text: "Sharing · busy only"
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
            width: CalendarLook.search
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
        Segmented {
            anchors.verticalCenter: parent.verticalCenter
            interactive: true
            options: head.views.map(v => ({
                        icon: "",
                        text: v.text
                    }))
            current: CalendarDesk.query !== "" ? -1 : head.views.findIndex(v => v.key === CalendarDesk.view)
            onPicked: i => {
                field.text = "";
                CalendarDesk.clearSearch();
                CalendarDesk.setView(head.views[i].key);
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

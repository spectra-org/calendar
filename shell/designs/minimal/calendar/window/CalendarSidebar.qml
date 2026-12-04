pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../blocks"
import ".."

// The calendar window's sidebar: New
// event, the mini month (dots: days with events; the shown day ringed; a
// click shows that day in the current view), then the calendars per
// account (CalendarSheetGroup: sync state, a switch per calendar, a
// right-click for Only this / Show all / Open in browser), Accounts (the
// accounts page) and, while sync fails, its state and Sync now at the
// foot. While a screen is shared:
// no calendars, no New event.
//   host:  the window content (openMenu)
//   busy:  a privacy is in force
Surface {
    id: side

    property var host: null
    property bool busy: false

    readonly property var accounts: {
        const out = [];
        for (const a of Calendar.info.accounts ?? []) {
            const cals = Calendar.legend.filter(c => c.account === a.name);
            if (cals.length > 0)
                out.push({
                    account: a,
                    calendars: cals
                });
        }
        return out;
    }

    readonly property var sync: CalendarAccounts.syncStatus
    readonly property bool trouble: sync.kind === "error" || sync.kind === "offline"

    width: CalendarLook.sidebar
    radius: Look.radiusLarge
    color: Theme.surface

    Column {
        id: top
        x: Look.space.md
        y: Look.space.md
        width: parent.width - 2 * Look.space.md
        spacing: Look.space.sm

        Button {
            width: parent.width
            icon: "add"
            text: "New event"
            enabled: Calendar.canAdd && !side.busy
            opacity: enabled ? 1 : Look.stateLayer.disabled
            onClicked: side.host?.newEvent()
        }

        // The mini month: its name, ‹ ›.
        Item {
            width: parent.width
            height: Look.control.md

            Label {
                x: Look.space.sm
                anchors.verticalCenter: parent.verticalCenter
                role: "bodyStrong"
                text: CalendarFormat.monthName(CalendarDesk.shown) + " " + CalendarFormat.year(CalendarDesk.shown)
            }
            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter

                IconButton {
                    icon: "chevron_left"
                    kind: "plain"
                    size: "sm"
                    accessibleName: "Previous month"
                    onClicked: CalendarDesk.goTo(C.addMonths(CalendarDesk.shown, -1))
                }
                IconButton {
                    icon: "chevron_right"
                    kind: "plain"
                    size: "sm"
                    accessibleName: "Next month"
                    onClicked: CalendarDesk.goTo(C.addMonths(CalendarDesk.shown, 1))
                }
            }
        }
        CalendarMonth {
            id: mini
            width: parent.width
            height: fullHeight
            shown: CalendarDesk.shown
            selected: CalendarDesk.shown
            showSelection: CalendarDesk.anchor !== ""
            selectionStyle: "ring"
            marks: "dots"
            rowHeight: CalendarLook.miniRow
            busy: side.busy
            onDayClicked: day => CalendarDesk.openDay(day, "")
        }
    }

    Rectangle {
        id: rule
        anchors.top: top.bottom
        anchors.topMargin: Look.space.md
        x: Look.space.md
        width: parent.width - 2 * Look.space.md
        height: Look.stroke.hairline
        color: Look.surfaceColor("highest")
    }

    // The calendars (the section header, then a group per account).
    Label {
        id: calHead
        anchors.top: rule.bottom
        anchors.topMargin: Look.space.md
        x: Look.space.md + Look.space.sm
        role: "label"
        color: Theme.onSurfaceVariant
        font.capitalization: Font.AllUppercase
        font.letterSpacing: 0.5
        text: "Calendars"
    }
    StyledFlickable {
        id: flick
        visible: !side.busy
        anchors.top: calHead.bottom
        anchors.topMargin: Look.space.xs
        anchors.bottom: accountsRow.top
        anchors.bottomMargin: Look.space.sm
        x: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        contentHeight: groups.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        clip: true

        Column {
            id: groups
            width: flick.width
            spacing: Look.space.sm

            Repeater {
                model: side.accounts

                CalendarSheetGroup {
                    required property var modelData
                    width: groups.width
                    account: modelData.account
                    calendars: modelData.calendars
                    month: CalendarDesk.shown
                    host: side.host
                }
            }
        }
    }
    Row {
        visible: side.busy
        anchors.top: calHead.bottom
        anchors.topMargin: Look.space.sm
        x: Look.space.md + Look.space.sm
        spacing: Look.space.sm

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: "visibility_off"
            size: Look.icon.sm
            color: Theme.outline
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: "Hidden while sharing"
        }
    }

    // Accounts: the accounts page in the main area;
    // its state in a word ("1 problem", "Syncing", "Offline").
    ListRow {
        id: accountsRow
        anchors.bottom: foot.top
        anchors.bottomMargin: Look.space.xs
        x: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        selected: CalendarDesk.page === "accounts"
        Accessible.name: "Accounts"
        onClicked: CalendarDesk.page = CalendarDesk.page === "accounts" ? "" : "accounts"

        Icon {
            id: accountsIcon
            x: Look.space.md
            anchors.verticalCenter: parent.verticalCenter
            name: "manage_accounts"
            size: Look.icon.md
            color: accountsRow.fgVariant
        }
        Label {
            anchors.left: accountsIcon.right
            anchors.leftMargin: Look.space.md
            anchors.verticalCenter: parent.verticalCenter
            role: "bodyStrong"
            color: accountsRow.fg
            text: "Accounts"
        }
        Label {
            anchors.right: parent.right
            anchors.rightMargin: Look.space.md
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            color: CalendarAccounts.problems.length > 0 ? Theme.error : accountsRow.fgVariant
            text: CalendarAccounts.note
        }
    }

    // The foot while sync fails: the state, Sync now (else nothing;
    // Ctrl+R syncs).
    Item {
        id: foot
        visible: side.trouble && !side.busy
        anchors.bottom: parent.bottom
        anchors.bottomMargin: visible ? Look.space.sm : 0
        x: Look.space.md
        width: parent.width - 2 * Look.space.md
        height: visible ? Look.control.md : 0

        Row {
            x: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.sm

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: CalendarFormat.syncIcon(CalendarAccounts.syncStatus)
                size: Look.icon.sm
                color: CalendarAccounts.syncStatus.kind === "error" ? Theme.error : Theme.outline
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "caption"
                color: Theme.onSurfaceVariant
                text: CalendarFormat.syncText(CalendarAccounts.syncStatus)
            }
        }
        IconButton {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            icon: "sync"
            kind: "plain"
            size: "sm"
            accessibleName: "Sync now"
            onClicked: CalendarLink.send({
                type: "calendar_sync"
            })
        }
    }
}

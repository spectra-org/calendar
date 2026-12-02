pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// The widget card's header: the month or week title, the "sharing" chip
// while busy, (L) the view switch, Calendars, "+", ‹ ›, Today and the
// browser button.
//   card: the CalendarWidgetContent it belongs to
Item {
    id: header

    required property var card

    height: Look.control.sm

    Row {
        id: titleRow
        anchors.verticalCenter: parent.verticalCenter
        width: controls.x - Look.space.sm
        spacing: Look.space.sm
        clip: true

        Label {
            id: titleText
            anchors.verticalCenter: parent.verticalCenter
            role: "headline"
            // S with the editing buttons and a count: the short month name.
            text: header.card.view === "week" ? CalendarFormat.weekRange(header.card.weekFirst) : header.card.narrow && calsButton.visible ? Qt.formatDate(C.toDate(header.card.shown), "MMM") : CalendarFormat.monthName(header.card.view === "days" ? header.card.weekFirst : header.card.shown)
        }
        Label {
            anchors.baseline: titleText.baseline
            visible: (header.card.layout !== "s" || header.card.view === "week" || header.card.view === "days") && titleText.implicitWidth + implicitWidth + titleRow.spacing <= titleRow.width
            role: "body"
            tabular: true
            color: Theme.outline
            text: (header.card.view === "week" || header.card.view === "days") ? "week " + C.isoWeek(header.card.weekFirst) : CalendarFormat.year(header.card.shown)
        }
    }

    Row {
        id: controls
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        // Busy: sharing.
        Rectangle {
            visible: header.card.busy && header.card.shareChip
            anchors.verticalCenter: parent.verticalCenter
            width: shareRow.implicitWidth + 2 * Look.space.md
            height: Look.control.sm - Look.space.sm
            radius: height / 2
            color: Qt.alpha(Theme.error, CalendarLook.tint)

            Row {
                id: shareRow
                anchors.centerIn: parent
                spacing: Look.space.xs

                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: "screen_share"
                    size: Look.icon.sm
                    color: Theme.error
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    role: "caption"
                    color: Theme.error
                    text: "sharing"
                }
            }
        }
        Segmented {
            visible: header.card.large
            anchors.verticalCenter: parent.verticalCenter
            width: CalendarLook.switchWidth
            equal: true
            interactive: true
            options: header.card.views
            current: header.card.views.findIndex(v => v.key === header.card.view)
            onPicked: i => Calendar.pickView(header.card.views[i].key, header.card.expanded)
        }
        // The calendars sheet. "Calendars" at L,
        // the shown count while some are hidden ("3/4"),
        // else the icon alone.
        Button {
            id: calsButton
            readonly property string count: header.card.shownCount < header.card.legend.length ? header.card.shownCount + "/" + header.card.legend.length : ""
            visible: header.card.sheetMode && header.card.legend.length > 0 && (header.card.large || count !== "")
            anchors.verticalCenter: parent.verticalCenter
            kind: header.card.sheetOpen ? "filled" : "tonal"
            size: "sm"
            icon: "layers"
            text: header.card.large ? "Calendars" + (count !== "" ? " " + count : "") : count
            onClicked: Calendar.toggleSheet(header.card.screenName)
        }
        IconButton {
            visible: header.card.sheetMode && header.card.legend.length > 0 && !calsButton.visible
            anchors.verticalCenter: parent.verticalCenter
            kind: header.card.sheetOpen ? "filled" : "tonal"
            icon: "layers"
            size: "sm"
            accessibleName: "Calendars"
            onClicked: Calendar.toggleSheet(header.card.screenName)
        }
        // Quick add.
        IconButton {
            visible: header.card.canAdd
            anchors.verticalCenter: parent.verticalCenter
            kind: header.card.quickOpen ? "filled" : "tonal"
            icon: "add"
            size: "sm"
            accessibleName: "Add an event"
            onClicked: Calendar.toggleQuick(header.card.screenName)
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "chevron_left"
            size: "sm"
            accessibleName: "Back"
            onClicked: Calendar.step(header.card.view, -1)
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "chevron_right"
            size: "sm"
            accessibleName: "Forward"
            onClicked: Calendar.step(header.card.view, 1)
        }
        Button {
            visible: !header.card.busy && !header.card.narrow
            anchors.verticalCenter: parent.verticalCenter
            kind: "tonal"
            size: "sm"
            icon: "today"
            text: "Today"
            onClicked: Calendar.goToday()
        }
        // S with the editing buttons: Today as an icon.
        IconButton {
            visible: !header.card.busy && header.card.narrow
            anchors.verticalCenter: parent.verticalCenter
            icon: "today"
            size: "sm"
            accessibleName: "Today"
            onClicked: Calendar.goToday()
        }
        // Open in browser: the first account's web calendar. Not while
        // sharing.
        IconButton {
            visible: !header.card.busy && !header.card.narrow && CalendarAccounts.webUrl("") !== ""
            anchors.verticalCenter: parent.verticalCenter
            icon: "open_in_new"
            size: "sm"
            accessibleName: "Open in browser"
            onClicked: CalendarAccounts.openWebFor("")
        }
    }
}

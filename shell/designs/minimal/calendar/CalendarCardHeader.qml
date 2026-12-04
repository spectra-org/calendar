pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// The widget card's header, one row of Look.control.sm controls: the title
// (Agenda: the day; Week: the days shown; Month: the month), a chip while
// something is wrong (sync failed, offline) or a screen is shared, ‹ › in
// Week and Month, the view switch as three icons, and the ⋯ menu (Today,
// Calendars, Add event, Open the window, Open in browser).
//   card: the CalendarWidgetContent it belongs to
Item {
    id: header

    required property var card

    readonly property bool small: card.layout === "s" && !card.expanded
    readonly property bool stepping: card.view === "week" || card.view === "month" || card.view === "days"
    readonly property var sync: CalendarAccounts.syncStatus
    readonly property bool trouble: !card.busy && (sync.kind === "error" || sync.kind === "offline")

    function title(): string {
        const c = header.card;
        if (c.view === "week")
            return CalendarFormat.dayRange(c.stripFirst, C.addDays(c.stripFirst, c.stripDays - 1));
        if (c.view === "days")
            return CalendarFormat.weekRange(c.weekFirst);
        if (c.view === "month")
            return CalendarFormat.monthName(c.shown) + (header.small ? "" : " " + CalendarFormat.year(c.shown));
        return Qt.formatDate(C.toDate(c.shown), header.small ? "ddd d MMM" : "ddd d MMMM");
    }

    function openMore(anchor: Item): void {
        const c = header.card;
        const items = [];
        if (c.shown !== Calendar.today && !c.busy)
            items.push({
                key: "today",
                text: "Today",
                icon: "today"
            });
        if (c.sheetMode && c.legend.length > 0)
            items.push({
                key: "cals",
                text: "Calendars" + (c.shownCount < c.legend.length ? " " + c.shownCount + "/" + c.legend.length : ""),
                icon: "layers"
            });
        if (c.canAdd)
            items.push({
                key: "add",
                text: "Add event",
                icon: "add"
            });
        items.push({
            key: "window",
            text: "Open calendar",
            icon: "calendar_month"
        });
        if (!c.busy && CalendarAccounts.webUrl("") !== "")
            items.push({
                key: "web",
                text: "Open in browser",
                icon: "open_in_new"
            });
        c.openMenu(items, anchor, key => {
            if (key === "today")
                Calendar.goToday();
            else if (key === "cals")
                Calendar.toggleSheet(c.screenName);
            else if (key === "add")
                Calendar.toggleQuick(c.screenName);
            else if (key === "window")
                CalendarApp.open();
            else if (key === "web")
                CalendarAccounts.openWebFor("");
        });
    }

    height: Look.control.sm

    Label {
        id: titleText
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(implicitWidth, controls.x - Look.space.sm)
        role: "headline"
        elide: Text.ElideRight
        text: header.title()
    }

    Row {
        id: controls
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs

        Chip {
            visible: header.card.busy && header.card.shareChip
            anchors.verticalCenter: parent.verticalCenter
            height: Look.control.sm - Look.space.xs
            kind: "surface"
            icon: "screen_share"
            text: header.small ? "" : "sharing"
        }
        Chip {
            visible: header.trouble
            anchors.verticalCenter: parent.verticalCenter
            height: Look.control.sm - Look.space.xs
            kind: "surface"
            icon: CalendarFormat.syncIcon(header.sync)
            text: header.small ? "" : (header.sync.kind === "offline" ? "offline" : "not synced")
        }
        IconButton {
            visible: header.stepping
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "chevron_left"
            size: "sm"
            accessibleName: "Back"
            onClicked: Calendar.step(header.card.view, -1, header.card.stripDays)
        }
        IconButton {
            visible: header.stepping
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "chevron_right"
            size: "sm"
            accessibleName: "Forward"
            onClicked: Calendar.step(header.card.view, 1, header.card.stripDays)
        }
        Item {
            visible: header.stepping
            width: Look.space.xs
            height: 1
        }
        CalendarIconSwitch {
            anchors.verticalCenter: parent.verticalCenter
            options: header.card.views
            current: header.card.views.findIndex(v => v.key === header.card.view)
            onPicked: i => Calendar.pickView(header.card.views[i].key, header.card.expanded)
        }
        IconButton {
            id: more
            anchors.verticalCenter: parent.verticalCenter
            kind: header.card.sheetOpen || header.card.quickOpen ? "tonal" : "plain"
            icon: "more_vert"
            size: "sm"
            accessibleName: "More"
            onClicked: header.openMore(more)
        }
    }
}

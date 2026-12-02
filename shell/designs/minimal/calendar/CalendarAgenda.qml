pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// The next days with events from `from` (empty days
// skipped), a header per day ("Today", "Tomorrow", the weekday), compact
// rows; today's events that are over fold into "3 earlier" (a click
// unfolds), the next one says "in 20 min". Scrolls when it does not fit.
//   from:       the first day
//   look, busy: as CalendarEventRow
//   ringedId:   the event whose popover is open
//   shareMark:  as CalendarEventRow
//   eventClicked(ev, item)
Item {
    id: agenda

    property string from: Calendar.today
    property string look: "quiet"
    property bool busy: false
    property string ringedId: ""
    property string shareMark: CalendarShares.sharedMark

    signal eventClicked(var ev, Item item)

    property bool unfolded: false

    readonly property var nextEv: Calendar.eventsOn(Calendar.today).find(e => !e.all_day && e.t0 > Calendar.nowMs) ?? null
    readonly property var items: {
        const out = [];
        for (const day of C.days(from, Calendar.agendaDays)) {
            let evs = Calendar.eventsOn(day);
            if (evs.length === 0)
                continue;
            out.push({
                kind: "head",
                day: day
            });
            const allDay = evs.filter(e => e.all_day);
            let timed = evs.filter(e => !e.all_day);
            for (const e of allDay)
                out.push({
                    kind: "row",
                    ev: e,
                    day: day
                });
            if (day === Calendar.today && !unfolded) {
                const past = timed.filter(e => Calendar.isPast(e));
                if (past.length > 0) {
                    out.push({
                        kind: "earlier",
                        n: past.length
                    });
                    timed = timed.filter(e => !past.includes(e));
                }
            }
            for (const e of timed)
                out.push({
                    kind: "row",
                    ev: e,
                    day: day
                });
        }
        return out;
    }
    // The share marks line up in a column once one row is shared.
    readonly property bool anyShared: !busy && shareMark !== "off" && items.some(i => i.kind === "row" && CalendarShares.eventShared(i.ev) !== null)

    function headTitle(day: string): string {
        const d = C.diffDays(Calendar.today, day);
        if (d === 0)
            return "Today";
        if (d === 1)
            return "Tomorrow";
        return Qt.formatDate(C.toDate(day), "dddd");
    }

    StyledFlickable {
        id: flick
        anchors.fill: parent
        contentHeight: column.height
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Column {
            id: column
            width: flick.width
            spacing: Look.space.xs

            Label {
                visible: agenda.items.length === 0
                role: "bodySmall"
                color: Theme.outline
                text: "Nothing in the next " + Calendar.agendaDays + " days"
            }

            Repeater {
                model: agenda.items

                Item {
                    id: entry
                    required property var modelData
                    required property int index
                    readonly property string kind: modelData.kind
                    width: column.width
                    height: kind === "row" ? rowItem.implicitHeight : kind === "head" ? headRow.implicitHeight + (index > 0 ? Look.space.sm : 0) : Look.space.xl

                    Row {
                        id: headRow
                        visible: entry.kind === "head"
                        anchors.bottom: parent.bottom
                        x: Look.stroke.ring
                        spacing: Look.space.sm

                        Label {
                            anchors.baseline: headDate.baseline
                            role: "label"
                            color: entry.modelData.day === Calendar.today ? Theme.primary : Theme.onSurface
                            text: entry.kind === "head" ? agenda.headTitle(entry.modelData.day) : ""
                        }
                        Label {
                            id: headDate
                            role: "caption"
                            color: Theme.outline
                            text: entry.kind === "head" ? (C.diffDays(Calendar.today, entry.modelData.day) < 2 ? CalendarFormat.dayShort(entry.modelData.day) : Qt.formatDate(C.toDate(entry.modelData.day), "d MMM")) : ""
                        }
                    }

                    CalendarEventRow {
                        id: rowItem
                        visible: entry.kind === "row"
                        width: parent.width
                        ev: entry.modelData.ev ?? null
                        day: entry.modelData.day ?? ""
                        look: agenda.look
                        busy: agenda.busy
                        compact: true
                        shareMark: agenda.shareMark
                        shareColumn: agenda.anyShared
                        showNext: agenda.nextEv !== null && (entry.modelData.ev?.id ?? "") === agenda.nextEv.id
                        ringed: agenda.ringedId !== "" && (entry.modelData.ev?.id ?? "") === agenda.ringedId
                        onClicked: agenda.eventClicked(entry.modelData.ev, rowItem)
                    }

                    Row {
                        visible: entry.kind === "earlier"
                        anchors.verticalCenter: parent.verticalCenter
                        x: Look.space.sm
                        spacing: Look.space.xs

                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: "expand_more"
                            size: Look.icon.sm
                            color: Theme.outline
                        }
                        Label {
                            anchors.verticalCenter: parent.verticalCenter
                            role: "caption"
                            color: Theme.outline
                            text: (entry.modelData.n ?? 0) + " earlier"
                        }
                    }
                    MouseArea {
                        visible: entry.kind === "earlier"
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: agenda.unfolded = true
                    }
                }
            }
        }
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// The next days with events from `from` (empty days
// skipped), a header per day ("Today", "Tomorrow", the weekday), flat rows;
// today's events that are over fold into "3 done" on today's header (a
// click unfolds), the red now line before the next one, which says "in 20
// min". Scrolls when it does not fit: the end fades while there is more
// (CalendarListEnd), the list ends in "Nothing after <day>".
//   from:       the first day
//   days:       how many days it covers
//   compact:    one-line rows (the widget); else time and end, calendar and
//               place under the title (the window)
//   fade:       the card colour (the end's fade)
//   look, busy: as CalendarEventRow
//   ringedId:   the event whose popover is open
//   shareMark:  as CalendarEventRow
//   eventClicked(ev, item)
Item {
    id: agenda

    property string from: Calendar.today
    property int days: Calendar.agendaDays
    property bool compact: true
    property color fade: Look.surfaceColor("normal")
    // Gallery: opens scrolled to the end.
    property bool startAtEnd: false
    property string look: "quiet"
    property bool busy: false
    property string ringedId: ""
    property string shareMark: CalendarShares.sharedMark

    signal eventClicked(var ev, Item item)

    property bool unfolded: false

    readonly property var nextEv: Calendar.eventsOn(Calendar.today).find(e => !e.all_day && e.t0 > Calendar.nowMs) ?? null
    readonly property var items: {
        const out = [];
        for (const day of C.days(from, days)) {
            let evs = Calendar.eventsOn(day);
            if (evs.length === 0)
                continue;
            const isToday = day === Calendar.today;
            const allDay = evs.filter(e => e.all_day);
            let timed = evs.filter(e => !e.all_day);
            const done = isToday ? timed.filter(e => Calendar.isPast(e)) : [];
            out.push({
                kind: "head",
                day: day,
                done: done.length
            });
            for (const e of allDay)
                out.push({
                    kind: "row",
                    ev: e,
                    day: day
                });
            if (isToday && !unfolded)
                timed = timed.filter(e => !done.includes(e));
            let nowPlaced = !isToday;
            for (const e of timed) {
                if (!nowPlaced && e.t0 > Calendar.nowMs) {
                    out.push({
                        kind: "now"
                    });
                    nowPlaced = true;
                }
                out.push({
                    kind: "row",
                    ev: e,
                    day: day
                });
            }
            if (!nowPlaced)
                out.push({
                    kind: "now"
                });
        }
        if (out.length > 0)
            out.push({
                kind: "end"
            });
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
        onContentHeightChanged: {
            if (agenda.startAtEnd)
                contentY = Math.max(0, contentHeight - height);
        }

        Column {
            id: column
            width: flick.width
            spacing: Look.space.xs

            Label {
                visible: agenda.items.length === 0
                role: "bodySmall"
                color: Theme.outline
                text: "Nothing in the next " + agenda.days + " days"
            }

            Repeater {
                model: agenda.items

                Item {
                    id: entry
                    required property var modelData
                    required property int index
                    readonly property string kind: modelData.kind
                    width: column.width
                    height: kind === "row" ? rowItem.implicitHeight : kind === "head" ? headRow.implicitHeight + (index > 0 ? Look.space.sm : 0) : kind === "now" ? Look.space.md : Look.control.sm

                    // "3 done": today's events that are over (a click
                    // folds or unfolds them).
                    Label {
                        visible: entry.kind === "head" && (entry.modelData.done ?? 0) > 0
                        anchors.right: parent.right
                        anchors.rightMargin: Look.space.sm
                        anchors.bottom: parent.bottom
                        role: "caption"
                        color: Theme.outline
                        text: (entry.modelData.done ?? 0) + " done"

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: agenda.unfolded = !agenda.unfolded
                        }
                    }
                    Row {
                        id: headRow
                        visible: entry.kind === "head"
                        anchors.bottom: parent.bottom
                        x: Look.space.xs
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
                        compact: agenda.compact
                        shareMark: agenda.shareMark
                        shareColumn: agenda.anyShared
                        showNext: agenda.nextEv !== null && (entry.modelData.ev?.id ?? "") === agenda.nextEv.id
                        ringed: agenda.ringedId !== "" && (entry.modelData.ev?.id ?? "") === agenda.ringedId
                        onClicked: agenda.eventClicked(entry.modelData.ev, rowItem)
                    }

                    // The now line.
                    Row {
                        visible: entry.kind === "now"
                        anchors.verticalCenter: parent.verticalCenter
                        x: Look.space.sm
                        width: parent.width - x
                        spacing: Look.space.xs

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Look.space.sm
                            height: width
                            radius: width / 2
                            color: Theme.error
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - Look.space.sm - parent.spacing
                            height: Look.stroke.ring
                            radius: height / 2
                            color: Theme.error
                        }
                    }
                    // The end of the list.
                    Label {
                        visible: entry.kind === "end"
                        anchors.verticalCenter: parent.verticalCenter
                        x: Look.space.sm
                        role: "caption"
                        color: Theme.outline
                        text: "Nothing after " + Qt.formatDate(C.toDate(C.addDays(agenda.from, agenda.days - 1)), "ddd d MMM")
                    }
                }
            }
        }
    }

    CalendarListEnd {
        flick: flick
        fade: agenda.fade
    }
}

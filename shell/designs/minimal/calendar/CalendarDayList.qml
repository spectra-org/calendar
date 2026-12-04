pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The events of one day: the list beside the month, and under the
// week strip. All-day first, then by time; on today the red now line
// sits before the next event and what is over fades (or, `foldPast`, folds:
// "3 done" in the header, or a "3 earlier" row without one; a click
// unfolds). Scrolls when it does not fit, ending in a fade while there is
// more (CalendarListEnd).
//   day:        "YYYY-MM-DD"
//   look, busy: as CalendarEventRow
//   header:     the day's title and count above the list
//   countLeft:  the count says "7 events · 4 left" (today)
//   foldPast, showNext: see above; showNext marks the next one "in 20 min"
//   ringedId:   the event whose popover is open
//   shareMark:  as CalendarEventRow
//   fade:       the card colour (the end's fade)
//   eventClicked(ev, item): a row was clicked
Item {
    id: list

    property string day: Calendar.today
    property string look: "quiet"
    property bool busy: false
    property bool header: true
    property bool countLeft: false
    property bool foldPast: false
    property bool showNext: false
    property string ringedId: ""
    property string shareMark: CalendarShares.sharedMark
    property color fade: Look.surfaceColor("normal")

    signal eventClicked(var ev, Item item)

    property bool unfolded: false
    onDayChanged: unfolded = false

    readonly property var evs: Calendar.eventsOn(day)
    readonly property bool isToday: day === Calendar.today
    readonly property var nextEv: isToday ? (evs.find(e => !e.all_day && e.t0 > Calendar.nowMs) ?? null) : null
    readonly property var items: {
        const out = [];
        for (const e of evs) {
            if (e.all_day)
                out.push({
                    kind: "row",
                    ev: e
                });
        }
        let timed = evs.filter(e => !e.all_day);
        const past = isToday ? timed.filter(e => Calendar.isPast(e)) : [];
        if (foldPast && !unfolded && past.length > 0) {
            if (!header)
                out.push({
                    kind: "earlier",
                    n: past.length
                });
            timed = timed.filter(e => !past.includes(e));
        }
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
                ev: e
            });
        }
        if (!nowPlaced && timed.length > 0)
            out.push({
                kind: "now"
            });
        return out;
    }
    // The share marks line up in a column once one row is shared.
    readonly property bool anyShared: !busy && shareMark !== "off" && evs.some(e => CalendarShares.eventShared(e) !== null)

    // The day and its count; folded: "3 done · 3 left" (a click unfolds).
    Item {
        id: head
        visible: list.header
        width: parent.width
        height: list.header ? countLabel.implicitHeight + Look.space.xs : 0

        Label {
            anchors.baseline: countLabel.baseline
            width: parent.width - countLabel.implicitWidth - Look.space.sm
            role: "label"
            elide: Text.ElideRight
            text: CalendarFormat.dayTitle(list.day)
        }
        Label {
            id: countLabel
            readonly property int done: list.isToday ? list.evs.filter(e => !e.all_day && Calendar.isPast(e)).length : 0
            anchors.right: parent.right
            role: "caption"
            color: Theme.outline
            text: {
                const n = list.evs.length;
                if (n === 0)
                    return "no events";
                if (list.foldPast && done > 0)
                    return done + " done · " + Calendar.todayLeft.length + " left";
                const s = n + (n === 1 ? " event" : " events");
                return list.countLeft && list.isToday ? s + " · " + Calendar.todayLeft.length + " left" : s;
            }

            MouseArea {
                anchors.fill: parent
                enabled: list.foldPast && countLabel.done > 0
                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: list.unfolded = !list.unfolded
            }
        }
    }

    StyledFlickable {
        id: flick
        anchors.top: head.bottom
        anchors.topMargin: list.header ? Look.space.sm : 0
        anchors.bottom: parent.bottom
        width: parent.width
        contentHeight: column.height
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Column {
            id: column
            width: flick.width
            spacing: Look.space.xs

            Label {
                visible: list.evs.length === 0
                role: "bodySmall"
                color: Theme.outline
                text: "Nothing on this day"
            }

            Repeater {
                model: list.items

                Item {
                    id: entry
                    required property var modelData
                    width: column.width
                    height: modelData.kind === "row" ? rowItem.implicitHeight : modelData.kind === "now" ? Look.space.md : Look.space.xl

                    CalendarEventRow {
                        id: rowItem
                        visible: entry.modelData.kind === "row"
                        width: parent.width
                        ev: entry.modelData.ev ?? null
                        day: list.day
                        look: list.look
                        busy: list.busy
                        shareMark: list.shareMark
                        shareColumn: list.anyShared
                        showNext: list.showNext && list.nextEv !== null && (entry.modelData.ev?.id ?? "") === list.nextEv.id
                        ringed: list.ringedId !== "" && (entry.modelData.ev?.id ?? "") === list.ringedId
                        onClicked: list.eventClicked(entry.modelData.ev, rowItem)
                    }

                    // The now line: a dot, the time, a line.
                    Row {
                        visible: entry.modelData.kind === "now"
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width
                        spacing: Look.space.xs + Look.stroke.ring

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Look.space.sm
                            height: width
                            radius: width / 2
                            color: Theme.error
                        }
                        Label {
                            id: nowTime
                            anchors.verticalCenter: parent.verticalCenter
                            role: "caption"
                            tabular: true
                            color: Theme.error
                            text: CalendarFormat.minute(Calendar.nowMinute)
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - Look.space.sm - nowTime.width - 2 * parent.spacing
                            height: Look.stroke.ring
                            radius: height / 2
                            color: Theme.error
                        }
                    }

                    // "3 earlier": unfolds what is over.
                    Row {
                        visible: entry.modelData.kind === "earlier"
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
                        visible: entry.modelData.kind === "earlier"
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: list.unfolded = true
                    }
                }
            }
        }
    }

    CalendarListEnd {
        flick: flick
        fade: list.fade
    }
}

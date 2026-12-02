pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// Seven days on a time axis. Day
// names and dates on top
// (today in primary), an all-day row (multi-day events one bar across their
// days), then the hours (CalendarLook.hour each, scrolling), from an hour
// before now (other weeks: from 08:00): events as
// blocks in their calendar colour, overlaps side by side, the red now line
// (strong on today). Busy: grey blocks with the time only. A click on a
// block emits eventClicked(ev, item).
//   shown:      any day of the week shown (days < 7: the first day shown)
//   days:       how many days (7: the week; 1: the window's Day view)
//   hourHeight: px per hour (default CalendarLook.hour)
//   look, busy: as CalendarEventRow (blocks are filled in every look)
//   ringedId:   the event whose popover is open
//   canCreate:  a drag on empty time creates an event
//   ghost:      the new event's draft while its title is asked (or null)
//   shareMark:  "end" (top-right corner of blocks, right end of all-day
//               chips) | "marker" (the glyph before the title) | "off";
//               only on blocks and chips CalendarLook.weekShareMin wide
Item {
    id: week

    property string shown: Calendar.today
    property int days: 7
    property int hourHeight: CalendarLook.hour
    property string look: "quiet"
    property bool busy: false
    property string ringedId: ""
    property string shareMark: CalendarShares.sharedMark
    // A drag on empty time creates (createRequested); the new
    // event shows as a ghost while its title is asked.
    property bool canCreate: false
    property var ghost: null

    signal eventClicked(var ev, Item item)
    signal createRequested(string day, int sm, int em, Item item)

    readonly property string first: days === 7 ? C.weekOf(shown, Calendar.weekStart) : shown
    readonly property var weekDays: C.days(first, days)
    readonly property int todayCol: weekDays.indexOf(Calendar.today)
    readonly property real colW: (width - CalendarLook.axis) / days
    readonly property int hourH: hourHeight
    readonly property int chipH: Look.icon.md
    readonly property var allDay: C.spans(Calendar.byDay, weekDays, e => e.all_day).filter(s => s.row < 2)
    readonly property int allDayRows: allDay.reduce((n, s) => Math.max(n, s.row + 1), 0)

    // On the week with today: an hour before now at the top; else 08:00.
    function scrollHome(): void {
        const startMin = todayCol >= 0 ? Calendar.nowMinute - 60 : 8 * 60;
        flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, startMin / 60 * hourH));
    }
    onFirstChanged: Qt.callLater(scrollHome)
    Component.onCompleted: Qt.callLater(scrollHome)

    Row {
        id: head
        x: CalendarLook.axis

        Repeater {
            model: week.weekDays

            Column {
                id: dayHead
                required property string modelData
                required property int index
                readonly property bool isToday: modelData === Calendar.today
                width: week.colW
                spacing: Look.stroke.ring

                Label {
                    anchors.horizontalCenter: parent.horizontalCenter
                    role: "caption"
                    color: dayHead.isToday ? Theme.primary : Theme.outline
                    text: CalendarFormat.weekdayShort(dayHead.modelData)
                }
                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: CalendarLook.dayNumber - Look.space.xs
                    height: width
                    radius: width / 2
                    color: dayHead.isToday ? Theme.primary : "transparent"

                    Label {
                        anchors.centerIn: parent
                        role: "bodyStrong"
                        tabular: true
                        color: dayHead.isToday ? Theme.onPrimary : Theme.onSurface
                        text: parseInt(dayHead.modelData.slice(8), 10)
                    }
                }
            }
        }
    }

    // The all-day row.
    Item {
        id: allDayRow
        anchors.top: head.bottom
        anchors.topMargin: Look.space.xs
        width: parent.width
        height: week.allDayRows > 0 ? week.allDayRows * (week.chipH + Look.stroke.ring) + Look.space.xs : 0
        visible: week.allDayRows > 0

        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            color: Theme.outline
            text: "all day"
        }

        Repeater {
            model: week.allDay

            Rectangle {
                id: chip
                required property var modelData
                readonly property color hue: CalendarFormat.eventColor(modelData.ev, week.busy)
                readonly property var shared: !week.busy && week.shareMark !== "off" && width >= CalendarLook.weekShareMin ? CalendarShares.eventShared(modelData.ev) : null
                x: CalendarLook.axis + modelData.col * week.colW + Look.stroke.ring
                y: modelData.row * (week.chipH + Look.stroke.ring)
                width: modelData.span * week.colW - 2 * Look.stroke.ring
                height: week.chipH
                radius: CalendarLook.blockRadius
                color: week.busy ? Look.surfaceColor("highest") : hue
                border.width: (modelData.ev.id === week.ringedId) ? Look.stroke.ring : 0
                border.color: Theme.primary

                Row {
                    x: Look.space.sm
                    width: parent.width - 2 * Look.space.sm
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !week.busy && chip.width >= CalendarLook.weekTitleMin
                    spacing: Look.stroke.ring

                    Icon {
                        id: chipLead
                        visible: chip.shared !== null && week.shareMark === "marker"
                        anchors.verticalCenter: chipTitle.verticalCenter
                        name: CalendarShares.sharedIcon(chip.shared)
                        size: Look.icon.sm
                        filled: true
                        color: Look.onColour(chip.color)
                    }
                    Label {
                        id: chipTitle
                        width: Math.min(implicitWidth, parent.width - (chipLead.visible ? chipLead.width + parent.spacing : 0) - (chipShare.visible ? chipShare.width + parent.spacing : 0))
                        role: "label"
                        color: Look.onColour(chip.color)
                        elide: Text.ElideRight
                        text: chip.modelData.ev.title ?? ""
                    }
                }
                // end: at the chip's right end.
                Icon {
                    id: chipShare
                    visible: chip.shared !== null && week.shareMark === "end" && chip.width >= CalendarLook.weekTitleMin
                    anchors.right: parent.right
                    anchors.rightMargin: Look.space.xs
                    anchors.verticalCenter: parent.verticalCenter
                    name: CalendarShares.sharedIcon(chip.shared)
                    size: Look.icon.sm
                    filled: true
                    color: Look.onColour(chip.color)
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: week.eventClicked(chip.modelData.ev, chip)
                }
            }
        }
    }

    Rectangle {
        id: rule
        anchors.top: allDayRow.bottom
        anchors.topMargin: Look.space.xs
        width: parent.width
        height: Look.stroke.hairline
        color: Look.surfaceColor("high")
    }

    StyledFlickable {
        id: flick
        anchors.top: rule.bottom
        anchors.bottom: parent.bottom
        width: parent.width
        contentHeight: 24 * week.hourH + Look.space.sm
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        // Taller (a dock panel fills): never past the day's end.
        onHeightChanged: contentY = Math.max(0, Math.min(contentY, contentHeight - height))

        Item {
            id: hours
            y: Look.space.sm
            width: flick.width
            height: 24 * week.hourH

            // Hour lines and labels.
            Repeater {
                model: 24

                Item {
                    id: hourLine
                    required property int index
                    y: index * week.hourH
                    width: hours.width

                    Rectangle {
                        x: CalendarLook.axis
                        width: parent.width - x
                        height: Look.stroke.hairline
                        color: Look.surfaceColor("high")
                    }
                    Label {
                        visible: hourLine.index > 0
                        width: CalendarLook.axis - Look.space.sm
                        y: -height / 2
                        horizontalAlignment: Text.AlignRight
                        role: "caption"
                        tabular: true
                        color: Theme.outline
                        text: CalendarFormat.hour(hourLine.index)
                    }
                }
            }

            // Day lines.
            Repeater {
                model: week.days - 1

                Rectangle {
                    required property int index
                    x: CalendarLook.axis + (index + 1) * week.colW
                    width: Look.stroke.hairline
                    height: hours.height
                    color: Look.surfaceColor("high")
                    opacity: 0.6
                }
            }

            // A drag on empty time draws a new event (snapped to
            // CalendarLook.snap minutes; a click: one hour); letting go asks
            // for its title (createRequested). Blocks above take their own
            // clicks; the wheel still scrolls.
            MouseArea {
                id: dragArea
                property int col: -1
                property int m0: 0
                property int m1: 0
                property bool dragging: false

                enabled: week.canCreate
                x: CalendarLook.axis
                width: hours.width - x
                height: hours.height
                preventStealing: true
                cursorShape: Qt.CrossCursor

                function minuteAt(y: real): int {
                    return C.snap(y / week.hourH * 60, CalendarLook.snap);
                }
                onPressed: m => {
                    dragArea.col = Math.max(0, Math.min(week.days - 1, Math.floor(m.x / week.colW)));
                    dragArea.m0 = Math.min(1440 - CalendarLook.snap, Math.floor(m.y / week.hourH * 60 / CalendarLook.snap) * CalendarLook.snap);
                    dragArea.m1 = dragArea.m0;
                    dragArea.dragging = true;
                }
                onPositionChanged: m => dragArea.m1 = dragArea.minuteAt(m.y)
                onReleased: {
                    let a = Math.min(dragArea.m0, dragArea.m1), b = Math.max(dragArea.m0, dragArea.m1);
                    if (b - a < CalendarLook.snap) {
                        a = dragArea.m0;
                        b = Math.min(1440, dragArea.m0 + 60);
                    }
                    dragArea.m0 = a;
                    dragArea.m1 = b;
                    week.createRequested(week.weekDays[dragArea.col], a, b, dragGhost);
                    dragArea.dragging = false;
                }
                onCanceled: dragArea.dragging = false
            }
            Rectangle {
                id: dragGhost
                readonly property int a: Math.min(dragArea.m0, dragArea.m1)
                readonly property int b: Math.max(dragArea.m0, dragArea.m1)
                visible: dragArea.dragging && b > a
                x: CalendarLook.axis + dragArea.col * week.colW + Look.stroke.ring
                y: a / 60 * week.hourH + Look.stroke.hairline
                width: week.colW - Look.stroke.ring
                height: Math.max(week.chipH, (b - a) / 60 * week.hourH - Look.stroke.ring)
                radius: CalendarLook.blockRadius
                color: Qt.alpha(Theme.primary, CalendarLook.tint)
                border.width: Look.stroke.ring
                border.color: Theme.primary
                z: 2

                Label {
                    x: Look.space.xs + Look.stroke.ring
                    y: Look.stroke.ring
                    width: parent.width - 2 * x
                    visible: parent.width >= CalendarLook.weekTitleMin
                    role: "caption"
                    tabular: true
                    color: Theme.primary
                    elide: Text.ElideRight
                    text: CalendarFormat.minute(dragGhost.a) + " – " + CalendarFormat.minute(dragGhost.b)
                }
            }

            // The blocks, per day.
            Repeater {
                model: week.weekDays

                Item {
                    id: dayCol
                    required property string modelData
                    required property int index
                    readonly property var parts: C.columns(Calendar.eventsOn(modelData), modelData, 30)
                    x: CalendarLook.axis + index * week.colW
                    width: week.colW
                    height: hours.height

                    Repeater {
                        model: dayCol.parts

                        Rectangle {
                            id: block
                            required property var modelData
                            readonly property var ev: modelData.ev
                            readonly property real w: dayCol.width / modelData.cols
                            readonly property bool roomy: height >= 2 * week.hourH - Look.space.xs
                            // The share mark, on blocks wide enough.
                            readonly property var shared: !week.busy && week.shareMark !== "off" && width >= CalendarLook.weekShareMin ? CalendarShares.eventShared(ev) : null
                            readonly property bool shareCorner: shared !== null && week.shareMark === "end"

                            x: modelData.col * w + Look.stroke.ring
                            y: modelData.s / 60 * week.hourH + Look.stroke.hairline
                            width: w - Look.stroke.ring
                            height: Math.max(week.chipH, (modelData.e - modelData.s) / 60 * week.hourH - Look.stroke.ring)
                            radius: CalendarLook.blockRadius
                            readonly property bool past: Calendar.isPast(ev)
                            readonly property color fg: Look.onColour(color)
                            color: week.busy ? Look.surfaceColor("highest") : past ? CalendarLook.pastFill(CalendarFormat.eventColor(ev, false)) : CalendarFormat.eventColor(ev, false)
                            border.width: ev.id === week.ringedId ? Look.stroke.ring : Look.stroke.hairline
                            border.color: ev.id === week.ringedId ? Theme.primary : Look.surfaceColor("normal")
                            opacity: past ? CalendarLook.pastOpacity : 1
                            clip: true

                            Column {
                                x: Look.space.xs + Look.stroke.ring
                                y: Look.stroke.ring
                                width: parent.width - 2 * x - (block.shareCorner ? blockShare.width + Look.stroke.ring : 0)

                                // Too narrow (S, overlaps): the colour only.
                                Row {
                                    width: parent.width
                                    spacing: Look.stroke.ring
                                    visible: !week.busy && block.width >= CalendarLook.weekTitleMin

                                    Icon {
                                        id: blockLead
                                        visible: block.shared !== null && week.shareMark === "marker"
                                        anchors.verticalCenter: blockTitle.verticalCenter
                                        name: CalendarShares.sharedIcon(block.shared)
                                        size: Look.icon.sm
                                        filled: true
                                        color: block.fg
                                    }
                                    Label {
                                        id: blockTitle
                                        width: Math.min(implicitWidth, parent.width - (blockRep.visible ? blockRep.width + parent.spacing : 0) - (blockLead.visible ? blockLead.width + parent.spacing : 0))
                                        role: "label"
                                        color: block.fg
                                        elide: Text.ElideRight
                                        text: block.ev.title || "(no title)"
                                    }
                                    Icon {
                                        id: blockRep
                                        visible: block.ev.recurring && blockTitle.implicitWidth < parent.width - width - (blockLead.visible ? blockLead.width + parent.spacing : 0)
                                        anchors.verticalCenter: blockTitle.verticalCenter
                                        name: "repeat"
                                        size: Look.icon.sm
                                        color: block.fg
                                    }
                                }
                                Label {
                                    visible: (block.roomy || week.busy) && block.width >= CalendarLook.weekTitleMin
                                    width: parent.width
                                    role: "caption"
                                    tabular: true
                                    color: week.busy ? Theme.onSurfaceVariant : block.fg
                                    opacity: week.busy ? 1 : 0.8
                                    elide: Text.ElideRight
                                    text: CalendarFormat.startOn(block.ev, dayCol.modelData) + " – " + CalendarFormat.endOn(block.ev, dayCol.modelData)
                                }
                            }

                            // end: the top-right corner, level with the title.
                            Icon {
                                id: blockShare
                                visible: block.shareCorner
                                x: parent.width - width - Look.space.xs
                                y: Look.stroke.ring + Math.max(0, (blockTitle.height - height) / 2)
                                name: CalendarShares.sharedIcon(block.shared)
                                size: Look.icon.sm
                                filled: true
                                color: block.fg
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: week.eventClicked(block.ev, block)
                            }
                        }
                    }
                }
            }

            // The new event while its title is asked.
            Rectangle {
                id: ghostBlock
                readonly property int col: week.ghost ? week.weekDays.indexOf(week.ghost.day) : -1
                visible: col >= 0 && !week.ghost.all_day
                x: CalendarLook.axis + col * week.colW + Look.stroke.ring
                y: (week.ghost?.sm ?? 0) / 60 * week.hourH + Look.stroke.hairline
                width: week.colW - Look.stroke.ring
                height: Math.max(week.chipH, ((week.ghost?.em ?? 0) - (week.ghost?.sm ?? 0)) / 60 * week.hourH - Look.stroke.ring)
                radius: CalendarLook.blockRadius
                color: Qt.alpha(Theme.primary, CalendarLook.tint)
                border.width: Look.stroke.ring
                border.color: Theme.primary
                z: 2

                Column {
                    x: Look.space.xs + Look.stroke.ring
                    y: Look.stroke.ring
                    width: parent.width - 2 * x
                    visible: parent.width >= CalendarLook.weekTitleMin

                    Label {
                        width: parent.width
                        role: "label"
                        color: Theme.primary
                        elide: Text.ElideRight
                        text: week.ghost?.title || "New event"
                    }
                    Label {
                        width: parent.width
                        role: "caption"
                        tabular: true
                        color: Theme.primary
                        elide: Text.ElideRight
                        text: week.ghost ? CalendarFormat.minute(week.ghost.sm) + " – " + CalendarFormat.minute(week.ghost.em) : ""
                    }
                }
            }

            // Now: faint across the week, strong on today.
            Item {
                visible: week.todayCol >= 0
                y: Calendar.nowMinute / 60 * week.hourH
                width: hours.width

                Rectangle {
                    x: CalendarLook.axis
                    width: parent.width - x
                    height: Look.stroke.hairline
                    color: Theme.error
                    opacity: 0.35
                }
                Rectangle {
                    x: CalendarLook.axis + week.todayCol * week.colW
                    y: -Look.stroke.hairline
                    width: week.colW
                    height: Look.stroke.ring
                    color: Theme.error
                }
                Rectangle {
                    x: CalendarLook.axis + week.todayCol * week.colW - width / 2
                    y: -width / 2
                    width: Look.space.sm
                    height: width
                    radius: width / 2
                    color: Theme.error
                }
            }
        }
    }
}

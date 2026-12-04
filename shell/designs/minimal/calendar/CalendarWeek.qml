pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// Days on a time axis: day names and dates on top (today in primary), an
// all-day row while one of the days has an all-day event (multi-day events
// one bar across their days), then the hours: CalendarLook.fitFrom to
// fitTo fill the height (the rest scrolls), events as tinted blocks
// (CalendarWeekBlock), overlaps side by side, the red now line on today.
// A click on a block emits eventClicked(ev, item); a drag on empty time
// createRequested.
//   shown:      any day of the week (days 7), else the first day shown
//   days:       how many days (7: the week from its first day)
//   narrowAxis: a short axis with every other hour ("10") for small cards
//   place:      blocks show the location after the time (the day view)
//   dayNames:   the day names and dates on top
//   base:       the card colour under the grid (the blocks' tint)
//   busy, ringedId, shareMark: as CalendarWeekBlock
//   canCreate:  a drag on empty time creates an event
//   ghost:      the new event's draft while its title is asked (or null)
Item {
    id: week

    property string shown: Calendar.today
    property int days: 7
    property bool narrowAxis: false
    property bool place: false
    property bool dayNames: true
    property color base: Look.surfaceColor("normal")
    property string look: "quiet"
    property bool busy: false
    property string ringedId: ""
    property string shareMark: CalendarShares.sharedMark
    property bool canCreate: false
    property var ghost: null

    signal eventClicked(var ev, Item item)
    signal createRequested(string day, int sm, int em, Item item)

    readonly property string first: days === 7 ? C.weekOf(shown, Calendar.weekStart) : shown
    readonly property var weekDays: C.days(first, days)
    readonly property int todayCol: weekDays.indexOf(Calendar.today)
    readonly property real axis: narrowAxis ? CalendarLook.axisNarrow : CalendarLook.axis
    readonly property real colW: (width - axis) / days
    readonly property real hourH: Math.max(Look.space.xl, (flick.height - Look.space.md) / (CalendarLook.fitTo - CalendarLook.fitFrom))
    readonly property int chipH: Look.icon.md
    readonly property var allDay: C.spans(Calendar.byDay, weekDays, e => e.all_day).filter(s => s.row < 2)
    readonly property int allDayRows: allDay.reduce((n, s) => Math.max(n, s.row + 1), 0)

    function scrollHome(): void {
        flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, CalendarLook.fitFrom * hourH - Look.space.sm));
    }
    onFirstChanged: Qt.callLater(scrollHome)
    onHourHChanged: Qt.callLater(scrollHome)
    Component.onCompleted: Qt.callLater(scrollHome)

    Row {
        id: head
        x: week.axis
        visible: week.dayNames
        height: visible ? implicitHeight : 0

        Repeater {
            model: week.weekDays

            Column {
                id: dayHead
                required property string modelData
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
        height: week.allDayRows > 0 ? week.allDayRows * (week.chipH + Look.stroke.ring) : 0
        visible: week.allDayRows > 0

        Label {
            visible: !week.narrowAxis
            y: (week.chipH - height) / 2
            role: "caption"
            color: Theme.outline
            text: "all day"
        }

        Repeater {
            model: week.allDay

            CalendarBlock {
                id: chip
                required property var modelData
                x: week.axis + modelData.col * week.colW + Look.stroke.ring
                y: modelData.row * (week.chipH + Look.stroke.ring)
                width: modelData.span * week.colW - 2 * Look.stroke.ring
                height: week.chipH
                hue: CalendarFormat.eventColor(modelData.ev, false)
                base: week.base
                busy: week.busy
                past: Calendar.isPast(modelData.ev)
                ringed: modelData.ev.id === week.ringedId
                edge: !modelData.contL

                Row {
                    x: CalendarLook.edge + Look.space.xs
                    width: parent.width - x - Look.space.xs
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !week.busy && chip.width >= CalendarLook.weekTitleMin
                    spacing: Look.space.xs

                    Label {
                        id: chipTitle
                        width: Math.min(implicitWidth, parent.width - (chipShare.visible ? chipShare.width + parent.spacing : 0))
                        role: "label"
                        color: Theme.onSurface
                        elide: Text.ElideRight
                        text: chip.modelData.ev.title ?? ""
                    }
                    Icon {
                        id: chipShare
                        readonly property var shared: week.shareMark !== "off" && chip.width >= CalendarLook.weekShareMin ? CalendarShares.eventShared(chip.modelData.ev) : null
                        visible: shared !== null
                        anchors.verticalCenter: chipTitle.verticalCenter
                        name: CalendarShares.sharedIcon(shared)
                        size: Look.icon.sm
                        filled: true
                        color: Theme.onSurfaceVariant
                    }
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
        contentHeight: 24 * week.hourH
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        onHeightChanged: contentY = Math.max(0, Math.min(contentY, contentHeight - height))

        Item {
            id: hours
            width: flick.width
            height: 24 * week.hourH

            // Hour lines and labels (narrow: every other hour, "10").
            Repeater {
                model: 24

                Item {
                    id: hourLine
                    required property int index
                    y: index * week.hourH
                    width: hours.width

                    Rectangle {
                        x: week.axis
                        width: parent.width - x
                        height: Look.stroke.hairline
                        color: Look.surfaceColor("high")
                    }
                    Label {
                        visible: hourLine.index > 0 && (!week.narrowAxis || hourLine.index % 2 === 0)
                        width: week.axis - Look.space.sm
                        y: -height / 2
                        horizontalAlignment: Text.AlignRight
                        role: "caption"
                        tabular: true
                        color: Theme.outline
                        text: week.narrowAxis ? String(hourLine.index) : CalendarFormat.hour(hourLine.index)
                    }
                }
            }

            // Day lines.
            Repeater {
                model: week.days

                Rectangle {
                    required property int index
                    x: week.axis + index * week.colW
                    width: Look.stroke.hairline
                    height: hours.height
                    color: Look.surfaceColor("high")
                    opacity: 0.6
                }
            }

            CalendarWeekDrag {
                week: week
            }

            // The blocks, per day.
            Repeater {
                model: week.weekDays

                Item {
                    id: dayCol
                    required property string modelData
                    required property int index
                    readonly property var parts: C.columns(Calendar.eventsOn(modelData), modelData, 30)
                    x: week.axis + index * week.colW
                    width: week.colW
                    height: hours.height

                    Repeater {
                        model: dayCol.parts

                        CalendarWeekBlock {
                            id: block
                            required property var modelData
                            readonly property real w: dayCol.width / modelData.cols
                            ev: modelData.ev
                            day: dayCol.modelData
                            x: modelData.col * w + Look.stroke.ring
                            y: modelData.s / 60 * week.hourH + Look.stroke.hairline
                            width: w - 2 * Look.stroke.ring
                            height: Math.max(week.chipH - Look.space.xs, (modelData.e - modelData.s) / 60 * week.hourH - Look.stroke.ring)
                            base: week.base
                            busy: week.busy
                            place: week.place
                            shareMark: week.shareMark
                            ringed: ev.id === week.ringedId
                            onClicked: week.eventClicked(block.ev, block)
                        }
                    }
                }
            }

            // The new event while its title is asked.
            Rectangle {
                readonly property int col: week.ghost ? week.weekDays.indexOf(week.ghost.day) : -1
                visible: col >= 0 && !week.ghost.all_day
                x: week.axis + col * week.colW + Look.stroke.ring
                y: (week.ghost?.sm ?? 0) / 60 * week.hourH + Look.stroke.hairline
                width: week.colW - 2 * Look.stroke.ring
                height: Math.max(week.chipH, ((week.ghost?.em ?? 0) - (week.ghost?.sm ?? 0)) / 60 * week.hourH - Look.stroke.ring)
                radius: CalendarLook.blockRadius
                color: Qt.alpha(Theme.primary, CalendarLook.tint)
                border.width: Look.stroke.ring
                border.color: Theme.primary
                z: 2

                Label {
                    x: Look.space.sm
                    y: Look.stroke.ring
                    width: parent.width - 2 * x
                    visible: parent.width >= CalendarLook.weekTitleMin
                    role: "label"
                    color: Theme.primary
                    elide: Text.ElideRight
                    text: (week.ghost?.title || "New event") + (week.ghost ? "  " + CalendarFormat.minute(week.ghost.sm) + " – " + CalendarFormat.minute(week.ghost.em) : "")
                }
            }

            // Now: a line with a dot on today's column.
            Item {
                visible: week.todayCol >= 0
                x: week.axis + week.todayCol * week.colW
                y: Calendar.nowMinute / 60 * week.hourH
                width: week.colW
                z: 3

                Rectangle {
                    y: -Look.stroke.hairline
                    width: parent.width
                    height: Look.stroke.ring
                    color: Theme.error
                }
                Rectangle {
                    x: -width / 2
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

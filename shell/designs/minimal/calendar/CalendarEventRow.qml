import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// One event in a list (the day list, the agenda): flat, no pill. A time
// column (the start; full rows the end under it; "all day"), a bar in the
// calendar colour, the title (and, full rows, the calendar and place under
// it), "in 20 min" for the next one. Bold look: the row tinted in the
// calendar colour (all-day solid). Busy: the time stays, the title is a
// grey block, no colour. Over: faded. A shared calendar's events carry its
// mark: `end` at the row's end, `marker` in place of the bar. The selected
// row (its popover or details open) is a primaryContainer row. A click
// emits clicked().
//   ev:       the event (Calendar's prepared shape)
//   day:      the day the row is shown on (times of events crossing midnight)
//   look:     "quiet" | "bold" | "balanced"
//   busy:     a privacy is in force
//   compact:  one line (the widget's agenda)
//   showNext: the relative time ("in 20 min") at the end
//   ringed:   it is selected
//   shareMark: "end" | "marker" | "off" (default: Calendar's)
//   shareColumn: keep the mark's room even when this row is not shared (the
//             list has shared rows, so marks and titles line up)
Item {
    id: row

    required property var ev
    property string day: ev?.d0 ?? ""
    property string look: "quiet"
    property bool busy: false
    property bool compact: false
    property bool showNext: false
    property bool ringed: false
    property string shareMark: CalendarShares.sharedMark
    property bool shareColumn: shared !== null

    signal clicked

    readonly property bool bold: look === "bold"
    readonly property color hue: CalendarFormat.eventColor(ev, busy)
    readonly property bool allDay: ev?.all_day ?? false
    readonly property bool solid: bold && allDay && !busy
    readonly property color fg: solid ? Look.onColour(hue) : (ringed ? Theme.onPrimaryContainer : Theme.onSurface)
    readonly property color fgDim: solid ? Look.onColour(hue) : (ringed ? Theme.onPrimaryContainer : Theme.outline)
    readonly property string sub: busy ? "" : [Calendar.calendarName(ev?.account ?? "", ev?.calendar ?? ""), ev?.location ?? ""].filter(s => s !== "").join(" · ")
    readonly property bool twoLines: !compact && sub !== ""
    readonly property string next: showNext && !busy ? CalendarFormat.relative(ev) : ""
    readonly property var shared: busy || shareMark === "off" ? null : CalendarShares.eventShared(ev)
    readonly property bool markGlyph: shareMark === "marker" && shared !== null
    // A busy block's width: from the id, so it stays put.
    readonly property int blankWidth: 90 + (parseInt((ev?.id ?? "0").slice(-2), 16) || 0) % 60

    implicitHeight: twoLines ? CalendarLook.row : Look.control.sm
    opacity: Calendar.isPast(ev) ? CalendarLook.past : 1

    Rectangle {
        anchors.fill: parent
        visible: row.ringed || (row.bold && !row.busy)
        radius: Look.radiusSmall
        color: row.ringed ? Theme.primaryContainer : row.solid ? row.hue : Qt.alpha(row.hue, CalendarLook.tint)
    }

    // The time: start (and end under it, full rows) or "all day".
    Column {
        id: time
        x: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        width: CalendarLook.timeWidth

        Label {
            width: parent.width
            horizontalAlignment: Text.AlignRight
            role: row.allDay ? "caption" : "label"
            tabular: true
            color: row.allDay ? row.fgDim : row.fg
            text: row.allDay ? "all day" : CalendarFormat.startOn(row.ev, row.day)
        }
        Label {
            visible: row.twoLines && !row.allDay
            width: parent.width
            horizontalAlignment: Text.AlignRight
            role: "caption"
            tabular: true
            color: row.fgDim
            text: CalendarFormat.endOn(row.ev, row.day)
        }
    }

    // The calendar bar; marker: the share glyph in its place.
    Item {
        id: mark
        x: time.x + time.width + Look.space.sm
        width: row.markGlyph ? Look.icon.sm : CalendarLook.edge
        height: parent.height

        Rectangle {
            visible: !row.markGlyph
            anchors.centerIn: parent
            width: CalendarLook.edge
            height: parent.height - Look.space.sm
            radius: width / 2
            color: row.hue
        }
        Icon {
            visible: row.markGlyph
            anchors.centerIn: parent
            name: CalendarShares.sharedIcon(row.shared)
            size: Look.icon.sm
            filled: true
            color: row.hue
        }
    }

    Row {
        id: line
        anchors.verticalCenter: parent.verticalCenter
        x: mark.x + mark.width + Look.space.sm
        width: parent.width - x - Look.space.sm
        spacing: Look.space.sm

        // Busy: a grey block where the title was.
        Rectangle {
            visible: row.busy
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(row.blankWidth, line.width)
            height: Look.space.sm + Look.stroke.ring
            radius: height / 2
            color: Look.surfaceColor("highest")
        }

        Column {
            visible: !row.busy
            anchors.verticalCenter: parent.verticalCenter
            width: line.width - (tail.visible ? tail.implicitWidth + line.spacing : 0) - (endMark.visible ? endMark.width + line.spacing : 0)

            Row {
                width: parent.width
                spacing: Look.space.xs

                Label {
                    id: title
                    width: Math.min(implicitWidth, parent.width - (rep.visible ? rep.width + parent.spacing : 0))
                    role: "body"
                    color: row.fg
                    elide: Text.ElideRight
                    text: row.ev?.title || "(no title)"
                }
                Icon {
                    id: rep
                    visible: row.ev?.recurring ?? false
                    anchors.verticalCenter: title.verticalCenter
                    name: "repeat"
                    size: Look.icon.sm
                    color: row.fgDim
                }
            }
            Label {
                width: parent.width
                visible: row.twoLines
                role: "caption"
                color: row.fgDim
                elide: Text.ElideRight
                text: row.sub
            }
        }

        Label {
            id: tail
            visible: text !== ""
            anchors.verticalCenter: parent.verticalCenter
            role: "label"
            color: Theme.primary
            text: row.next
        }

        // end: the share glyph at the row's end (a column: the room stays on
        // the list's unshared rows).
        Icon {
            id: endMark
            visible: row.shareMark === "end" && row.shareColumn && !row.busy
            opacity: row.shared !== null ? 1 : 0
            anchors.verticalCenter: parent.verticalCenter
            name: CalendarShares.sharedIcon(row.shared)
            size: Look.icon.sm
            filled: true
            color: row.fgDim
        }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: row.clicked()
    }
}

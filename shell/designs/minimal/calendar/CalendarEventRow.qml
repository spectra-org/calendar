import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// One event in a list: the day list or, `compact`, an agenda row. Quiet
// and balanced: a surface row with a calendar-colour bar; bold: the row
// tinted in the calendar colour, all-day solid. Busy: the time stays, the
// title is a grey block, no colour. Over: faded. A shared calendar's events
// carry its mark: `end` at the row's end, after "in 20 min" / "all day";
// `marker` in place of the dot or bar, in the calendar colour (bold rows
// have none: before the title). A click emits clicked() (the popover).
//   ev:       the event (Calendar's prepared shape)
//   day:      the day the row is shown on (times of events crossing midnight)
//   look:     "quiet" | "bold" | "balanced"
//   busy:     a privacy is in force
//   compact:  the agenda's shorter row (dot, time, title, "in 20 min")
//   showNext: the relative time ("in 20 min") after the title
//   ringed:   its popover is open (a primary ring)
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
    readonly property color fg: solid ? Look.onColour(hue) : (bold && !busy) ? CalendarLook.tintText(hue) : Theme.onSurface
    readonly property color fgDim: solid ? Look.onColour(hue) : (bold && !busy) ? CalendarLook.tintText(hue) : Theme.outline
    readonly property string sub: busy ? "" : [Calendar.calendarName(ev?.account ?? "", ev?.calendar ?? ""), ev?.location ?? ""].filter(s => s !== "").join(" · ")
    readonly property string next: showNext && !busy ? CalendarFormat.relative(ev) : ""
    // The calendar's share mark (never busy).
    readonly property var shared: busy || shareMark === "off" ? null : CalendarShares.eventShared(ev)
    readonly property bool markGlyph: shareMark === "marker" && shared !== null
    readonly property bool markSlot: shareMark === "marker" && shareColumn && !busy
    readonly property color glyphColor: solid ? Look.onColour(hue) : (bold ? CalendarLook.tintText(hue) : Theme.onSurfaceVariant)
    // A busy block's width: from the id, so it stays put.
    readonly property int blankWidth: 90 + (parseInt((ev?.id ?? "0").slice(-2), 16) || 0) % 60

    implicitHeight: compact || allDay ? Look.control.sm : CalendarLook.row
    opacity: Calendar.isPast(ev) ? CalendarLook.past : 1

    Rectangle {
        anchors.fill: parent
        radius: Look.radiusSmall
        color: row.solid ? row.hue : (row.bold && !row.busy) ? Qt.alpha(row.hue, CalendarLook.tint) : Look.surfaceColor("high")
        border.width: row.ringed ? Look.stroke.ring : 0
        border.color: Theme.primary
    }

    // The calendar bar (quiet, balanced, busy) or the agenda's dot; marker: the
    // share glyph in its place, in a slot as wide as the glyph.
    Item {
        id: mark
        visible: !row.bold || row.busy
        x: row.compact ? Look.space.md - (row.markSlot ? (Look.icon.sm - Look.space.sm) / 2 : 0) : Look.space.sm - Look.stroke.ring
        width: row.markSlot ? Look.icon.sm : (row.compact ? Look.space.sm : Look.space.xs)
        height: parent.height

        Rectangle {
            visible: !row.markGlyph
            anchors.centerIn: parent
            width: row.compact ? Look.space.sm : Look.space.xs
            height: row.compact ? Look.space.sm : parent.height - Look.space.md
            radius: row.compact ? width / 2 : Look.stroke.ring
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
        x: (row.bold && !row.busy) ? Look.space.md : mark.x + mark.width + Look.space.sm
        width: parent.width - x - Look.space.md
        spacing: Look.space.sm

        // All-day: a symbol where the time goes (not in compact rows).
        Icon {
            visible: row.allDay && !row.compact && !row.busy
            anchors.verticalCenter: parent.verticalCenter
            name: "calendar_today"
            size: Look.icon.sm
            filled: true
            color: row.solid ? Look.onColour(row.hue) : (row.bold ? CalendarLook.tintText(row.hue) : Theme.onSurfaceVariant)
        }

        // The time: start (and end below it, full rows).
        Column {
            id: time
            visible: !row.allDay || row.busy
            anchors.verticalCenter: parent.verticalCenter
            width: CalendarLook.timeWidth

            Label {
                role: "label"
                tabular: true
                color: row.compact && !row.bold ? Theme.onSurfaceVariant : row.fg
                text: row.allDay ? "all day" : CalendarFormat.startOn(row.ev, row.day)
            }
            Label {
                visible: !row.compact && !row.allDay
                role: "caption"
                tabular: true
                color: row.fgDim
                opacity: row.bold && !row.busy ? 0.7 : 1
                text: CalendarFormat.endOn(row.ev, row.day)
            }
        }

        // Busy: a grey block where the title was.
        Rectangle {
            visible: row.busy
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(row.blankWidth, line.width - time.width - line.spacing)
            height: Look.space.sm + Look.stroke.ring
            radius: height / 2
            color: Look.surfaceColor("highest")
        }

        Column {
            visible: !row.busy
            anchors.verticalCenter: parent.verticalCenter
            width: line.width - (time.visible ? time.width + line.spacing : 0) - (row.allDay && !row.compact ? Look.icon.sm + line.spacing : 0) - (tail.visible ? tail.implicitWidth + line.spacing : 0) - (endMark.visible ? endMark.width + line.spacing : 0)

            Row {
                width: parent.width
                spacing: Look.space.xs

                // marker on bold rows (no dot or bar): the glyph leads.
                Icon {
                    id: lead
                    visible: row.markGlyph && row.bold
                    anchors.verticalCenter: title.verticalCenter
                    name: CalendarShares.sharedIcon(row.shared)
                    size: Look.icon.sm
                    filled: true
                    color: row.glyphColor
                }
                Label {
                    id: title
                    width: Math.min(implicitWidth, parent.width - (rep.visible ? rep.width + parent.spacing : 0) - (lead.visible ? lead.width + parent.spacing : 0))
                    role: row.allDay && !row.compact ? "label" : (row.compact ? "body" : "bodyStrong")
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
                    color: row.glyphColor
                }
            }
            Label {
                width: parent.width
                visible: !row.compact && !row.allDay && row.sub !== ""
                role: "caption"
                color: row.fgDim
                opacity: row.bold ? 0.7 : 1
                elide: Text.ElideRight
                text: row.sub
            }
        }

        // "all day" (full all-day rows) or "in 20 min" (the next one).
        Label {
            id: tail
            visible: text !== ""
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            color: row.next !== "" ? Theme.primary : row.fgDim
            text: row.next !== "" ? row.next : (row.allDay && !row.busy ? "all day" : "")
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
            color: row.glyphColor
        }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: row.clicked()
    }
}

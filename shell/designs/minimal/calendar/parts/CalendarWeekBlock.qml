import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../blocks"
import ".."

// One timed event in the week or day grid: a CalendarBlock with the title
// (and the repeat glyph), under it the time (and, `place`, the location)
// when the block has room for a second line; a short block keeps one line
// (in the day view with its start time). Busy: the time only.
//   ev, day:   the event and the column's day (times crossing midnight)
//   base:      the card colour under the grid
//   busy, ringed, place, shareMark
//   clicked()
CalendarBlock {
    id: block

    required property var ev
    required property string day
    property bool place: false
    property string shareMark: CalendarShares.sharedMark

    signal clicked

    readonly property bool titled: width >= CalendarLook.weekTitleMin
    readonly property bool twoLines: height >= 2 * Look.type.caption.size * Look.lineHeight + Look.space.xs
    readonly property var shared: !busy && shareMark !== "off" && width >= CalendarLook.weekShareMin ? CalendarShares.eventShared(ev) : null
    readonly property string time: CalendarFormat.startOn(ev, day) + " – " + CalendarFormat.endOn(ev, day)
    readonly property string second: [time, place && !busy ? (ev.location ?? "") : ""].filter(s => s !== "").join(" · ")

    hue: CalendarFormat.eventColor(ev, false)
    past: Calendar.isPast(ev)
    clip: true

    Column {
        x: CalendarLook.edge + Look.space.xs
        y: block.twoLines ? Look.space.xs / 2 : (block.height - height) / 2
        width: block.width - x - Look.space.xs - (shareIcon.visible ? shareIcon.width + Look.stroke.ring : 0)
        visible: block.titled

        Row {
            width: parent.width
            spacing: Look.space.xs
            visible: !block.busy

            Icon {
                id: lead
                visible: block.shared !== null && block.shareMark === "marker"
                anchors.verticalCenter: title.verticalCenter
                name: CalendarShares.sharedIcon(block.shared)
                size: Look.icon.sm
                filled: true
                color: Theme.onSurfaceVariant
            }
            Label {
                id: title
                width: Math.min(implicitWidth, parent.width - (rep.visible ? rep.width + parent.spacing : 0) - (lead.visible ? lead.width + parent.spacing : 0) - (inlineTime.visible ? Math.min(inlineTime.implicitWidth, parent.width / 3) + parent.spacing : 0))
                role: "label"
                color: Theme.onSurface
                elide: Text.ElideRight
                text: block.ev.title || "(no title)"
            }
            Icon {
                id: rep
                visible: block.ev.recurring && title.implicitWidth < parent.width - width - Look.space.xs
                anchors.verticalCenter: title.verticalCenter
                name: "repeat"
                size: Look.icon.sm
                color: Theme.onSurfaceVariant
            }
            // One line in the day view: the start beside the title.
            Label {
                id: inlineTime
                visible: block.place && !block.twoLines
                anchors.baseline: title.baseline
                width: Math.min(implicitWidth, parent.width / 3)
                role: "caption"
                tabular: true
                color: Theme.onSurfaceVariant
                elide: Text.ElideRight
                text: CalendarFormat.startOn(block.ev, block.day)
            }
        }
        Label {
            visible: block.twoLines || block.busy
            width: parent.width
            role: "caption"
            tabular: true
            color: Theme.onSurfaceVariant
            elide: Text.ElideRight
            text: block.busy ? block.time : block.second
        }
    }
    // end: the top-right corner, level with the title.
    Icon {
        id: shareIcon
        visible: block.shared !== null && block.shareMark === "end" && block.titled
        x: block.width - width - Look.space.xs
        y: block.twoLines ? Look.space.xs / 2 + Look.stroke.ring : (block.height - height) / 2
        name: CalendarShares.sharedIcon(block.shared)
        size: Look.icon.sm
        filled: true
        color: Theme.onSurfaceVariant
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: block.clicked()
    }
}

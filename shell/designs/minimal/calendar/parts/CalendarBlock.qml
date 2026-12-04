import QtQuick
import "../../../../core"
import "../.."
import ".."

// An event's shape in a grid (week blocks, all-day chips, month bars): the
// calendar colour at CalendarLook.tint over `base`, a CalendarLook.edge
// edge in the full colour at the left (none on a bar that goes on from an
// earlier row), the past at CalendarLook.past, the selection a primary ring.
// Busy: a grey block. Children are the content (text in onSurface).
//   hue:      the calendar colour
//   base:     the colour under it (the card's)
//   past, ringed, busy
//   edge:     draw the colour edge
Item {
    id: block

    property color hue: Theme.primary
    property color base: Look.surfaceColor("normal")
    property bool past: false
    property bool ringed: false
    property bool busy: false
    property bool edge: true
    property real radius: CalendarLook.blockRadius
    default property alias content: body.data

    readonly property color fill: busy ? Look.surfaceColor("highest") : Qt.tint(base, Qt.alpha(hue, CalendarLook.tint))

    opacity: past ? CalendarLook.past : 1

    Rectangle {
        anchors.fill: parent
        radius: block.radius
        color: block.fill
    }
    // The edge: the left end of a rounded strip, clipped to the edge's width
    // (nothing overlaps, so a faded block keeps a thin edge).
    Item {
        visible: block.edge && !block.busy
        width: Math.min(parent.width, CalendarLook.edge)
        height: parent.height
        clip: true

        Rectangle {
            width: 2 * block.radius + CalendarLook.edge
            height: parent.height
            radius: block.radius
            color: block.hue
        }
    }
    Item {
        id: body
        anchors.fill: parent
    }
    Rectangle {
        visible: block.ringed
        anchors.fill: parent
        radius: block.radius
        color: "transparent"
        border.width: Look.stroke.ring
        border.color: Theme.primary
    }
}

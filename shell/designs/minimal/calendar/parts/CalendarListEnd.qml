import QtQuick
import "../../../../core"
import "../.."
import ".."

// The ends of a scrolling list (WA2): while more is below, the list fades
// into the card colour over CalendarLook.fade, and the same at the top once
// it is scrolled (no row is ever cut hard by an edge); a thin thumb at the
// right edge says where it is. Lies over the flickable (same place).
//   flick: the Flickable
//   fade:  the colour under it (never transparent: that fades nothing)
Item {
    id: end

    required property Flickable flick
    property color fade: Look.surfaceColor("normal")

    readonly property bool more: flick.contentHeight > flick.height + 1
    readonly property bool below: more && flick.contentY + flick.height < flick.contentHeight - 1
    readonly property bool above: more && flick.contentY > 1

    x: flick.x
    y: flick.y
    width: flick.width
    height: flick.height

    Repeater {
        model: [false, true]

        Rectangle {
            id: edge
            required property bool modelData
            readonly property bool atTop: modelData
            y: edge.atTop ? 0 : parent.height - height
            width: parent.width
            height: Math.min(CalendarLook.fade * (edge.atTop ? 0.5 : 1), parent.height / 3)
            opacity: (edge.atTop ? end.above : end.below) ? 1 : 0
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: Qt.alpha(end.fade, edge.atTop ? 1 : 0)
                }
                GradientStop {
                    position: 1
                    color: Qt.alpha(end.fade, edge.atTop ? 0 : 1)
                }
            }
            Behavior on opacity {
                NumberAnimation {
                    duration: 150
                }
            }
        }
    }

    Rectangle {
        visible: end.more
        x: parent.width + (Look.padding - width) / 2
        y: end.flick.contentY / end.flick.contentHeight * parent.height
        width: CalendarLook.thumb
        height: Math.max(Look.space.xl, end.flick.height / end.flick.contentHeight * parent.height)
        radius: width / 2
        color: Theme.outline
        opacity: 0.6
    }
}

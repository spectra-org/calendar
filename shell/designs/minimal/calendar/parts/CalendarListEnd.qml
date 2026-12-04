import QtQuick
import "../../../../core"
import "../.."
import ".."

// The end of a scrolling list (WA2): while more is below, the list fades
// into the card colour over CalendarLook.fade and a thin thumb at the right
// edge says where it is. Lies over the flickable (same place).
//   flick: the Flickable
//   fade:  the card colour under it
Item {
    id: end

    required property Flickable flick
    property color fade: Look.surfaceColor("normal")

    readonly property bool more: flick.contentHeight > flick.height + 1
    readonly property bool below: more && flick.contentY + flick.height < flick.contentHeight - 1

    x: flick.x
    y: flick.y
    width: flick.width
    height: flick.height

    Rectangle {
        anchors.bottom: parent.bottom
        width: parent.width
        height: Math.min(CalendarLook.fade, parent.height / 3)
        opacity: end.below ? 1 : 0
        gradient: Gradient {
            GradientStop {
                position: 0
                color: Qt.alpha(end.fade, 0)
            }
            GradientStop {
                position: 1
                color: end.fade
            }
        }
        Behavior on opacity {
            NumberAnimation {
                duration: 150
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

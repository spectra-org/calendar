pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"

// The widget's view switch: icons only, in a track as high as the
// widget's controls (Look.control.sm); the current one filled in primary.
//   options: [{icon, text}] (text: the accessible name)
//   current: index of the filled one
//   picked(index)
Item {
    id: root

    property var options: []
    property int current: 0

    signal picked(int index)

    readonly property int seg: Look.control.sm - Look.space.xs

    implicitWidth: options.length * seg + (options.length - 1) * Look.stroke.ring + Look.space.xs
    implicitHeight: Look.control.sm

    Accessible.role: Accessible.PageTabList

    Rectangle {
        anchors.fill: parent
        radius: Look.radiusFull
        color: Theme.surfaceContainerHigh
    }

    Row {
        x: Look.space.xs / 2
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.stroke.ring

        Repeater {
            model: root.options

            Rectangle {
                id: segment
                required property var modelData
                required property int index
                readonly property bool chosen: index === root.current
                width: root.seg
                height: root.seg
                radius: Look.radiusFull
                color: chosen ? Theme.primary : hover.hovered ? Qt.alpha(Theme.onSurface, Look.stateLayer.hover) : "transparent"

                Accessible.role: Accessible.PageTab
                Accessible.name: modelData.text ?? ""

                Icon {
                    anchors.centerIn: parent
                    name: segment.modelData.icon ?? ""
                    size: Look.icon.sm
                    filled: segment.chosen
                    color: segment.chosen ? Theme.onPrimary : Theme.onSurfaceVariant
                }
                HoverHandler {
                    id: hover
                    cursorShape: Qt.PointingHandCursor
                }
                TapHandler {
                    onTapped: root.picked(segment.index)
                }
            }
        }
    }
}

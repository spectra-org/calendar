pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../blocks"

// The card while the calendar is hidden during a share: one calm card.
Column {
    spacing: Look.space.sm

    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        width: Look.control.lg
        height: width
        radius: width / 2
        color: Look.surfaceColor("high")

        Icon {
            anchors.centerIn: parent
            name: "visibility_off"
            size: Look.icon.lg
            color: Theme.onSurfaceVariant
        }
    }
    Label {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        role: "title"
        text: "Calendar hidden while sharing"
    }
    Label {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        role: "bodySmall"
        color: Theme.outline
        text: "It comes back when the screen share ends."
    }
}

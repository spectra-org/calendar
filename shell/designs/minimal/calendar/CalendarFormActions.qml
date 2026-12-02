import QtQuick
import "../../../core"
import ".."
import "../blocks"

// The compact edit form's last line: More options, Cancel, Save (Add).
//   form: the CalendarEditForm it belongs to
Item {
    id: actions

    required property var form

    height: Look.control.sm

    Item {
        anchors.verticalCenter: parent.verticalCenter
        width: moreRow.implicitWidth
        height: Look.control.sm

        Row {
            id: moreRow
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.xs

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "tune"
                size: Look.icon.sm
                color: Theme.primary
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "label"
                color: Theme.primary
                text: "More options"
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: actions.form.more(actions.form.value)
        }
    }
    Row {
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Button {
            kind: "tonal"
            size: "sm"
            text: "Cancel"
            onClicked: actions.form.cancelled()
        }
        Button {
            size: "sm"
            icon: actions.form.status === "saving" ? "cloud_upload" : "check"
            text: actions.form.status === "saving" ? "Saving…" : actions.form.isNew ? "Add" : "Save"
            enabled: actions.form.canSave
            onClicked: actions.form.save(false)
        }
    }
}

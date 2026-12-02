import QtQuick
import "../../../core"
import ".."
import "../blocks"

// The edit form's line saying what is wrong, or why it was not saved
// (with Retry).
//   form: the CalendarEditForm it belongs to
Row {
    id: line

    required property var form

    visible: (form.problem !== "" && form.value.title !== "") || form.status === "error"
    height: visible ? Look.control.sm : 0
    spacing: Look.space.sm

    Icon {
        anchors.verticalCenter: parent.verticalCenter
        name: "error"
        size: Look.icon.sm
        color: Theme.error
    }
    Label {
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - Look.icon.sm - parent.spacing - (retry.visible ? retry.width + parent.spacing : 0)
        role: "label"
        color: Theme.error
        elide: Text.ElideRight
        text: line.form.status === "error" ? (line.form.errorText ? "Not saved · " + line.form.errorText : "Not saved") : line.form.problem
    }
    Button {
        id: retry
        visible: line.form.status === "error"
        anchors.verticalCenter: parent.verticalCenter
        kind: "tonal"
        size: "sm"
        icon: "refresh"
        text: "Retry"
        onClicked: line.form.save(false)
    }
}

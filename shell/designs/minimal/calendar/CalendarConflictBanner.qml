import QtQuick
import "../../../core"
import ".."
import "../blocks"

// The edit form's banner when the event changed on the server since it was
// opened: Reload (drop mine), Overwrite (force), Save as copy.
//   form: the CalendarEditForm it belongs to
Rectangle {
    id: banner

    required property var form

    visible: form.status === "conflict"
    height: visible ? conflictCol.implicitHeight + 2 * Look.space.md : 0
    radius: Look.radiusInside(Look.radiusNormal)
    color: Look.surfaceColor("high")

    Column {
        id: conflictCol
        x: Look.space.md
        y: Look.space.md
        width: parent.width - 2 * Look.space.md
        spacing: Look.space.sm

        Row {
            width: parent.width
            spacing: Look.space.sm

            Icon {
                name: "sync_problem"
                size: Look.icon.md
                color: Theme.tertiary
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - Look.icon.md - parent.spacing
                role: "bodyStrong"
                wrapMode: Text.Wrap
                text: "Changed in Nextcloud since you opened it"
            }
        }
        Flow {
            width: parent.width
            spacing: Look.space.sm

            Button {
                kind: "tonal"
                size: "sm"
                text: "Reload"
                onClicked: banner.form.cancelled()
            }
            Button {
                kind: "tonal"
                size: "sm"
                text: "Overwrite"
                onClicked: banner.form.save(true)
            }
            Button {
                kind: "tonal"
                size: "sm"
                text: "Save as copy"
                onClicked: banner.form.saveCopy()
            }
        }
    }
}

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The undo snackbar: "Deleted <title>", the seconds left, Undo; a
// failed delete: why, and a close button. The widget card and the window
// place it at their bottom.
//   undoItem: {title, until, error} or null (CalendarWrites.undoItem)
Rectangle {
    id: snack

    property var undoItem: CalendarWrites.undoItem
    readonly property bool failed: (undoItem?.error ?? "") !== ""
    property real remain: 1

    visible: undoItem !== null
    height: Look.control.md
    radius: Look.radiusFull
    color: snack.failed ? Theme.errorContainer : Theme.onSurface

    onVisibleChanged: snack.run()
    onUndoItemChanged: snack.run()
    Component.onCompleted: snack.run()

    function run(): void {
        countdown.stop();
        if (!visible || failed)
            return;
        const total = Math.max(1, Calendar.undoSec * 1000);
        const ms = Math.max(0, (undoItem?.until ?? 0) - Date.now());
        remain = Math.min(1, ms / total);
        countdown.duration = Math.min(ms, total);
        countdown.restart();
    }
    NumberAnimation {
        id: countdown
        target: snack
        property: "remain"
        to: 0
    }

    MouseArea {
        anchors.fill: parent
    }
    Row {
        x: Look.space.lg
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - x - snackEnd.width - Look.space.sm
        spacing: Look.space.sm

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: snack.failed ? "error" : "delete"
            size: Look.icon.md
            color: snack.failed ? Theme.onErrorContainer : Theme.surface
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - Look.icon.md - parent.spacing
            role: "body"
            color: snack.failed ? Theme.onErrorContainer : Theme.surface
            elide: Text.ElideRight
            text: snack.failed ? "Not deleted · " + CalendarWrites.writeError(snack.undoItem?.error ?? "") : "Deleted " + (snack.undoItem?.title ?? "")
        }
    }
    Row {
        id: snackEnd
        anchors.right: parent.right
        anchors.rightMargin: Look.space.xs
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs

        Label {
            visible: !snack.failed
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            tabular: true
            color: Theme.outline
            text: Math.ceil(snack.remain * Calendar.undoSec) + " s"
        }
        ButtonBase {
            visible: !snack.failed
            anchors.verticalCenter: parent.verticalCenter
            width: undoLabel.implicitWidth + 2 * Look.space.md
            height: Look.control.sm
            fill: "transparent"
            contentColor: Theme.primaryContainer
            Accessible.name: "Undo"
            onClicked: CalendarWrites.undo()

            Label {
                id: undoLabel
                anchors.centerIn: parent
                role: "bodyStrong"
                color: Theme.primaryContainer
                text: "Undo"
            }
        }
        IconButton {
            visible: snack.failed
            anchors.verticalCenter: parent.verticalCenter
            icon: "close"
            kind: "plain"
            size: "sm"
            contentColor: Theme.onErrorContainer
            accessibleName: "Close"
            onClicked: CalendarWrites.dropUndo()
        }
    }
}

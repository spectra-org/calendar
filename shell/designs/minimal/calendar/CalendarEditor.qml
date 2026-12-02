import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The editor sheet: the full form over the whole card (docked: over the
// calendar section), from "More options" or a
// time chip. A close button, "New event" / "Edit event", Save; the form
// (CalendarEditForm, full: labels, repeat presets for new events, a notes
// box) scrolls; at the end of an existing event Delete and the browser
// button. The conflict banner is the form's.
//   ev:     the event changed (null: new)
//   draft:  the values to start with
//   host:   the card (menus, the date picker)
//   status: the form's status to start with (gallery)
//   closed()
Surface {
    id: editor

    property var ev: null
    property var draft: null
    property var host: null
    property string status: "idle"

    signal closed

    readonly property string webUrl: ev ? CalendarAccounts.webUrl(ev.account ?? "") : ""

    radius: Look.radiusLarge
    level: "normal"

    function focusForm(): void {
        form.focusTitle();
    }
    // Ctrl+Enter in the window.
    function save(): void {
        if (form.canSave)
            form.save(false);
    }

    // Clicks inside stay inside.
    MouseArea {
        anchors.fill: parent
    }

    Item {
        id: head
        x: Look.padding
        y: Look.padding
        width: parent.width - 2 * Look.padding
        height: Look.control.md

        IconButton {
            id: close
            anchors.verticalCenter: parent.verticalCenter
            icon: "close"
            size: "md"
            accessibleName: "Close"
            onClicked: editor.closed()
        }
        Label {
            anchors.left: close.right
            anchors.leftMargin: Look.spacing
            anchors.right: save.left
            anchors.rightMargin: Look.spacing
            anchors.verticalCenter: parent.verticalCenter
            role: "headline"
            elide: Text.ElideRight
            text: editor.ev ? "Edit event" : "New event"
        }
        Button {
            id: save
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            icon: form.status === "saving" ? "cloud_upload" : "check"
            text: form.status === "saving" ? "Saving…" : editor.ev ? "Save" : "Add"
            enabled: form.canSave
            onClicked: form.save(false)
        }
    }

    StyledFlickable {
        id: flick
        anchors.top: head.bottom
        anchors.topMargin: Look.spacing
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Look.padding
        x: Look.padding
        width: parent.width - 2 * Look.padding
        contentHeight: body.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Column {
            id: body
            width: flick.width
            spacing: Look.spacing

            CalendarEditForm {
                id: form
                width: parent.width
                full: true
                ev: editor.ev
                draft: editor.draft
                host: editor.host
                status: editor.status
                onSaved: editor.closed()
                onCancelled: editor.closed()
            }

            Rectangle {
                visible: editor.ev !== null
                width: parent.width
                height: Look.stroke.hairline
                color: Look.surfaceColor("high")
            }
            Item {
                visible: editor.ev !== null
                width: parent.width
                height: Look.control.sm

                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    kind: "tonal"
                    size: "sm"
                    icon: "delete"
                    text: "Delete event"
                    contentColor: Theme.error
                    onClicked: CalendarWrites.remove(editor.ev, false)
                }
                Button {
                    visible: editor.webUrl !== ""
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    kind: "tonal"
                    size: "sm"
                    icon: "open_in_new"
                    text: editor.webUrl.includes("/apps/calendar") ? "Nextcloud" : "Open in browser"
                    onClicked: CalendarAccounts.openWebFor(editor.ev.account ?? "")
                }
            }
        }
    }
}

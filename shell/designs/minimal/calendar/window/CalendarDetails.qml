import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../blocks"
import ".."

// The window's details card: the selected event (CalendarPopover laid in
// the card) or the editor (CalendarEditor). A card beside the main one, or
// (`floating`) a sheet over the grid in a narrow window.
//   host:     the window content (selected, editing, busy, openMenu)
//   floating: drawn as a raised sheet
Surface {
    id: card

    required property var host
    property bool floating: false

    function focusForm(): void {
        editorLoader.item?.focusForm();
    }
    function save(): void {
        editorLoader.item?.save();
    }

    radius: Look.radiusLarge
    color: Theme.surface
    level: "normal"
    // The details' own height (0 while the editor is open: it fills).
    implicitHeight: card.host.editing === null ? pop.height : 0

    CalendarPopover {
        id: pop
        visible: card.host.editing === null
        width: parent.width
        ev: card.host.selected
        busy: card.host.busy
        host: card.host
        floating: false
        level: "normal"
        color: Theme.surface
        onClosed: Calendar.closePopover()
    }
    Loader {
        id: editorLoader
        anchors.fill: parent
        active: card.host.editing !== null
        onLoaded: Qt.callLater(() => item?.focusForm())

        sourceComponent: CalendarEditor {
            ev: card.host.editing?.ev ?? null
            draft: card.host.editing?.draft ?? null
            host: card.host
            level: "normal"
            color: Theme.surface
            radius: Look.radiusLarge
            onClosed: Calendar.editor = null
        }
    }
}

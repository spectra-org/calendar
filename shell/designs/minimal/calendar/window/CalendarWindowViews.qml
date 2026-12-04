pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../blocks"
import ".."

// The window's view in the main card: Week (seven days, 08-22 fitting
// the height), Day (CalendarDayView), Month (CalendarMonthGrid), Agenda
// (CalendarAgendaView), the search results, or the calm "hidden" note.
//   host: the window content (select, selected, editing, busy, hidden, paneOpen)
Item {
    id: views

    required property var host

    readonly property string current: host.hidden ? "hidden" : CalendarDesk.query !== "" ? "search" : CalendarDesk.view
    readonly property var ghost: host.editing && host.editing.ev === null ? host.editing.draft : null

    function create(day: string, sm: int, em: int): void {
        Calendar.openEditor(host.screen, C.newDraft(day, sm, em, Calendar.target), null);
    }

    Loader {
        anchors.fill: parent
        active: views.current === "week"
        sourceComponent: CalendarWeek {
            shown: CalendarDesk.shown
            base: Theme.surface
            busy: views.host.busy
            ringedId: views.host.selected?.id ?? ""
            canCreate: Calendar.canAdd && !views.host.busy
            ghost: views.ghost
            onEventClicked: (ev, item) => views.host.select(ev, item)
            onCreateRequested: (day, sm, em, item) => views.create(day, sm, em)
        }
    }
    Loader {
        anchors.fill: parent
        active: views.current === "day"
        sourceComponent: CalendarDayView {
            host: views.host
            ghost: views.ghost
            onCreate: (day, sm, em) => views.create(day, sm, em)
        }
    }
    Loader {
        anchors.fill: parent
        active: views.current === "month"
        sourceComponent: CalendarMonthGrid {
            shown: CalendarDesk.shown
            busy: views.host.busy
            ringedId: views.host.selected?.id ?? ""
            onEventClicked: (ev, item) => views.host.select(ev, item)
            onDayClicked: day => CalendarDesk.openDay(day, "day")
        }
    }
    Loader {
        anchors.fill: parent
        active: views.current === "agenda"
        sourceComponent: CalendarAgendaView {
            host: views.host
        }
    }
    Loader {
        anchors.fill: parent
        active: views.current === "search"
        sourceComponent: CalendarSearchView {
            ringedId: views.host.selected?.id ?? ""
            onEventClicked: (ev, item) => views.host.select(ev, item)
        }
    }
    Column {
        visible: views.current === "hidden"
        anchors.centerIn: parent
        spacing: Look.space.sm

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: "visibility_off"
            size: Look.icon.xl
            color: Theme.outline
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            role: "title"
            text: "Calendar hidden while sharing"
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            role: "bodySmall"
            color: Theme.outline
            text: "It comes back when the screen share ends."
        }
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The card's view: the month (at L and expanded with the day list beside
// it; S and M split: the compact month with the list under it; bars and
// heat: the month alone), the week (as many days as fit, WW2), the days or
// the agenda.
//   card: the CalendarWidgetContent it belongs to
Item {
    id: viewBox

    required property var card

    CalendarMonth {
        id: monthView
        visible: viewBox.card.view === "month"
        width: viewBox.card.large ? Math.round(parent.width * (viewBox.card.monthMode === "bars" ? CalendarLook.monthShareBold : CalendarLook.monthShare)) : parent.width
        height: viewBox.card.splitBelow ? fullHeight : parent.height
        rowHeight: viewBox.card.splitBelow ? CalendarLook.splitRow : 0
        marks: viewBox.card.monthMode === "split" ? "dots" : viewBox.card.monthMode
        shown: viewBox.card.shown
        selected: viewBox.card.selected
        showSelection: viewBox.card.large || viewBox.card.splitBelow
        selectionStyle: viewBox.card.splitBelow ? "ring" : "cell"
        look: viewBox.card.look
        busy: viewBox.card.busy
        shareMark: viewBox.card.shareMark
        onDayClicked: day => viewBox.card.pickDay(day)
    }
    CalendarDayList {
        visible: viewBox.card.view === "month" && (viewBox.card.large || viewBox.card.splitBelow)
        x: viewBox.card.large ? monthView.width + Look.padding : 0
        y: viewBox.card.large ? 0 : monthView.height + Look.spacing
        width: parent.width - x
        height: parent.height - y
        day: viewBox.card.selected
        look: viewBox.card.look
        busy: viewBox.card.busy
        shareMark: viewBox.card.shareMark
        fade: viewBox.card.color
        foldPast: viewBox.card.splitBelow
        showNext: viewBox.card.splitBelow
        ringedId: viewBox.card.popEvent?.id ?? ""
        onEventClicked: (ev, item) => viewBox.card.showPopover(ev, item)
    }
    Loader {
        anchors.fill: parent
        active: viewBox.card.view === "week"
        sourceComponent: CalendarWeek {
            shown: viewBox.card.stripFirst
            days: viewBox.card.stripDays
            narrowAxis: viewBox.card.layout === "s" && !viewBox.card.expanded
            base: viewBox.card.color.a > 0.99 ? viewBox.card.color : Look.surfaceColor("normal")
            look: viewBox.card.look
            busy: viewBox.card.busy
            shareMark: viewBox.card.shareMark
            ringedId: viewBox.card.popEvent?.id ?? ""
            onEventClicked: (ev, item) => viewBox.card.showPopover(ev, item)
            canCreate: viewBox.card.canAdd
            ghost: viewBox.card.dragState?.draft ?? null
            onCreateRequested: (day, sm, em, item) => viewBox.card.startNew(day, sm, em, item)
        }
    }
    Loader {
        anchors.fill: parent
        active: viewBox.card.view === "days"
        sourceComponent: CalendarDays {
            shown: viewBox.card.shown
            selected: viewBox.card.selected
            look: viewBox.card.look
            busy: viewBox.card.busy
            shareMark: viewBox.card.shareMark
            ringedId: viewBox.card.popEvent?.id ?? ""
            onDayClicked: day => Calendar.selectDay(day)
            onEventClicked: (ev, item) => viewBox.card.showPopover(ev, item)
        }
    }
    Loader {
        anchors.fill: parent
        active: viewBox.card.view === "agenda"
        sourceComponent: CalendarAgenda {
            from: viewBox.card.shown
            fade: viewBox.card.color
            startAtEnd: viewBox.card.agendaEnd
            look: viewBox.card.look
            busy: viewBox.card.busy
            shareMark: viewBox.card.shareMark
            ringedId: viewBox.card.popEvent?.id ?? ""
            onEventClicked: (ev, item) => viewBox.card.showPopover(ev, item)
        }
    }
}

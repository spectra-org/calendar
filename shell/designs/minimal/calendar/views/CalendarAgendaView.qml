pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../../../modules/calendar/layout.js" as L
import "../../blocks"
import ".."

// The window's Agenda (AA1): the list in a readable CalendarLook.agendaColumn
// column (time and end, title, calendar and place under it, "in 20 min");
// beside it the shown week as a small grid with titles, today's free
// stretches and what is coming. Narrower than CalendarLook.agendaSide (or
// with the details open): the list alone, the card's width.
//   host: the window content (select, selected, busy, paneOpen)
Item {
    id: agendaView

    required property var host

    readonly property bool side: width >= CalendarLook.agendaSide && !host.busy
    readonly property var coming: L.comingUp(Calendar.byDay, Calendar.today, Calendar.nowMs, CalendarDesk.agendaDays)

    CalendarAgenda {
        id: list
        width: agendaView.side ? CalendarLook.agendaColumn : parent.width
        height: parent.height
        from: CalendarDesk.shown
        days: CalendarDesk.agendaDays
        compact: false
        fade: Theme.surface
        busy: agendaView.host.busy
        ringedId: agendaView.host.selected?.id ?? ""
        onEventClicked: (ev, item) => agendaView.host.select(ev, item)
    }

    Column {
        visible: agendaView.side
        x: list.width + Look.space.xl
        width: parent.width - x
        spacing: Look.space.md

        CalendarSideCard {
            width: parent.width
            title: "This week"

            CalendarWeek {
                width: parent.width
                height: Math.max(CalendarLook.weekDay * 3, agendaView.height * 0.5)
                shown: CalendarDesk.shown
                narrowAxis: true
                base: Qt.tint(Theme.surface, Qt.alpha(Theme.surfaceContainerHigh, 0.5))
                ringedId: agendaView.host.selected?.id ?? ""
                onEventClicked: (ev, item) => agendaView.host.select(ev, item)
            }
        }

        CalendarSideCard {
            width: parent.width
            title: "Free today"

            Column {
                width: parent.width
                spacing: Look.space.md

                CalendarFreeChips {
                    width: parent.width
                }
                Label {
                    width: parent.width
                    role: "label"
                    color: Theme.onSurfaceVariant
                    font.capitalization: Font.AllUppercase
                    font.letterSpacing: 0.5
                    text: "Coming up"
                }
                Label {
                    width: parent.width
                    role: "bodySmall"
                    color: Theme.onSurfaceVariant
                    wrapMode: Text.Wrap
                    text: {
                        const c = agendaView.coming;
                        const parts = [c.left + (c.left === 1 ? " event" : " events") + " left today", c.tomorrow + " tomorrow"];
                        if (c.trip)
                            parts.push((c.trip.title || "(no title)") + " in " + c.tripIn + (c.tripIn === 1 ? " day" : " days"));
                        return parts.join(" · ");
                    }
                }
            }
        }
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../../../modules/calendar/layout.js" as L
import "../../blocks"
import ".."

// The window's Day (AD1): the time grid in a CalendarLook.dayColumn
// column (08-22 fit, blocks with title, time and place) and beside it what
// the day means (CalendarDaySide: the next event, free time, tomorrow,
// what is done). Narrower than CalendarLook.daySide: a strip of "Next ·
// Free" chips over the grid. With an event open the details card takes the
// side's place (the grid takes the width).
//   host:  the window content (select, selected, busy, paneOpen)
//   ghost: the new event's draft while it is edited (or null)
//   create(day, sm, em): a drag on the grid
Item {
    id: dayView

    required property var host
    property var ghost: null

    signal create(string day, int sm, int em)

    readonly property string day: CalendarDesk.shown
    readonly property bool side: width >= CalendarLook.daySide && !host.paneOpen && !host.busy
    readonly property bool strip: width < CalendarLook.daySide && !host.busy
    readonly property var nextEv: day === Calendar.today ? (Calendar.eventsOn(day).find(e => !e.all_day && e.t0 > Calendar.nowMs) ?? null) : null
    readonly property var free: L.freeStretches(Calendar.eventsOn(day), day, CalendarLook.fitFrom * 60, CalendarLook.fitTo * 60, day === Calendar.today ? Calendar.nowMinute : -1, 30)

    // Narrow: "Next · 14:00 Dentist · in 20 min", "Free 14:45 – 16:00".
    Flow {
        id: chips
        visible: dayView.strip
        width: parent.width
        height: visible ? implicitHeight : 0
        spacing: Look.space.xs

        Chip {
            visible: dayView.nextEv !== null
            kind: "tonal"
            icon: "schedule"
            text: dayView.nextEv ? "Next · " + CalendarFormat.minute(dayView.nextEv.sm) + " " + (dayView.nextEv.title || "(no title)") + " · " + CalendarFormat.relative(dayView.nextEv) : ""
        }
        Repeater {
            model: dayView.free.slice(0, 3)

            Chip {
                required property var modelData
                kind: "surface"
                text: modelData.toEnd ? "Free " + CalendarFormat.stretch(modelData) : "Free " + CalendarFormat.minute(modelData.s) + " – " + CalendarFormat.minute(modelData.e)
            }
        }
    }

    CalendarWeek {
        id: grid
        anchors.top: chips.bottom
        anchors.topMargin: chips.visible ? Look.space.sm : 0
        anchors.bottom: parent.bottom
        width: dayView.side ? Math.min(CalendarLook.dayColumn, parent.width - CalendarLook.pane - Look.space.lg) : parent.width
        shown: dayView.day
        days: 1
        place: true
        dayNames: false
        base: Theme.surface
        busy: dayView.host.busy
        ringedId: dayView.host.selected?.id ?? ""
        canCreate: Calendar.canAdd && !dayView.host.busy
        ghost: dayView.ghost
        onEventClicked: (ev, item) => dayView.host.select(ev, item)
        onCreateRequested: (d, sm, em, item) => dayView.create(d, sm, em)
    }

    CalendarDaySide {
        visible: dayView.side
        x: grid.width + Look.space.lg
        width: parent.width - x
        height: parent.height
        day: dayView.day
        nextEv: dayView.nextEv
        host: dayView.host
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/layout.js" as L
import "../../blocks"
import ".."

// A day's free stretches as chips ("14:45 – 16:00 · 1 h 15", "after
// 21:00"): CalendarLook.fitFrom to fitTo, from now on today, at least half
// an hour each.
//   day: the day
Flow {
    id: flow

    property string day: Calendar.today

    readonly property var free: L.freeStretches(Calendar.eventsOn(day), day, CalendarLook.fitFrom * 60, CalendarLook.fitTo * 60, day === Calendar.today ? Calendar.nowMinute : -1, 30)

    spacing: Look.space.xs

    Label {
        visible: flow.free.length === 0
        role: "bodySmall"
        color: Theme.outline
        text: "No free time left"
    }
    Repeater {
        model: flow.free

        Chip {
            required property var modelData
            kind: "surface"
            text: CalendarFormat.stretch(modelData)
        }
    }
}

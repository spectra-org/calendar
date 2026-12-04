pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../blocks"
import ".."

// Beside the Day grid (AD1): the next event in full (today; another day:
// its first), the day's free stretches, the next day's first events and,
// today, what is done.
//   day, nextEv, host (select, openMenu)
Column {
    id: side

    required property string day
    property var nextEv: null
    required property var host

    readonly property bool isToday: day === Calendar.today
    readonly property var ev: isToday ? nextEv : (Calendar.eventsOn(day).find(e => !e.all_day) ?? null)
    readonly property string after: C.addDays(day, 1)
    readonly property var later: Calendar.eventsOn(after).slice(0, 3)
    readonly property var done: isToday ? Calendar.eventsOn(day).filter(e => !e.all_day && Calendar.isPast(e)) : []

    spacing: Look.space.md

    CalendarSideCard {
        width: parent.width
        title: side.ev === null ? (side.isToday ? "Next" : "First") : side.isToday ? "Next · " + CalendarFormat.relative(side.ev) : "First"

        Column {
            width: parent.width
            spacing: Look.space.sm

            Label {
                visible: side.ev === null
                role: "bodySmall"
                color: Theme.outline
                text: side.isToday ? "Nothing more today" : "Nothing timed this day"
            }
            Row {
                visible: side.ev !== null
                spacing: Look.space.sm

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Look.space.sm + Look.stroke.ring
                    height: width
                    radius: width / 2
                    color: CalendarFormat.eventColor(side.ev, false)
                }
                Label {
                    role: "title"
                    text: side.ev?.title || "(no title)"
                }
            }
            Repeater {
                model: side.ev === null ? [] : [
                    {
                        icon: "schedule",
                        text: CalendarFormat.minute(side.ev.sm) + " – " + CalendarFormat.minute(side.ev.em) + " · " + CalendarFormat.span(side.ev.em - side.ev.sm)
                    },
                    {
                        icon: "location_on",
                        text: side.ev.location ?? ""
                    },
                    {
                        icon: "notes",
                        text: side.ev.notes ?? ""
                    }
                ].filter(r => r.text !== "")

                Row {
                    required property var modelData
                    width: parent.width
                    spacing: Look.space.md

                    Icon {
                        name: parent.modelData.icon
                        size: Look.icon.md
                        color: Theme.onSurfaceVariant
                    }
                    Label {
                        width: parent.width - Look.icon.md - parent.spacing
                        role: "body"
                        wrapMode: Text.Wrap
                        maximumLineCount: 3
                        elide: Text.ElideRight
                        text: parent.modelData.text
                    }
                }
            }
            Row {
                visible: side.ev !== null
                spacing: Look.space.sm

                Button {
                    visible: side.ev !== null && Calendar.canEdit(side.ev)
                    kind: "filled"
                    size: "sm"
                    icon: "edit"
                    text: "Edit"
                    onClicked: Calendar.openEditor(side.host.screen, C.draftOf(side.ev), side.ev)
                }
                Button {
                    kind: "tonal"
                    size: "sm"
                    icon: "open_in_full"
                    text: "Details"
                    onClicked: side.host.select(side.ev, null)
                }
            }
        }
    }

    CalendarSideCard {
        width: parent.width
        title: side.isToday ? "Free today" : "Free"

        CalendarFreeChips {
            width: parent.width
            day: side.day
        }
    }

    CalendarSideCard {
        width: parent.width
        title: (C.diffDays(Calendar.today, side.after) === 1 ? "Tomorrow · " : "") + Qt.formatDate(C.toDate(side.after), "ddd d")

        Column {
            width: parent.width

            Label {
                visible: side.later.length === 0
                role: "bodySmall"
                color: Theme.outline
                text: "Nothing yet"
            }
            Repeater {
                model: side.later

                CalendarEventRow {
                    id: laterRow
                    required property var modelData
                    width: parent.width
                    ev: modelData
                    day: side.after
                    onClicked: side.host.select(laterRow.modelData, laterRow)
                }
            }
        }
    }

    CalendarSideCard {
        visible: side.done.length > 0
        width: parent.width
        title: "Done today"

        Label {
            width: parent.width
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            wrapMode: Text.Wrap
            text: side.done.map(e => e.title || "(no title)").join(" · ")
        }
    }
}

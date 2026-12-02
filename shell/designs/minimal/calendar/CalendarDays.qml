pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// One week as a strip (weekday, date, dots per day; today's
// date a primary circle, the selected day a surface cell, past days quieter)
// and the selected day's list below (what is over folded, the next one
// "in 20 min"). A click on a day selects it (dayClicked).
//   shown:      any day of the week shown
//   selected:   the selected day
//   look, busy: as CalendarEventRow
//   ringedId:   the event whose popover is open
//   shareMark:  as CalendarEventRow
Item {
    id: daysView

    property string shown: Calendar.today
    property string selected: Calendar.today
    property string look: "quiet"
    property bool busy: false
    property string ringedId: ""
    property string shareMark: CalendarShares.sharedMark

    signal dayClicked(string day)
    signal eventClicked(var ev, Item item)

    readonly property var weekDays: C.days(C.weekOf(shown, Calendar.weekStart), 7)

    Row {
        id: strip
        width: parent.width
        spacing: Look.space.xs

        Repeater {
            model: daysView.weekDays

            Item {
                id: sd
                required property string modelData
                readonly property bool isToday: modelData === Calendar.today
                readonly property bool isSelected: modelData === daysView.selected
                readonly property bool isPast: modelData < Calendar.today
                readonly property var dotColors: {
                    const seen = [];
                    for (const e of Calendar.eventsOn(modelData)) {
                        const c = daysView.busy ? "busy" : (e.color ?? "");
                        if (!seen.includes(c))
                            seen.push(c);
                        if (seen.length === 3)
                            break;
                    }
                    return seen;
                }

                width: (strip.width - 6 * strip.spacing) / 7
                height: col.implicitHeight + Look.space.sm + Look.space.xs

                Rectangle {
                    anchors.fill: parent
                    visible: sd.isSelected
                    radius: Look.radiusNormal
                    color: Look.surfaceColor("high")
                }

                Column {
                    id: col
                    y: Look.space.xs + Look.stroke.ring
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: Look.space.xs

                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        role: "caption"
                        color: sd.isToday ? Theme.primary : Theme.outline
                        text: CalendarFormat.weekdayShort(sd.modelData)
                    }
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: CalendarLook.stripNumber
                        height: width
                        radius: width / 2
                        color: sd.isToday ? Theme.primary : "transparent"

                        Label {
                            anchors.centerIn: parent
                            role: "bodyStrong"
                            tabular: true
                            color: sd.isToday ? Theme.onPrimary : sd.isPast ? Theme.outline : Theme.onSurface
                            text: parseInt(sd.modelData.slice(8), 10)
                        }
                    }
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        height: CalendarLook.dot
                        spacing: CalendarLook.dot - 2
                        opacity: sd.isPast ? CalendarLook.past : 1

                        Repeater {
                            model: sd.dotColors

                            Rectangle {
                                required property string modelData
                                width: CalendarLook.dot
                                height: width
                                radius: width / 2
                                color: modelData === "busy" ? Theme.outline : CalendarFormat.colorOf(modelData)
                            }
                        }
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: daysView.dayClicked(sd.modelData)
                }
            }
        }
    }

    CalendarDayList {
        anchors.top: strip.bottom
        anchors.topMargin: Look.spacing
        anchors.bottom: parent.bottom
        width: parent.width
        day: daysView.selected
        look: daysView.look
        busy: daysView.busy
        countLeft: true
        foldPast: true
        showNext: true
        ringedId: daysView.ringedId
        shareMark: daysView.shareMark
        onEventClicked: (ev, item) => daysView.eventClicked(ev, item)
    }
}

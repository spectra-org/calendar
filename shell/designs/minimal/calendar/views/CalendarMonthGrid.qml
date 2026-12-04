pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../../../modules/calendar/layout.js" as L
import "../../blocks"
import ".."

// The window's Month (AM1): a real grid. Hairline cells, the number at the
// top left (today in a primary circle), weekends a shade darker, the past
// dimmed. All-day and multi-day events are tinted bars (a span one bar
// across its days), timed ones text lines (a dot in the calendar colour,
// the time, the title; cells narrower than CalendarLook.monthTimeMin drop
// the time); a full cell ends in "+N more", which opens the day (as does
// the number). A click on a bar or a line emits eventClicked(ev, item).
//   shown:     any day of the month shown
//   busy:      grey, no titles
//   ringedId:  the selected event
Item {
    id: month

    property string shown: Calendar.today
    property bool busy: false
    property string ringedId: ""

    signal dayClicked(string day)
    signal eventClicked(var ev, Item item)

    readonly property string first: C.gridStart(shown, Calendar.weekStart)
    readonly property string monthKey: shown.slice(0, 7)
    readonly property real cellW: width / 7
    readonly property real cellH: (height - names.height) / 6
    readonly property real numberH: Look.control.sm - Look.space.xs
    readonly property int slots: Math.max(1, Math.floor((cellH - numberH - Look.space.xs) / CalendarLook.monthLine))
    readonly property bool times: cellW >= CalendarLook.monthTimeMin

    Row {
        id: names
        width: parent.width
        height: Look.control.sm

        Repeater {
            model: 7

            Label {
                required property int index
                width: month.cellW
                height: parent.height
                leftPadding: Look.space.sm
                verticalAlignment: Text.AlignVCenter
                role: "caption"
                color: Theme.outline
                text: CalendarFormat.weekdayShort(C.addDays(month.first, index))
            }
        }
    }

    Repeater {
        model: 6

        Item {
            id: weekRow
            required property int index
            readonly property var days: C.days(C.addDays(month.first, index * 7), 7)
            readonly property var layout: L.monthWeek(Calendar.byDay, days, month.slots)
            y: names.height + index * month.cellH
            width: month.width
            height: month.cellH

            Rectangle {
                width: parent.width
                height: Look.stroke.hairline
                color: Look.surfaceColor("high")
            }

            // The cells: the shade, the number, the lines, "+N more".
            Repeater {
                model: weekRow.layout.cells

                Item {
                    id: cell
                    required property var modelData
                    required property int index
                    readonly property string day: modelData.day
                    readonly property bool inMonth: day.slice(0, 7) === month.monthKey
                    readonly property bool isToday: day === Calendar.today
                    readonly property int wd: C.weekday(day)
                    x: index * month.cellW
                    width: month.cellW
                    height: month.cellH

                    Rectangle {
                        anchors.fill: parent
                        anchors.topMargin: Look.stroke.hairline
                        visible: cell.wd === 0 || cell.wd === 6
                        color: Qt.alpha(Theme.surfaceContainer, 0.6)
                    }
                    Rectangle {
                        visible: cell.index > 0
                        width: Look.stroke.hairline
                        height: parent.height
                        color: Look.surfaceColor("high")
                    }

                    Item {
                        anchors.fill: parent
                        opacity: cell.day < Calendar.today ? CalendarLook.past + 0.2 : 1

                        Rectangle {
                            x: Look.space.xs
                            y: Look.space.xs
                            width: month.numberH - Look.space.xs
                            height: width
                            radius: width / 2
                            color: cell.isToday ? Theme.primary : "transparent"

                            Label {
                                anchors.centerIn: parent
                                role: cell.isToday ? "label" : "caption"
                                tabular: true
                                color: cell.isToday ? Theme.onPrimary : cell.inMonth ? Theme.onSurface : Theme.outline
                                text: parseInt(cell.day.slice(8), 10)
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: month.dayClicked(cell.day)
                            }
                        }

                        Column {
                            x: Look.space.xs
                            y: month.numberH + cell.modelData.top * CalendarLook.monthLine
                            width: parent.width - 2 * Look.space.xs

                            Repeater {
                                model: cell.modelData.lines

                                Item {
                                    id: line
                                    required property var modelData
                                    width: month.cellW - 2 * Look.space.xs
                                    height: CalendarLook.monthLine

                                    Rectangle {
                                        visible: line.modelData.id === month.ringedId
                                        anchors.fill: parent
                                        radius: Look.space.xs
                                        color: Theme.primaryContainer
                                    }
                                    Row {
                                        x: Look.space.xs
                                        width: parent.width - x
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: Look.space.xs

                                        Rectangle {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: CalendarLook.dot
                                            height: width
                                            radius: width / 2
                                            color: CalendarFormat.eventColor(line.modelData, month.busy)
                                        }
                                        Label {
                                            id: lineTime
                                            visible: month.times
                                            role: "caption"
                                            tabular: true
                                            color: Theme.onSurfaceVariant
                                            text: CalendarFormat.startOn(line.modelData, cell.day)
                                        }
                                        Label {
                                            width: parent.width - CalendarLook.dot - parent.spacing - (lineTime.visible ? lineTime.width + parent.spacing : 0)
                                            visible: !month.busy
                                            role: "caption"
                                            color: Theme.onSurface
                                            elide: Text.ElideRight
                                            text: line.modelData.title || "(no title)"
                                        }
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: month.eventClicked(line.modelData, line)
                                    }
                                }
                            }
                            Label {
                                visible: cell.modelData.more > 0
                                height: CalendarLook.monthLine
                                leftPadding: Look.space.xs
                                verticalAlignment: Text.AlignVCenter
                                role: "caption"
                                color: Theme.outline
                                text: "+" + cell.modelData.more + " more"

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: month.dayClicked(cell.day)
                                }
                            }
                        }
                    }
                }
            }

            // The bars: all-day and multi-day events, one across their days.
            Repeater {
                model: weekRow.layout.bars

                CalendarBlock {
                    id: bar
                    required property var modelData
                    x: modelData.col * month.cellW + Look.space.xs
                    y: month.numberH + modelData.row * CalendarLook.monthLine + Look.stroke.hairline
                    width: modelData.span * month.cellW - 2 * Look.space.xs
                    height: CalendarLook.monthLine - Look.stroke.ring
                    radius: Look.space.xs
                    hue: CalendarFormat.eventColor(modelData.ev, false)
                    base: Theme.surface
                    busy: month.busy
                    edge: !modelData.contL
                    past: Calendar.isPast(modelData.ev)
                    ringed: modelData.ev.id === month.ringedId

                    Label {
                        visible: !month.busy
                        x: CalendarLook.edge + Look.space.xs
                        width: parent.width - x - Look.space.xs
                        anchors.verticalCenter: parent.verticalCenter
                        role: "caption"
                        color: Theme.onSurface
                        elide: Text.ElideRight
                        text: bar.modelData.ev.title || "(no title)"
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: month.eventClicked(bar.modelData.ev, bar)
                    }
                }
            }
        }
    }
}

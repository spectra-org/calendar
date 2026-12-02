pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// Year (the window's): twelve small months in a 4 x 3 grid, each day
// tinted by how many events it has; today filled in primary, past days
// quieter. Busy: the tint stays (counts only, no text). A
// click on a day emits dayClicked(day), on a month's name monthClicked.
// Days outside what the service keeps (two months back, a year ahead) are
// plain.
//   shown: any day of the year shown
//   busy:  a privacy is in force
Item {
    id: year

    property string shown: Calendar.today
    property bool busy: false

    signal dayClicked(string day)
    signal monthClicked(string day)

    readonly property string first: shown.slice(0, 4) + "-01-01"
    readonly property int cols: width >= 4 * 240 ? 4 : 3
    readonly property real cellW: (width - (cols - 1) * Look.spacing) / cols
    readonly property real cellH: (height - (Math.ceil(12 / cols) - 1) * Look.spacing) / Math.ceil(12 / cols)
    // How many events at most on one day (the tint's top).
    readonly property int peak: {
        let m = 1;
        for (const d in Calendar.byDay)
            m = Math.max(m, Calendar.byDay[d].length);
        return Math.min(m, 6);
    }

    Repeater {
        model: 12

        Surface {
            id: month
            required property int index
            readonly property string day: C.addMonths(year.first, index)
            readonly property string grid: C.gridStart(day, Calendar.weekStart)
            readonly property real dayW: (width - 2 * Look.space.md) / 7
            readonly property real dayH: Math.min(dayW, (height - name.height - 2 * Look.space.md - Look.space.xs) / 7)

            x: (index % year.cols) * (year.cellW + Look.spacing)
            y: Math.floor(index / year.cols) * (year.cellH + Look.spacing)
            width: year.cellW
            height: year.cellH
            radius: Look.radiusNormal
            level: "normal"
            color: Theme.surface

            Label {
                id: name
                x: Look.space.md + Look.space.xs
                y: Look.space.md
                role: "bodyStrong"
                color: C.monthOf(Calendar.today) === month.day ? Theme.primary : Theme.onSurface
                text: CalendarFormat.monthName(month.day)

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: year.monthClicked(month.day)
                }
            }

            Repeater {
                model: 7

                Label {
                    required property int index
                    x: Look.space.md + index * month.dayW
                    y: name.y + name.height + Look.space.xs
                    width: month.dayW
                    height: month.dayH
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    role: "caption"
                    color: Theme.outline
                    text: CalendarFormat.weekdayShort(C.addDays(month.grid, index)).slice(0, 1)
                }
            }

            Repeater {
                model: 42

                Item {
                    id: cell
                    required property int index
                    readonly property string day: C.addDays(month.grid, index)
                    readonly property bool inMonth: C.monthOf(day) === month.day
                    readonly property bool today: day === Calendar.today
                    readonly property int count: inMonth ? Calendar.eventsOn(day).length : 0

                    visible: inMonth
                    x: Look.space.md + (index % 7) * month.dayW
                    y: name.y + name.height + Look.space.xs + (Math.floor(index / 7) + 1) * month.dayH
                    width: month.dayW
                    height: month.dayH

                    Rectangle {
                        anchors.centerIn: parent
                        width: Math.min(parent.width, parent.height) - Look.stroke.ring
                        height: width
                        radius: Look.radiusSmall
                        color: year.busy && !cell.today ? Theme.outline : Theme.primary
                        opacity: cell.today ? 1 : cell.count === 0 ? 0 : 0.12 + 0.5 * Math.min(cell.count, year.peak) / year.peak
                    }
                    Label {
                        anchors.centerIn: parent
                        role: cell.today ? "bodyStrong" : "bodySmall"
                        tabular: true
                        color: cell.today ? Theme.onPrimary : cell.day < Calendar.today ? Theme.onSurfaceVariant : Theme.onSurface
                        text: Number(cell.day.slice(8))
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: year.dayClicked(cell.day)
                    }
                }
            }
        }
    }
}

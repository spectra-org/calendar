import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// The date picker of the edit forms: a month (the widget's own,
// compact, with its dots) under a line with the month's name and ‹ ›.
// A click on a day emits picked(day).
//   day: the picked day (ringed; the month shown first)
Surface {
    id: picker

    property string day: ""
    property string shown: C.monthOf(day || "2026-01-01")

    signal picked(string day)

    onDayChanged: shown = C.monthOf(day)

    width: CalendarLook.pickerWidth
    height: col.implicitHeight + 2 * Look.space.md
    radius: Look.radiusNormal
    floating: true
    level: "high"

    MouseArea {
        anchors.fill: parent
    }

    Column {
        id: col
        x: Look.space.md
        y: Look.space.md
        width: parent.width - 2 * Look.space.md
        spacing: Look.space.sm

        Item {
            width: parent.width
            height: Look.control.sm

            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "title"
                text: CalendarFormat.monthName(picker.shown) + " " + CalendarFormat.year(picker.shown)
            }
            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: Look.space.xs

                IconButton {
                    icon: "chevron_left"
                    size: "sm"
                    kind: "plain"
                    accessibleName: "Previous month"
                    onClicked: picker.shown = C.addMonths(picker.shown, -1)
                }
                IconButton {
                    icon: "chevron_right"
                    size: "sm"
                    kind: "plain"
                    accessibleName: "Next month"
                    onClicked: picker.shown = C.addMonths(picker.shown, 1)
                }
            }
        }
        CalendarMonth {
            width: parent.width
            height: fullHeight
            rowHeight: Look.control.sm
            marks: "dots"
            shown: picker.shown
            selected: picker.day
            showSelection: true
            selectionStyle: "ring"
            onDayClicked: d => picker.picked(d)
        }
    }
}

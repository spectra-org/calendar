import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar/calendar.js" as C
import "../../blocks"
import ".."

// A drag on the week's empty time draws a new event (snapped to
// CalendarLook.snap minutes; a click: one hour); letting go asks for its
// title (week.createRequested). Blocks above take their own clicks; the
// wheel still scrolls.
//   week: the CalendarWeek (axis, colW, hourH, days, weekDays, canCreate)
MouseArea {
    id: drag

    required property var week
    property int col: -1
    property int m0: 0
    property int m1: 0
    property bool dragging: false

    enabled: week.canCreate
    x: week.axis
    width: parent.width - x
    height: parent.height
    preventStealing: true
    cursorShape: Qt.CrossCursor

    function minuteAt(y: real): int {
        return C.snap(y / week.hourH * 60, CalendarLook.snap);
    }
    onPressed: m => {
        drag.col = Math.max(0, Math.min(week.days - 1, Math.floor(m.x / week.colW)));
        drag.m0 = Math.min(1440 - CalendarLook.snap, Math.floor(m.y / week.hourH * 60 / CalendarLook.snap) * CalendarLook.snap);
        drag.m1 = drag.m0;
        drag.dragging = true;
    }
    onPositionChanged: m => drag.m1 = drag.minuteAt(m.y)
    onReleased: {
        let a = Math.min(drag.m0, drag.m1), b = Math.max(drag.m0, drag.m1);
        if (b - a < CalendarLook.snap) {
            a = drag.m0;
            b = Math.min(1440, drag.m0 + 60);
        }
        drag.m0 = a;
        drag.m1 = b;
        week.createRequested(week.weekDays[drag.col], a, b, ghost);
        drag.dragging = false;
    }
    onCanceled: drag.dragging = false

    Rectangle {
        id: ghost
        readonly property int a: Math.min(drag.m0, drag.m1)
        readonly property int b: Math.max(drag.m0, drag.m1)
        visible: drag.dragging && b > a
        x: drag.col * drag.week.colW + Look.stroke.ring
        y: a / 60 * drag.week.hourH + Look.stroke.hairline
        width: drag.week.colW - 2 * Look.stroke.ring
        height: Math.max(drag.week.chipH, (b - a) / 60 * drag.week.hourH - Look.stroke.ring)
        radius: CalendarLook.blockRadius
        color: Qt.alpha(Theme.primary, CalendarLook.tint)
        border.width: Look.stroke.ring
        border.color: Theme.primary
        z: 2

        Label {
            x: Look.space.xs + Look.stroke.ring
            y: Look.stroke.ring
            width: parent.width - 2 * x
            visible: parent.width >= CalendarLook.weekTitleMin
            role: "caption"
            tabular: true
            color: Theme.primary
            elide: Text.ElideRight
            text: CalendarFormat.minute(ghost.a) + " – " + CalendarFormat.minute(ghost.b)
        }
    }
}

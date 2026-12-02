pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The "balanced" look's line under the switch: what is next today.
//   card: the CalendarWidgetContent it belongs to
Row {
    id: todayLine

    required property var card

    spacing: Look.space.sm

    readonly property var next: Calendar.todayLeft[0] ?? null

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: Look.space.sm
        height: width
        radius: width / 2
        color: Theme.primary
    }
    Label {
        id: todayWord
        anchors.verticalCenter: parent.verticalCenter
        role: "label"
        color: Theme.primary
        text: "Today"
    }
    Label {
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - Look.space.sm - todayWord.width - 2 * parent.spacing
        role: "bodySmall"
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: {
            const parts = [CalendarFormat.dayTitle(Calendar.today)];
            const left = Calendar.todayLeft.length;
            parts.push(left === 0 ? "nothing left" : left + " left");
            const n = todayLine.next;
            if (n !== null) {
                const rel = CalendarFormat.relative(n);
                parts.push("next " + CalendarFormat.minute(n.sm) + (todayLine.card.busy ? "" : " " + (n.title || "")) + (rel !== "" ? ", " + rel : ""));
            }
            return parts.join(" · ");
        }
    }
}

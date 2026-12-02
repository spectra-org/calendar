pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The new event's title after a drag on the week, in a small popover.
//   card: the CalendarWidgetContent it belongs to
Surface {
    id: newPop

    required property var card

    height: newLoader.height + 2 * Look.padding
    radius: Look.radiusNormal
    floating: true
    level: "normal"

    Rectangle {
        anchors.fill: parent
        radius: newPop.radius
        color: "transparent"
        border.width: Look.stroke.hairline
        border.color: Look.surfaceColor("high")
    }
    MouseArea {
        anchors.fill: parent
    }
    Loader {
        id: newLoader
        x: Look.padding
        y: Look.padding
        width: parent.width - 2 * Look.padding
        height: item ? item.implicitHeight : 0
        active: newPop.card.dragState !== null
        onLoaded: {
            if (newPop.card.quickText !== "")
                item.text = newPop.card.quickText;
            Qt.callLater(() => item?.focusField());
        }

        sourceComponent: CalendarQuickAdd {
            mode: "title"
            given: newPop.card.dragState?.draft ?? null
            host: newPop.card
            onAdded: Calendar.drag = null
            onMore: d => Calendar.openEditor(newPop.card.screenName, d, null)
        }
    }
}

import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"

// A small card beside a window view (Agenda's week and free time, Day's
// next event, free time, tomorrow): a caps caption, then the content.
//   title: the caption ("Free today")
Rectangle {
    id: card

    property string title: ""
    default property alias content: body.data

    implicitHeight: col.implicitHeight + 2 * Look.space.md
    radius: Look.radiusNormal
    color: Qt.alpha(Theme.surfaceContainerHigh, 0.5)

    Column {
        id: col
        x: Look.space.md
        y: Look.space.md
        width: parent.width - 2 * Look.space.md
        spacing: Look.space.sm

        Label {
            visible: card.title !== ""
            width: parent.width
            role: "label"
            color: Theme.onSurfaceVariant
            font.capitalization: Font.AllUppercase
            font.letterSpacing: 0.5
            elide: Text.ElideRight
            text: card.title
        }
        Item {
            id: body
            width: parent.width
            implicitHeight: childrenRect.height
            height: implicitHeight
        }
    }
}

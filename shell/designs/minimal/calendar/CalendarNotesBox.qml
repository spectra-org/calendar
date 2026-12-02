import QtQuick
import "../../../core"
import ".."
import "../blocks"

// The editor sheet's notes: a box with lines that scrolls with the cursor.
//   text, cursorPosition; edited(text) while it has the focus
Rectangle {
    id: box

    property alias text: notesBox.text
    property alias cursorPosition: notesBox.cursorPosition

    signal edited(string text)

    height: CalendarLook.notesHeight
    radius: Look.radiusInside(Look.radiusLarge)
    color: Theme.surfaceContainerHigh
    border.width: notesBox.activeFocus ? Look.stroke.ring : 0
    border.color: Theme.primary

    StyledFlickable {
        id: notesFlick
        anchors.fill: parent
        anchors.margins: Look.space.md
        contentHeight: notesBox.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        TextEdit {
            id: notesBox
            width: notesFlick.width
            activeFocusOnTab: true
            wrapMode: TextEdit.Wrap
            color: Theme.onSurface
            selectionColor: Theme.primary
            selectedTextColor: Theme.onPrimary
            font.family: Look.fontFamily
            font.pixelSize: Look.type.body.size
            textFormat: TextEdit.PlainText
            onTextChanged: if (activeFocus)
                box.edited(text)
            onCursorRectangleChanged: {
                if (cursorRectangle.y + cursorRectangle.height > notesFlick.contentY + notesFlick.height)
                    notesFlick.contentY = cursorRectangle.y + cursorRectangle.height - notesFlick.height;
                else if (cursorRectangle.y < notesFlick.contentY)
                    notesFlick.contentY = cursorRectangle.y;
            }

            Label {
                visible: notesBox.text === ""
                role: "body"
                color: Theme.outline
                text: "Add notes"
            }
        }
    }
}

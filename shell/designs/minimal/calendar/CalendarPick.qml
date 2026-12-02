import QtQuick
import "../../../core"
import ".."
import "../blocks"

// A pill that opens a picker: the forms' day, calendar and repeat
// fields (md, the field's tone) and the quick-add chips (sm). A leading
// icon or a calendar's colour dot, the text, an optional expand_more.
// Built on ButtonBase (state layer, focus ring, keys).
//   icon:    leading glyph ("" = none)
//   dot:     a calendar colour (role name or #rrggbb; "" = none, wins over icon)
//   text:    the value
//   chevron: an expand_more at the end
//   size:    "sm" | "md"
//   quiet:   the text in onSurfaceVariant (a placeholder value)
//   maxWidth: the most it may take (the text elides)
ButtonBase {
    id: pick

    property string icon: ""
    property string dot: ""
    property string text: ""
    property bool chevron: false
    property string size: "md"
    property bool quiet: false
    // The most it may take (the label elides); set it, not width, to cut it.
    property real maxWidth: 100000

    readonly property int _pad: size === "sm" ? Look.space.md : Look.space.lg

    fill: Theme.surfaceContainerHigh
    contentColor: Theme.onSurface
    implicitWidth: row.implicitWidth + _pad + (chevron ? Look.icon.md + Look.space.sm + Look.space.sm : _pad)
    implicitHeight: Look.control[size] ?? Look.control.md
    Accessible.name: text

    Row {
        id: row
        x: pick._pad
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Rectangle {
            visible: pick.dot !== ""
            anchors.verticalCenter: parent.verticalCenter
            width: Look.calendarChipDot
            height: width
            radius: width / 2
            color: CalendarFormat.colorOf(pick.dot)
        }
        Icon {
            visible: pick.dot === "" && pick.icon !== ""
            anchors.verticalCenter: parent.verticalCenter
            name: pick.icon
            size: Look.icon.sm
            color: Theme.onSurfaceVariant
        }
        Label {
            id: label
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, pick.maxWidth - pick._pad - (pick.chevron ? Look.space.sm : pick._pad) - (pick.dot !== "" || pick.icon !== "" ? Look.icon.sm + row.spacing : 0) - (pick.chevron ? Look.icon.md + row.spacing : 0))
            role: pick.size === "sm" ? "label" : "body"
            color: pick.quiet ? Theme.onSurfaceVariant : Theme.onSurface
            elide: Text.ElideRight
            text: pick.text
        }
    }
    // At the end (a stretched pick: at the far end).
    Icon {
        visible: pick.chevron
        anchors.right: parent.right
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        name: "expand_more"
        size: Look.icon.md
        color: Theme.onSurfaceVariant
    }
}

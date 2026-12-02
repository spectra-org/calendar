pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The calendar widget's footer: the legend. One chip per enabled
// calendar in its colour with its name; a click shows or hides it (hidden:
// hollow and dim; the daemon leaves its events out everywhere). Too many
// for the width: the row scrolls sideways (wheel or drag). The sync state is
// the cloud icon at the end; hovering it shows the line ("synced 2 min
// ago", offline, an error) in place of the chips. With no calendars yet the
// line shows by itself. Busy: dots only, no names (a name like
// "Therapy" says as much as a title).
// A shared calendar has its mark (group or share): `end` after
// the name, `marker` in place of the dot, in the calendar colour.
//   legend: [{account, id, name, color, shown, shared}] (default: Calendar's)
//   busy:   no names
//   status: the sync state (CalendarAccounts.syncStatus's shape)
//   forceLine: show the line as if hovered (gallery)
//   fade:   the colour under the row, for the scroll fades
//   shareMark: "end" | "marker" | "off" (default: Calendar's)
Item {
    id: root

    property var legend: Calendar.legend
    property bool busy: false
    property string shareMark: CalendarShares.sharedMark
    property var status: CalendarAccounts.syncStatus
    // Shows the line as if hovered (gallery).
    property bool forceLine: false
    // The card colour under the row (the scroll fades).
    property color fade: Look.surfaceColor("normal")

    readonly property bool error: status.kind === "error" && !busy
    readonly property bool lineShown: forceLine || cloudHover.hovered || legend.length === 0
    readonly property string line: busy ? "details hidden until sharing ends" : CalendarFormat.syncText(status)

    implicitHeight: CalendarLook.chip

    StyledFlickable {
        id: strip
        anchors.left: parent.left
        anchors.right: cloud.left
        anchors.rightMargin: Look.space.sm
        height: parent.height
        contentWidth: chips.width
        contentHeight: height
        flickableDirection: Flickable.HorizontalFlick
        wheel.axis: "x"
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentWidth > width
        clip: true
        opacity: root.lineShown ? 0 : 1
        visible: opacity > 0
        Behavior on opacity {
            SmallAnim {}
        }

        Row {
            id: chips
            height: parent.height
            spacing: Look.space.xs

            Repeater {
                model: root.legend

                Item {
                    id: chip

                    required property var modelData
                    readonly property bool shown: modelData.shown
                    readonly property color tint: CalendarFormat.colorOf(modelData.color)
                    readonly property var shared: !root.busy && root.shareMark !== "off" && CalendarShares.sharedMarks ? (modelData.shared ?? null) : null
                    readonly property bool glyphMarker: shared !== null && root.shareMark === "marker"

                    width: root.busy ? height : chipRow.implicitWidth + Look.space.sm + Look.space.sm - Look.space.xs / 2
                    height: CalendarLook.chip

                    Rectangle {
                        anchors.fill: parent
                        radius: Look.radiusFull
                        color: chip.shown ? Look.surfaceColor("high") : "transparent"
                        border.width: chip.shown ? 0 : Look.stroke.hairline
                        border.color: Theme.outlineVariant
                        Behavior on color {
                            SmallColorAnim {}
                        }
                    }
                    Row {
                        id: chipRow
                        anchors.verticalCenter: parent.verticalCenter
                        x: root.busy ? (parent.width - width) / 2 : Look.space.sm - Look.space.xs / 2
                        spacing: Look.space.xs + 1

                        Rectangle {
                            visible: !chip.glyphMarker
                            anchors.verticalCenter: parent.verticalCenter
                            width: Look.calendarChipDot
                            height: width
                            radius: width / 2
                            color: chip.shown ? chip.tint : "transparent"
                            border.width: chip.shown ? 0 : Look.stroke.ring
                            border.color: chip.tint
                            opacity: chip.shown ? 1 : 0.7
                        }
                        // marker: the glyph is the dot (hidden: hollow, dimmer).
                        Icon {
                            visible: chip.glyphMarker
                            anchors.verticalCenter: parent.verticalCenter
                            name: CalendarShares.sharedIcon(chip.shared)
                            size: Look.icon.sm
                            filled: chip.shown
                            color: chip.tint
                            opacity: chip.shown ? 1 : 0.7
                        }
                        Label {
                            visible: !root.busy
                            anchors.verticalCenter: parent.verticalCenter
                            role: "label"
                            color: chip.shown ? Theme.onSurface : Theme.outline
                            text: chip.modelData.name
                        }
                        // end: after the name.
                        Icon {
                            visible: chip.shared !== null && root.shareMark === "end"
                            anchors.verticalCenter: parent.verticalCenter
                            name: CalendarShares.sharedIcon(chip.shared)
                            size: Look.icon.sm
                            filled: true
                            color: chip.shown ? Theme.onSurfaceVariant : Theme.outline
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Calendar.setShown(chip.modelData.account, chip.modelData.id, !chip.shown)
                    }
                }
            }
        }
    }

    // Fades at an edge with more chips behind it, so the row reads as one
    // that scrolls.
    Repeater {
        model: [
            {
                atEnd: false,
                on: strip.contentX > 0
            },
            {
                atEnd: true,
                on: strip.contentX + strip.width < strip.contentWidth - 1
            }
        ]

        Rectangle {
            required property var modelData

            x: modelData.atEnd ? strip.x + strip.width - width : strip.x
            width: Look.space.xl
            height: strip.height
            visible: strip.visible && modelData.on
            opacity: strip.opacity
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop {
                    position: 0
                    color: Qt.alpha(root.fade, modelData.atEnd ? 0 : 1)
                }
                GradientStop {
                    position: 1
                    color: Qt.alpha(root.fade, modelData.atEnd ? 1 : 0)
                }
            }
        }
    }

    Label {
        anchors.left: parent.left
        anchors.right: cloud.left
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        horizontalAlignment: root.legend.length === 0 ? Text.AlignLeft : Text.AlignRight
        elide: Text.ElideRight
        role: "caption"
        color: root.error ? Theme.error : Theme.outline
        text: root.line
        opacity: root.lineShown ? 1 : 0
        visible: opacity > 0
        Behavior on opacity {
            SmallAnim {}
        }
    }

    Icon {
        id: cloud
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        name: root.busy ? "visibility_off" : CalendarFormat.syncIcon(root.status)
        size: Look.icon.sm
        color: root.error ? Theme.error : Theme.outline

        HoverHandler {
            id: cloudHover
        }
    }
}

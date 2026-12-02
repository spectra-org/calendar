pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The lock screen's calendar entry, in the weather chip's family (a
// secondaryContainer chip, control.sm high). Read-only, no clicks. Looks:
//   "line+count" (default): "14:00 Dentist · in 20 min" and "+2"
//   "line": "Next 14:00 Dentist · in 20 min"
//   "two": the next two in a rounded box, a dot in each one's colour
//   "count": "3 more today", the next one quietly below
// Nothing left today: "Nothing more today" in a quiet chip (`empty` "text";
// with "hidden" LockView leaves the entry out).
//   look: as above (default: config)
//   pending: today's events not over yet (default: Calendar's)
Item {
    id: entry

    property string look: Calendar.lockConf.look ?? "line+count"
    property var pending: Calendar.todayLeft

    readonly property var next: pending[0] ?? null
    readonly property color fg: Theme.onSecondaryContainer
    readonly property color dim: Qt.alpha(Theme.onSecondaryContainer, 0.7)

    implicitWidth: shown.implicitWidth
    implicitHeight: shown.implicitHeight

    readonly property Item shown: next === null ? emptyChip : look === "two" ? twoBox : look === "count" ? countBox : lineChip

    // "line+count", "line".
    Pill {
        id: lineChip
        visible: entry.shown === lineChip
        orientation: Qt.Horizontal
        thickness: Look.control.sm
        padding: Look.space.md
        spacing: Look.space.sm
        color: Theme.secondaryContainer

        Icon {
            name: "event"
            size: Look.icon.md
            filled: true
            color: entry.fg
        }
        Label {
            visible: entry.look === "line"
            role: "body"
            color: entry.dim
            text: "Next"
        }
        Label {
            role: "bodyStrong"
            tabular: true
            color: entry.fg
            text: entry.next ? (entry.next.t0 <= Calendar.nowMs ? "now" : CalendarFormat.minute(entry.next.sm)) : ""
        }
        Label {
            width: Math.min(implicitWidth, CalendarLook.lockTitle)
            role: "body"
            color: entry.fg
            elide: Text.ElideRight
            text: entry.next?.title || "(no title)"
        }
        Label {
            readonly property string rel: entry.next && entry.next.t0 > Calendar.nowMs ? CalendarFormat.relative(entry.next) : ""
            visible: rel !== ""
            role: "caption"
            tabular: true
            color: entry.dim
            text: "· " + rel
        }
        Rectangle {
            visible: entry.look !== "line" && entry.pending.length > 1
            width: plus.implicitWidth + 2 * Look.space.sm
            height: Look.icon.md
            radius: height / 2
            color: Qt.alpha(entry.fg, CalendarLook.tint)

            Label {
                id: plus
                anchors.centerIn: parent
                role: "label"
                tabular: true
                color: entry.fg
                text: "+" + (entry.pending.length - 1)
            }
        }
    }

    // "two": the next two.
    Rectangle {
        id: twoBox
        visible: entry.shown === twoBox
        implicitWidth: CalendarLook.lockBox
        implicitHeight: twoCol.implicitHeight + 2 * Look.space.sm
        radius: Look.radiusNormal
        color: Theme.secondaryContainer

        Column {
            id: twoCol
            x: Look.space.sm
            y: Look.space.sm
            width: parent.width - 2 * Look.space.sm

            Repeater {
                model: entry.pending.slice(0, 2)

                Row {
                    id: mini
                    required property var modelData
                    required property int index
                    readonly property string rel: index === 0 ? CalendarFormat.relative(modelData) : ""
                    x: Look.space.xs
                    width: parent.width - 2 * Look.space.xs
                    height: Look.icon.lg + Look.stroke.ring
                    spacing: Look.space.sm

                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Look.space.sm
                        height: width
                        radius: width / 2
                        color: CalendarFormat.colorOf(mini.modelData.color ?? "")
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: CalendarLook.timeWidth
                        role: "bodyStrong"
                        tabular: true
                        color: entry.dim
                        text: CalendarFormat.minute(mini.modelData.sm)
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: mini.width - Look.space.sm - CalendarLook.timeWidth - (relLabel.visible ? relLabel.implicitWidth + mini.spacing : 0) - 2 * mini.spacing
                        role: "body"
                        color: entry.fg
                        elide: Text.ElideRight
                        text: mini.modelData.title || "(no title)"
                    }
                    Label {
                        id: relLabel
                        visible: mini.rel !== ""
                        anchors.verticalCenter: parent.verticalCenter
                        role: "caption"
                        color: entry.dim
                        text: mini.rel
                    }
                }
            }
        }
    }

    // "count": the count, the next below.
    Rectangle {
        id: countBox
        visible: entry.shown === countBox
        implicitWidth: countCol.implicitWidth + Look.space.md + Look.space.lg
        implicitHeight: Look.control.lg - Look.stroke.ring
        radius: Look.radiusNormal
        color: Theme.secondaryContainer

        Column {
            id: countCol
            x: Look.space.md
            anchors.verticalCenter: parent.verticalCenter

            Row {
                spacing: Look.space.sm

                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: "event"
                    size: Look.icon.md
                    filled: true
                    color: entry.fg
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    role: "bodyStrong"
                    color: entry.fg
                    text: entry.pending.length + " more today"
                }
            }
            Label {
                x: Look.icon.md + Look.space.sm
                width: Math.min(implicitWidth, CalendarLook.lockTitle)
                role: "caption"
                tabular: true
                color: entry.dim
                elide: Text.ElideRight
                text: entry.next ? "next " + CalendarFormat.minute(entry.next.sm) + " " + (entry.next.title || "") : ""
            }
        }
    }

    // Nothing left today (empty = "text").
    Pill {
        id: emptyChip
        visible: entry.shown === emptyChip
        orientation: Qt.Horizontal
        thickness: Look.control.sm
        padding: Look.space.md
        spacing: Look.space.sm
        color: Theme.secondaryContainer

        Icon {
            name: "event_available"
            size: Look.icon.md
            color: entry.dim
        }
        Label {
            role: "body"
            color: entry.dim
            text: "Nothing more today"
        }
    }
}

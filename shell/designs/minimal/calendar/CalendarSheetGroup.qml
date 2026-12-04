pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// One account's calendars: the account line (its name; the sync state
// only while something is wrong), then a row per calendar: its colour (a ring while hidden), the
// name, what it holds ("8 this month", "read-only", "hidden") and a switch
// that shows or hides it everywhere (calendar_show; the service remembers
// it). A right-click (or hold) on a row: Only this, Show all, Open in
// browser. The calendars sheet and the window's sidebar use it.
//   account:   the account (Calendar.info.accounts' shape)
//   calendars: its calendars (Calendar.legend's shape)
//   month:     a day in the month the counts are for
//   host:      the card or window (openMenu)
//   shareMark: a shared calendar's glyph: "end" (before the switch) |
//              "marker" (in place of the swatch) | "off"
Column {
    id: group

    property var account: ({})
    property var calendars: []
    property string month: Calendar.shownDay
    property var host: null
    property string shareMark: CalendarShares.sharedMark

    readonly property var status: {
        const a = account;
        switch (a.status) {
        case "error":
            return {
                kind: "error",
                error: a.error ?? ""
            };
        case "offline":
            return {
                kind: "offline",
                since: a.offline_since ?? null
            };
        case "syncing":
            return {
                kind: "syncing"
            };
        default:
            return typeof a.last_sync === "number" ? {
                kind: "ok",
                last: a.last_sync
            } : {
                kind: "never"
            };
        }
    }
    readonly property bool trouble: status.kind === "error" || status.kind === "offline"

    function menuFor(cal: var, anchor: Item): void {
        const url = CalendarAccounts.webUrl(cal.account);
        const items = [
            {
                key: "only",
                text: "Only " + cal.name,
                icon: "filter_center_focus"
            },
            {
                key: "all",
                text: "Show all",
                icon: "done_all"
            }
        ];
        if (url !== "")
            items.push({
                key: "web",
                text: url.includes("/apps/calendar") ? "Open in Nextcloud" : "Open in browser",
                icon: "open_in_new"
            });
        host?.openMenu(items, anchor, key => {
            if (key === "only")
                Calendar.showOnly(cal.account, cal.id);
            else if (key === "all")
                Calendar.showAll();
            else if (key === "web")
                CalendarAccounts.openWebFor(cal.account);
        });
    }

    spacing: Look.stroke.ring

    Item {
        width: parent.width
        height: Look.control.sm

        Row {
            x: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.sm

            // The sync state only while something is wrong.
            Icon {
                visible: group.trouble
                anchors.verticalCenter: parent.verticalCenter
                name: CalendarFormat.syncIcon(group.status)
                size: Look.icon.sm
                color: group.status.kind === "error" ? Theme.error : Theme.outline
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "label"
                color: Theme.onSurfaceVariant
                font.capitalization: Font.AllUppercase
                font.letterSpacing: 0.5
                text: group.account.name ?? ""
            }
        }
        Label {
            visible: group.trouble
            anchors.right: parent.right
            anchors.rightMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            color: group.status.kind === "error" ? Theme.error : Theme.outline
            text: CalendarFormat.syncText(group.status)
        }
    }

    Repeater {
        model: group.calendars

        Item {
            id: row
            required property var modelData
            readonly property color tint: CalendarFormat.colorOf(modelData.color)
            readonly property bool readOnly: Calendar.editOn && !modelData.writable
            readonly property var shared: group.shareMark !== "off" && CalendarShares.sharedMarks ? (modelData.shared ?? null) : null
            readonly property bool glyphMarker: shared !== null && group.shareMark === "marker"
            readonly property int count: modelData.shown ? Calendar.monthCount(modelData.account, modelData.id, group.month) : -1

            width: group.width
            height: Look.control.lg

            Rectangle {
                anchors.fill: parent
                radius: Look.radiusInside(Look.radiusNormal)
                color: Theme.onSurface
                opacity: rowHover.hovered ? Look.stateLayer.hover : 0
            }
            Rectangle {
                id: swatch
                visible: !row.glyphMarker
                x: Look.space.sm
                anchors.verticalCenter: parent.verticalCenter
                width: Look.space.md
                height: width
                radius: Look.stroke.ring + 1
                color: row.modelData.shown ? row.tint : "transparent"
                border.width: row.modelData.shown ? 0 : Look.stroke.ring
                border.color: row.tint
            }
            // "marker": the glyph is the swatch (hidden: hollow).
            Icon {
                visible: row.glyphMarker
                x: swatch.x + (swatch.width - width) / 2
                anchors.verticalCenter: parent.verticalCenter
                name: CalendarShares.sharedIcon(row.shared)
                size: Look.icon.sm
                filled: row.modelData.shown
                color: row.tint
            }
            Column {
                anchors.left: swatch.right
                anchors.leftMargin: Look.space.md
                anchors.right: endShare.visible ? endShare.left : toggle.left
                anchors.rightMargin: Look.space.md
                anchors.verticalCenter: parent.verticalCenter

                Row {
                    width: parent.width
                    spacing: Look.space.xs

                    Label {
                        width: Math.min(implicitWidth, parent.width - (lock.visible ? lock.width + parent.spacing : 0))
                        role: "bodyStrong"
                        color: row.modelData.shown ? Theme.onSurface : Theme.onSurfaceVariant
                        elide: Text.ElideRight
                        text: row.modelData.name
                    }
                    Icon {
                        id: lock
                        visible: row.readOnly
                        anchors.verticalCenter: parent.verticalCenter
                        name: "lock"
                        size: Look.icon.sm
                        color: Theme.outline
                    }
                }
                Label {
                    width: parent.width
                    role: "caption"
                    color: Theme.outline
                    elide: Text.ElideRight
                    text: {
                        const parts = [];
                        if (!row.modelData.shown)
                            parts.push("hidden");
                        if (row.shared)
                            parts.push(CalendarShares.sharedText(row.shared));
                        if (row.readOnly)
                            parts.push("read-only");
                        if (row.count >= 0)
                            parts.push(row.count + " this month");
                        return parts.join(" · ");
                    }
                }
            }
            // "end": at the row's end, before the switch.
            Icon {
                id: endShare
                visible: row.shared !== null && group.shareMark === "end"
                anchors.right: toggle.left
                anchors.rightMargin: Look.space.md
                anchors.verticalCenter: parent.verticalCenter
                name: CalendarShares.sharedIcon(row.shared)
                size: Look.icon.sm
                filled: true
                color: Theme.onSurfaceVariant
            }
            HoverHandler {
                id: rowHover
            }
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onClicked: mouse => {
                    if (mouse.button === Qt.RightButton)
                        group.menuFor(row.modelData, row);
                    else
                        Calendar.setShown(row.modelData.account, row.modelData.id, !row.modelData.shown);
                }
                onPressAndHold: group.menuFor(row.modelData, row)
            }
            Switch {
                id: toggle
                anchors.right: parent.right
                anchors.rightMargin: Look.space.sm
                anchors.verticalCenter: parent.verticalCenter
                checked: row.modelData.shown
                accessibleName: row.modelData.name
                onToggled: Calendar.setShown(row.modelData.account, row.modelData.id, !row.modelData.shown)
            }
        }
    }
}

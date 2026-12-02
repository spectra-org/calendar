pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../blocks"

// The calendars sheet: dropped from the header's Calendars
// button over the view, inside the card. Per account a line (its sync
// state and name), then a row per calendar: its colour (a ring while
// hidden), the name, what it holds ("8 this month", "read-only",
// "hidden") and a switch that shows or hides it everywhere (calendar_show;
// the daemon remembers it). A right-click on a row: Only this, Show all,
// Open in browser. Too tall: it scrolls. Esc, the button again or a click
// outside closes it (the card's).
//   legend:  Calendar.legend's shape
//   month:   a day in the month the counts are for
//   host:    the card (openMenu)
//   maxHeight: the most it may take
//   shareMark: a shared calendar's glyph: "end" (before the switch) |
//            "marker" (in place of the swatch) | "off"
Surface {
    id: sheet

    property var legend: Calendar.legend
    property string month: Calendar.shownDay
    property var host: null
    property real maxHeight: 100000
    property string shareMark: CalendarShares.sharedMark

    readonly property var accounts: {
        const out = [];
        for (const a of Calendar.info.accounts ?? []) {
            const cals = legend.filter(c => c.account === a.name);
            if (cals.length > 0)
                out.push({
                    account: a,
                    calendars: cals
                });
        }
        // Calendars of accounts the state doesn't list (gallery, a stale
        // legend): one group each.
        for (const c of legend) {
            if (!out.some(g => g.account.name === c.account))
                out.push({
                    account: {
                        name: c.account,
                        status: "ok"
                    },
                    calendars: legend.filter(x => x.account === c.account)
                });
        }
        return out;
    }
    readonly property bool anyHidden: legend.some(c => !c.shown)

    implicitHeight: Math.min(maxHeight, col.implicitHeight + 2 * Look.space.md)
    radius: Look.radiusNormal
    floating: true
    level: "normal"

    Rectangle {
        anchors.fill: parent
        radius: sheet.radius
        color: "transparent"
        border.width: Look.stroke.hairline
        border.color: Look.surfaceColor("high")
    }

    // Clicks inside stay inside.
    MouseArea {
        anchors.fill: parent
    }

    StyledFlickable {
        id: flick
        x: Look.space.md
        y: Look.space.md
        width: parent.width - 2 * Look.space.md
        height: parent.height - 2 * Look.space.md
        contentHeight: col.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        clip: true

        Column {
            id: col
            width: flick.width
            spacing: Look.space.xs

            Item {
                width: parent.width
                height: Look.control.sm

                Label {
                    x: Look.space.sm
                    anchors.verticalCenter: parent.verticalCenter
                    role: "title"
                    text: "Calendars"
                }
                Button {
                    visible: sheet.anyHidden
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    kind: "tonal"
                    size: "sm"
                    icon: "done_all"
                    text: "Show all"
                    onClicked: Calendar.showAll()
                }
            }

            Repeater {
                model: sheet.accounts

                CalendarSheetGroup {
                    required property var modelData
                    width: col.width
                    account: modelData.account
                    calendars: modelData.calendars
                    month: sheet.month
                    host: sheet.host
                    shareMark: sheet.shareMark
                }
            }

            // The keys.
            Rectangle {
                width: parent.width
                height: Look.stroke.hairline
                color: Look.surfaceColor("high")
            }
            Item {
                width: parent.width
                height: Look.control.sm

                Row {
                    x: Look.space.sm
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: Look.space.xs

                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: "mouse"
                        size: Look.icon.sm
                        color: Theme.outline
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        role: "caption"
                        color: Theme.outline
                        text: "right-click or hold: only this"
                    }
                }
                Label {
                    anchors.right: parent.right
                    anchors.rightMargin: Look.space.sm
                    anchors.verticalCenter: parent.verticalCenter
                    role: "caption"
                    color: Theme.outline
                    text: "Esc closes"
                }
            }
        }
    }
}

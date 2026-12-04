pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// Month: weekday names, six weeks of days. The marks: "dots": one dot
// per calendar of the day (at most three, WM1); balanced
// draws multi-day events as one line across their days. "bars": bars with
// titles (all-day and multi-day solid, timed tinted) as many as fit, then
// "+N". "heat": each day a cell tinted by how many events it has, no marks.
// Today: a filled primary circle (bold look and heat: a primary ring).
// Busy: every mark grey. Days of the other months are quieter. A click on
// a day emits dayClicked(day).
//   shown:         any day of the month shown
//   selected:      the selected day
//   showSelection: draw the selected day ("cell": a surface cell, when a
//                  day list is beside it; "ring": a ring round its number
//                  and its week as a band, heat rings the cell)
// Days before today are a little dimmed.
//   marks:         "dots" | "bars" | "heat"
//   rowHeight:     a week's height (0: six weeks fill the height given)
//   look, busy:    as CalendarEventRow
//   shareMark:     bars only: "end" (the glyph at the bar's right end) |
//                  "marker" (before the title) | "off"; where
//                  the title keeps CalendarLook.weekTitleMin beside it
Item {
    id: month

    property string shown: Calendar.today
    property string selected: Calendar.today
    property bool showSelection: false
    property string selectionStyle: "cell"
    property string marks: "dots"
    property real rowHeight: 0
    property string look: "quiet"
    property bool busy: false
    property string shareMark: CalendarShares.sharedMark

    signal dayClicked(string day)

    readonly property bool bold: look === "bold"
    readonly property bool barsMode: marks === "bars"
    readonly property bool heatMode: marks === "heat"
    readonly property bool dotsMode: !barsMode && !heatMode
    readonly property bool balanced: look === "balanced" && dotsMode
    // Today as a ring (bold, heat) or a filled circle.
    readonly property bool todayRing: bold || heatMode
    readonly property string first: C.gridStart(shown, Calendar.weekStart)
    readonly property string monthKey: shown.slice(0, 7)
    readonly property var gridDays: C.days(first, 42)
    readonly property real cellW: width / 7
    readonly property real cellH: rowHeight > 0 ? rowHeight : (height - names.height - Look.space.xs) / 6
    // The height six weeks take (with rowHeight set: the compact month).
    readonly property real fullHeight: names.height + Look.space.xs + 6 * cellH
    readonly property int number: (bold || barsMode || rowHeight > 0) ? CalendarLook.dayNumber - Look.space.xs : CalendarLook.dayNumber
    // Bars: how many fit under the number (a ring apart, none below the last).
    readonly property int bars: Math.max(1, Math.floor((cellH - (Look.space.xs - 1) - number) / (CalendarLook.bar + Look.stroke.ring)))

    // Balanced: multi-day spans per week (first row of them only).
    readonly property var weekSpans: {
        if (!balanced)
            return [];
        const out = [];
        for (let w = 0; w < 6; w++)
            out.push(C.spans(Calendar.byDay, gridDays.slice(w * 7, w * 7 + 7), e => e.multi).filter(s => s.row === 0));
        return out;
    }

    // The selected day's week as a band (the ring style).
    Rectangle {
        readonly property int row: Math.floor(month.gridDays.indexOf(month.selected) / 7)
        visible: month.showSelection && month.selectionStyle === "ring" && !month.heatMode && row >= 0
        y: grid.y + row * month.cellH
        width: parent.width
        height: month.cellH
        radius: Look.radiusSmall
        color: Look.surfaceColor("high")
    }

    Row {
        id: names
        width: parent.width

        Repeater {
            model: 7

            Label {
                required property int index
                width: month.cellW
                horizontalAlignment: Text.AlignHCenter
                role: "caption"
                color: Theme.outline
                text: CalendarFormat.weekdayShort(month.gridDays[index])
            }
        }
    }

    Grid {
        id: grid
        anchors.top: names.bottom
        anchors.topMargin: Look.space.xs
        columns: 7

        Repeater {
            model: month.gridDays

            Item {
                id: cell
                required property string modelData
                required property int index
                readonly property string day: modelData
                readonly property bool inMonth: day.slice(0, 7) === month.monthKey
                readonly property bool isToday: day === Calendar.today
                readonly property bool isPast: day < Calendar.today
                readonly property bool isSelected: month.showSelection && day === month.selected
                readonly property var evs: Calendar.eventsOn(day)
                // Marks drawn as dots: not the spans' events (balanced).
                readonly property var spanIds: month.balanced ? (month.weekSpans[Math.floor(index / 7)] ?? []).map(s => s.ev.id) : []
                readonly property var dotEvs: evs.filter(e => !spanIds.includes(e.id))
                readonly property var dotColors: {
                    const seen = [];
                    for (const e of dotEvs) {
                        const c = month.busy ? "busy" : (e.color ?? "");
                        if (!seen.includes(c))
                            seen.push(c);
                        if (seen.length === 3)
                            break;
                    }
                    return seen;
                }

                width: month.cellW
                height: month.cellH

                Rectangle {
                    anchors.fill: parent
                    visible: cell.isSelected && month.selectionStyle === "cell" && !month.heatMode
                    radius: Look.radiusSmall
                    color: Look.surfaceColor("high")
                }

                // Heat: the cell tinted by its count; today ringed in
                // primary, the selected day (beside a list) in the subtext
                // colour.
                Rectangle {
                    visible: month.heatMode
                    anchors.fill: parent
                    anchors.margins: Look.space.xs / 2
                    radius: Look.radiusSmall
                    color: Qt.alpha(Theme.primary, (CalendarLook.heat[Math.min(cell.evs.length, 3)] ?? 0) * (cell.inMonth ? 1 : 0.5))
                    border.width: cell.isToday || cell.isSelected ? Look.stroke.ring : 0
                    border.color: cell.isToday ? Theme.primary : Theme.onSurfaceVariant
                }

                Rectangle {
                    id: num
                    y: month.heatMode ? (parent.height - height) / 2 : Look.space.xs - 1
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: month.number
                    height: month.number
                    radius: width / 2
                    color: cell.isToday && !month.todayRing ? Theme.primary : "transparent"
                    border.width: cell.isToday && month.bold && !month.heatMode ? Look.stroke.ring : cell.isSelected && month.selectionStyle === "ring" && !month.heatMode ? Look.stroke.ring : 0
                    border.color: Theme.primary

                    Label {
                        anchors.centerIn: parent
                        role: cell.isToday || (cell.isSelected && month.selectionStyle === "ring") ? "bodyStrong" : (month.number < CalendarLook.dayNumber ? "bodySmall" : "body")
                        tabular: true
                        color: cell.isToday ? (month.todayRing ? Theme.primary : Theme.onPrimary) : !cell.inMonth ? Theme.outline : cell.isPast ? Theme.onSurfaceVariant : Theme.onSurface
                        text: parseInt(cell.day.slice(8), 10)
                    }
                }

                // Bars: what does not fit, beside the number.
                Label {
                    visible: month.barsMode && cell.evs.length > month.bars
                    anchors.left: num.right
                    anchors.leftMargin: Look.stroke.hairline
                    anchors.verticalCenter: num.verticalCenter
                    role: "caption"
                    color: Theme.onSurfaceVariant
                    opacity: cell.inMonth ? 1 : CalendarLook.past
                    text: "+" + (cell.evs.length - month.bars)
                }

                // Dots (quiet and balanced).
                Row {
                    visible: month.dotsMode
                    anchors.top: num.bottom
                    anchors.topMargin: Look.space.xs - 1
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: CalendarLook.dot - 2
                    opacity: cell.inMonth && !cell.isPast ? 1 : CalendarLook.past

                    Repeater {
                        model: cell.dotColors

                        Rectangle {
                            required property string modelData
                            width: CalendarLook.dot
                            height: width
                            radius: width / 2
                            color: modelData === "busy" ? Theme.outline : CalendarFormat.colorOf(modelData)
                        }
                    }
                }

                // Bars with titles.
                Column {
                    visible: month.barsMode
                    anchors.top: num.bottom
                    anchors.topMargin: Look.stroke.ring
                    x: Look.stroke.ring
                    width: parent.width - 2 * Look.stroke.ring
                    spacing: Look.stroke.ring
                    opacity: cell.inMonth ? 1 : CalendarLook.past

                    Repeater {
                        model: month.barsMode ? cell.evs.slice(0, month.bars) : []

                        Rectangle {
                            id: bar
                            required property var modelData
                            readonly property bool solid: (modelData.all_day || modelData.multi) && !month.busy
                            readonly property color hue: CalendarFormat.eventColor(modelData, month.busy)
                            // The title on the first day and at a week start.
                            readonly property bool titled: modelData.d0 === cell.day || cell.index % 7 === 0
                            // The share mark, where the title keeps some room beside it.
                            readonly property var shared: !month.busy && titled && month.shareMark !== "off" && width - 2 * Look.space.xs - CalendarLook.bar - Look.stroke.ring >= CalendarLook.weekTitleMin ? CalendarShares.eventShared(modelData) : null

                            width: parent.width
                            height: CalendarLook.bar
                            radius: Look.space.xs
                            color: solid ? hue : Qt.alpha(hue, CalendarLook.tint)

                            Row {
                                x: Look.space.xs
                                width: parent.width - 2 * Look.space.xs
                                anchors.verticalCenter: parent.verticalCenter
                                visible: !month.busy && bar.titled
                                spacing: Look.stroke.ring

                                Icon {
                                    id: barLead
                                    visible: bar.shared !== null && month.shareMark === "marker"
                                    anchors.verticalCenter: barTitle.verticalCenter
                                    name: CalendarShares.sharedIcon(bar.shared)
                                    size: CalendarLook.bar
                                    filled: true
                                    color: barTitle.color
                                }
                                Label {
                                    id: barTitle
                                    width: Math.min(implicitWidth, parent.width - (barLead.visible ? barLead.width + parent.spacing : 0) - (barShare.visible ? barShare.width + parent.spacing : 0))
                                    role: "caption"
                                    color: bar.solid ? Look.onColour(bar.hue) : CalendarLook.tintText(bar.hue)
                                    elide: Text.ElideRight
                                    text: bar.modelData.title ?? ""
                                }
                            }
                            // end: at the bar's right end.
                            Icon {
                                id: barShare
                                visible: bar.shared !== null && month.shareMark === "end"
                                anchors.right: parent.right
                                anchors.rightMargin: Look.space.xs
                                anchors.verticalCenter: parent.verticalCenter
                                name: CalendarShares.sharedIcon(bar.shared)
                                size: CalendarLook.bar
                                filled: true
                                color: barTitle.color
                            }
                        }
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: month.dayClicked(cell.day)
                }
            }
        }
    }

    // Balanced: a multi-day event as one line across its days, where the
    // dots go.
    Repeater {
        model: month.balanced ? 6 : 0

        Item {
            id: weekRow
            required property int index
            y: grid.y + index * month.cellH + Look.space.xs - 1 + month.number + Look.space.xs - 1
            width: month.width

            Repeater {
                model: month.weekSpans[weekRow.index] ?? []

                Rectangle {
                    required property var modelData
                    readonly property real inset: (month.cellW - month.number) / 2
                    x: modelData.col * month.cellW + (modelData.contL ? 0 : inset)
                    width: modelData.span * month.cellW - (modelData.contL ? 0 : inset) - (modelData.contR ? 0 : inset)
                    height: CalendarLook.span
                    radius: height / 2
                    color: CalendarFormat.eventColor(modelData.ev, month.busy)
                    opacity: modelData.ev.d0.slice(0, 7) === month.monthKey || modelData.ev.d1.slice(0, 7) === month.monthKey ? 1 : CalendarLook.past
                }
            }
        }
    }
}

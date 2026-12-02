pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../blocks"
import ".."

// The window's search results: what the service found for the
// header's text (title, place, notes; shown calendars, the synced range),
// grouped by month, the day before each row, past events quieter; a click
// selects one (the details pane). Nothing found, still searching, an
// error, or hidden while sharing: one quiet line.
//   ringedId: the selected event
//   eventClicked(ev, item)
Item {
    id: view

    property string ringedId: ""
    signal eventClicked(var ev, Item item)

    readonly property var found: CalendarDesk.found
    readonly property var items: {
        const out = [];
        let month = "";
        const evs = found?.events ?? [];
        for (const e of evs) {
            const m = C.monthOf(e.d0);
            if (m !== month) {
                month = m;
                out.push({
                    kind: "head",
                    day: m,
                    n: evs.filter(x => C.monthOf(x.d0) === m).length
                });
            }
            out.push({
                kind: "row",
                ev: e
            });
        }
        return out;
    }
    readonly property string note: {
        if (CalendarDesk.error !== "")
            return "Search failed · " + CalendarWrites.writeError(CalendarDesk.error);
        if (found?.hidden)
            return "Hidden while sharing";
        if (found === null)
            return CalendarDesk.searching ? "Searching…" : "";
        if (found.events.length === 0)
            return "Nothing found for “" + found.text + "”";
        return "";
    }

    Label {
        visible: view.note !== ""
        anchors.horizontalCenter: parent.horizontalCenter
        y: Look.space.xl
        role: "body"
        color: Theme.onSurfaceVariant
        text: view.note
    }

    StyledListView {
        id: list
        anchors.fill: parent
        visible: view.note === ""
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: view.items
        spacing: Look.space.xs
        footer: Item {
            width: list.width
            height: (view.found?.more ?? false) ? Look.control.md : 0

            Label {
                visible: view.found?.more ?? false
                anchors.centerIn: parent
                role: "caption"
                color: Theme.outline
                text: "More found: type more to narrow it down"
            }
        }

        delegate: Item {
            id: entry
            required property var modelData
            width: list.width
            height: modelData.kind === "head" ? Look.control.md : row.height

            Label {
                visible: entry.modelData.kind === "head"
                x: Look.space.sm
                anchors.bottom: parent.bottom
                anchors.bottomMargin: Look.space.xs
                role: "label"
                color: Theme.onSurfaceVariant
                font.capitalization: Font.AllUppercase
                text: entry.modelData.kind === "head" ? CalendarFormat.monthName(entry.modelData.day) + " " + CalendarFormat.year(entry.modelData.day) + " · " + entry.modelData.n : ""
            }
            Label {
                id: date
                visible: entry.modelData.kind === "row"
                x: Look.space.sm
                width: 120
                anchors.verticalCenter: parent.verticalCenter
                role: "body"
                tabular: true
                color: Theme.onSurfaceVariant
                text: entry.modelData.kind === "row" ? CalendarFormat.dayShort(entry.modelData.ev.d0) : ""
            }
            CalendarEventRow {
                id: row
                visible: entry.modelData.kind === "row"
                x: date.x + date.width + Look.space.sm
                width: parent.width - x - Look.space.sm
                ev: entry.modelData.ev ?? null
                ringed: view.ringedId !== "" && (entry.modelData.ev?.id ?? "") === view.ringedId
                onClicked: view.eventClicked(entry.modelData.ev, row)
            }
        }
    }
}

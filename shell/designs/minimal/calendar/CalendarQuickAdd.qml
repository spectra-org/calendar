pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// Quick add: a line, or a title popover. "line": one field
// ("Lunch with Anna tomorrow 13:00 @Café Central #family"); what is typed
// is read by the daemon (calendar_parse, after a short pause) and shown as
// chips before anything is saved: title, day, time, place, calendar. A click
// on the day or the calendar chip picks another (it sticks while typing);
// on the time chip opens the editor. "title": the day and time are given
// (a drag on the week); the field is the title. Enter adds, Tab opens the
// editor with it filled in, Esc is the card's (it closes).
//   mode:  "line" | "title"
//   given: the draft for "title" (day, times, calendar)
//   host:  the card (openMenu, openDate)
//   text:  the typed text (settable: gallery)
//   parsed: the last reading (settable: gallery)
//   added(), more(draft)
FocusScope {
    id: qa

    property string mode: "line"
    property var given: null
    property var host: null
    property alias text: field.text
    property var parsed: null
    property string status: "idle"
    property string errorText: ""

    signal added
    signal more(var draft)

    // Picked on a chip; wins over what is read.
    property var pickedDay: null
    property var pickedCal: null
    property string parseReq: ""
    property bool addWhenRead: false
    property bool alive: true
    Component.onDestruction: alive = false

    readonly property var draft: {
        let d;
        if (mode === "title") {
            d = C.copy(given ?? C.newDraft(Calendar.today, 9 * 60, 10 * 60, Calendar.target));
            d.title = field.text.trim();
        } else if (parsed !== null) {
            d = C.draftOfParsed(parsed, Calendar.target, Calendar.today);
        } else {
            d = C.newDraft(Calendar.today, -1, -1, Calendar.target);
            d.title = field.text.trim();
        }
        if (pickedDay !== null)
            d = C.moveDraft(d, pickedDay);
        if (pickedCal !== null) {
            d.account = pickedCal.account;
            d.calendar = pickedCal.calendar;
        }
        return d;
    }
    readonly property var calInfo: Calendar.legend.find(c => c.account === draft.account && c.id === draft.calendar) ?? null
    readonly property bool reading: readTimer.running || parseReq !== ""
    readonly property bool canAdd: draft.title !== "" && draft.calendar !== "" && status !== "saving" && C.draftProblem(draft) === ""

    implicitHeight: col.implicitHeight

    function focusField(): void {
        field.forceActiveFocus();
    }

    function read(): void {
        if (mode !== "line")
            return;
        const text = field.text.trim();
        if (text === "") {
            parsed = null;
            parseReq = "";
            return;
        }
        const req = CalendarWrites.parse(text, msg => {
            if (!qa.alive || msg.req !== qa.parseReq)
                return;
            qa.parseReq = "";
            if (msg.ok === false) {
                // No daemon: the text is the title, all day today.
                qa.parsed = null;
            } else
                qa.parsed = msg;
            if (qa.addWhenRead) {
                qa.addWhenRead = false;
                qa.add();
            }
        });
        parseReq = req;
    }
    Timer {
        id: readTimer
        interval: CalendarLook.parseDelay
        onTriggered: qa.read()
    }

    function add(): void {
        if (readTimer.running) {
            readTimer.stop();
            read();
        }
        if (parseReq !== "") {
            addWhenRead = true;
            return;
        }
        if (!canAdd)
            return;
        status = "saving";
        CalendarWrites.create(draft, msg => {
            if (!qa.alive)
                return;
            if (msg.ok) {
                qa.status = "idle";
                field.text = "";
                qa.pickedDay = null;
                qa.pickedCal = null;
                qa.parsed = null;
                qa.added();
            } else {
                qa.status = "error";
                qa.errorText = CalendarWrites.writeError(msg.error ?? "");
            }
        });
    }

    function pickDay(anchor: Item): void {
        host?.openDate(draft.day, anchor, d => qa.pickedDay = d);
    }
    function pickCalendar(anchor: Item): void {
        host?.openMenu(Calendar.writable.map(c => ({
                    key: c.account + "/" + c.id,
                    text: c.name,
                    color: c.color,
                    checked: c.account === qa.draft.account && c.id === qa.draft.calendar
                })), anchor, key => {
            const i = key.indexOf("/");
            qa.pickedCal = {
                account: key.slice(0, i),
                calendar: key.slice(i + 1)
            };
        });
    }

    Column {
        id: col
        width: parent.width
        spacing: Look.space.sm

        Field {
            id: field
            width: parent.width
            height: Look.control.md
            focus: true
            icon: qa.mode === "line" ? "add" : ""
            placeholder: qa.mode === "line" ? "Lunch with Anna tomorrow 13:00 @Café #family" : "Title"
            onTextChanged: {
                if (qa.status === "error")
                    qa.status = "idle";
                if (qa.mode === "line" && field.focused)
                    readTimer.restart();
            }
            onAccepted: qa.add()
            onKeyPressed: event => {
                if (event.key === Qt.Key_Tab) {
                    event.accepted = true;
                    qa.more(qa.draft);
                }
            }
        }

        // What it will be.
        Flow {
            width: parent.width
            spacing: Look.space.sm

            CalendarPick {
                visible: qa.mode === "line" && qa.draft.title !== ""
                size: "sm"
                maxWidth: col.width
                icon: "title"
                text: qa.draft.title
                activeFocusOnTab: false
                onClicked: field.forceActiveFocus()
            }
            CalendarPick {
                id: dayChip
                size: "sm"
                maxWidth: col.width
                icon: "calendar_today"
                text: Qt.formatDate(C.toDate(qa.draft.day), "ddd d MMM") + (qa.draft.endDay !== qa.draft.day ? " – " + Qt.formatDate(C.toDate(qa.draft.endDay), "d MMM") : "")
                activeFocusOnTab: false
                onClicked: qa.pickDay(dayChip)
            }
            CalendarPick {
                size: "sm"
                maxWidth: col.width
                icon: "schedule"
                text: qa.draft.all_day ? "all day" : CalendarFormat.minute(qa.draft.sm) + " – " + CalendarFormat.minute(qa.draft.em)
                activeFocusOnTab: false
                onClicked: qa.more(qa.draft)
            }
            CalendarPick {
                visible: qa.draft.location !== ""
                size: "sm"
                maxWidth: col.width
                icon: "location_on"
                text: qa.draft.location
                activeFocusOnTab: false
                onClicked: qa.more(qa.draft)
            }
            CalendarPick {
                id: calChip
                size: "sm"
                maxWidth: col.width
                dot: qa.calInfo?.color ?? ""
                text: qa.calInfo?.name ?? "Calendar"
                quiet: qa.calInfo === null
                chevron: true
                activeFocusOnTab: false
                onClicked: qa.pickCalendar(calChip)
            }
        }

        // Why it was not added, or the keys.
        Item {
            width: parent.width
            height: Look.control.sm

            Row {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - (actions.visible ? actions.width + Look.space.sm : 0)
                spacing: Look.space.sm

                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: qa.status === "error" ? "error" : "keyboard"
                    size: Look.icon.sm
                    color: qa.status === "error" ? Theme.error : Theme.outline
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - Look.icon.sm - parent.spacing
                    role: "caption"
                    color: qa.status === "error" ? Theme.error : Theme.outline
                    elide: Text.ElideRight
                    text: qa.status === "error" ? (qa.errorText ? "Not added · " + qa.errorText : "Not added") : qa.status === "saving" ? "Adding…" : qa.mode === "title" ? "Enter adds" : "Enter adds · Tab: more fields · Esc closes"
                }
            }
            Row {
                id: actions
                visible: qa.mode === "title"
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: Look.space.sm

                Button {
                    kind: "tonal"
                    size: "sm"
                    icon: "tune"
                    text: "More"
                    onClicked: qa.more(qa.draft)
                }
                Button {
                    size: "sm"
                    icon: "check"
                    text: "Add"
                    enabled: qa.canAdd
                    onClicked: qa.add()
                }
            }
        }
    }
}

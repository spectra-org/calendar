pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// The edit form: the small form in the popover and the full one
// in the editor sheet. Title, day and times (two rows, Starts and Ends,
// when it spans days or is full), all day, the calendar (writable shown
// ones), place, notes; full: labels, repeat presets (new events only) and a
// longer notes box. Saving: the Save button says so; an error: "Not saved
// · <why>" with Retry; a conflict (changed on the server since): a banner
// with Reload (drop mine), Overwrite (force) and Save as copy (a new
// event). Enter in a one-line field saves; Esc is the card's (it cancels).
//   ev:     the event changed (null: a new event)
//   draft:  the starting values (C.draftOf / C.newDraft); edits make new
//           objects in `value`
//   full:   the editor sheet's layout
//   host:   the card (openMenu, openDate)
//   status: "idle" | "saving" | "error" | "conflict" (settable: gallery)
//   saved(), cancelled(), more(draft) ("More options")
FocusScope {
    id: form

    property var ev: null
    property var draft: C.newDraft(Calendar.today, 9 * 60, 10 * 60, Calendar.target)
    property bool full: false
    property var host: null
    property string status: "idle"
    property string errorText: ""

    signal saved
    signal cancelled
    signal more(var draft)

    property var value: draft
    // A new draft after the form is up (not the first one) starts over.
    property bool ready: false
    onDraftChanged: {
        if (!ready)
            return;
        load();
        status = "idle";
    }
    // Times typed but not valid yet.
    property bool badStart: false
    property bool badEnd: false
    property bool alive: true
    Component.onDestruction: alive = false

    readonly property bool isNew: ev === null
    readonly property bool twoRows: full || value.endDay !== value.day
    readonly property string problem: badStart || badEnd ? "time not understood" : C.draftProblem(value)
    readonly property bool canSave: value.title.trim() !== "" && problem === "" && value.calendar !== "" && status !== "saving"
    readonly property var calInfo: Calendar.legend.find(c => c.account === value.account && c.id === value.calendar) ?? null
    readonly property int fieldH: Look.control.md

    implicitHeight: col.implicitHeight

    function set(key: string, v: var): void {
        const o = C.copy(value);
        o[key] = v;
        value = o;
        if (ready && (status === "error" || status === "conflict"))
            status = "idle";
    }

    function load(): void {
        value = draft;
        title.text = draft.title;
        place.text = draft.location;
        notesLine.text = draft.notes;
        notesBox.text = draft.notes;
        startTime.text = CalendarFormat.minute(draft.sm);
        endTime.text = form.endText(draft.em);
        badStart = false;
        // Show the start of long text, not its end.
        for (const f of [title, place, notesLine, startTime, endTime])
            f.input.cursorPosition = 0;
        notesBox.cursorPosition = 0;
        badEnd = false;
    }
    Component.onCompleted: {
        load();
        ready = true;
    }

    // 24:00 for an end at midnight (24 h).
    function endText(m: int): string {
        return m === 1440 && Calendar.use24h ? "24:00" : CalendarFormat.minute(m);
    }

    function focusTitle(): void {
        title.forceActiveFocus();
        title.input.selectAll();
    }

    function typedStart(text: string): void {
        const m = C.parseTime(text);
        badStart = m < 0 || m >= 1440;
        if (badStart)
            return;
        // The end keeps the length (same day).
        const len = value.endDay === value.day ? value.em - value.sm : 0;
        const o = C.copy(value);
        o.sm = m;
        if (len > 0 && !endTime.input.activeFocus) {
            o.em = Math.min(1440, m + len);
            endTime.text = form.endText(o.em);
            badEnd = false;
        }
        value = o;
    }
    function typedEnd(text: string): void {
        const m = C.parseTime(text);
        badEnd = m < 0;
        if (!badEnd)
            set("em", m === 0 && value.endDay !== value.day ? 0 : m);
    }

    function done(msg: var): void {
        if (!form.alive)
            return;
        if (msg.ok) {
            status = "idle";
            saved();
        } else if (msg.error === "conflict") {
            status = "conflict";
        } else {
            status = "error";
            errorText = CalendarWrites.writeError(msg.error ?? "");
        }
    }
    function save(force: bool): void {
        if (!canSave && !(status === "conflict" && force))
            return;
        status = "saving";
        if (isNew)
            CalendarWrites.create(value, msg => form.done(msg));
        else
            CalendarWrites.update(ev, value, force, msg => form.done(msg));
    }
    function saveCopy(): void {
        status = "saving";
        CalendarWrites.create(value, msg => form.done(msg));
    }

    function pickDay(anchor: Item, end: bool): void {
        host?.openDate(end ? value.endDay : value.day, anchor, d => {
            if (end) {
                form.set("endDay", d < form.value.day ? form.value.day : d);
            } else {
                form.value = C.moveDraft(form.value, d);
            }
        });
    }
    function pickCalendar(anchor: Item): void {
        const items = Calendar.writable.map(c => ({
                    key: c.account + "/" + c.id,
                    text: c.name,
                    color: c.color,
                    checked: c.account === value.account && c.id === value.calendar
                }));
        host?.openMenu(items, anchor, key => {
            const i = key.indexOf("/");
            const o = C.copy(form.value);
            o.account = key.slice(0, i);
            o.calendar = key.slice(i + 1);
            form.value = o;
        });
    }
    readonly property var repeats: [
        {
            key: "none",
            text: "Does not repeat"
        },
        {
            key: "daily",
            text: "Every day"
        },
        {
            key: "weekly",
            text: "Weekly on " + Qt.formatDate(C.toDate(value.day), "dddd")
        },
        {
            key: "monthly",
            text: "Monthly on day " + parseInt(value.day.slice(8), 10)
        },
        {
            key: "yearly",
            text: "Yearly on " + Qt.formatDate(C.toDate(value.day), "d MMMM")
        }
    ]
    function pickRepeat(anchor: Item): void {
        host?.openMenu(repeats.map(r => ({
                    key: r.key,
                    text: r.text,
                    icon: "",
                    checked: r.key === value.repeat
                })), anchor, key => form.set("repeat", key));
    }

    Column {
        id: col
        width: parent.width
        spacing: form.full ? Look.spacing : Look.space.sm

        // Changed on the server since it was opened.
        CalendarConflictBanner {
            form: form
            width: parent.width
        }

        Caption {
            text: "Title"
        }
        Field {
            id: title
            width: parent.width
            height: form.full ? Look.control.lg : form.fieldH
            placeholder: "Title"
            focus: true
            Component.onCompleted: input.activeFocusOnTab = true
            onTextChanged: form.set("title", text)
            onAccepted: form.save(false)
        }

        Caption {
            visible: form.full
            text: "Calendar"
        }
        // Full: the calendar on its own line.
        CalendarPick {
            id: calPickFull
            visible: form.full
            width: parent.width
            maxWidth: width
            height: form.fieldH
            dot: form.calInfo?.color ?? ""
            text: form.calInfo?.name ?? "Pick a calendar"
            quiet: form.calInfo === null
            chevron: true
            onClicked: form.pickCalendar(calPickFull)
        }
        Item {
            visible: form.full
            width: parent.width
            height: Look.control.sm

            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: Look.space.sm

                Icon {
                    name: "wb_sunny"
                    size: Look.icon.md
                    color: Theme.onSurfaceVariant
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    role: "body"
                    text: "All day"
                }
            }
            Switch {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                checked: form.value.all_day
                accessibleName: "All day"
                onToggled: form.set("all_day", !checked)
            }
        }

        Caption {
            visible: form.twoRows
            text: "Starts"
        }
        // Day and times: one row (the day, from – to), or Starts/Ends rows.
        Row {
            id: startRow
            width: parent.width
            spacing: Look.space.sm

            CalendarPick {
                id: startDay
                readonly property real rest: (form.value.all_day ? 0 : CalendarLook.timeField + parent.spacing) + (form.twoRows || form.value.all_day ? 0 : CalendarLook.timeField + Look.space.md + 2 * parent.spacing)
                width: parent.width - rest
                maxWidth: width
                height: form.fieldH
                icon: "calendar_today"
                text: Qt.formatDate(C.toDate(form.value.day), form.full ? "ddd d MMM yyyy" : "ddd d MMM")
                onClicked: form.pickDay(startDay, false)
            }
            TimeField {
                id: startTime
                visible: !form.value.all_day
                bad: form.badStart
                onTextChanged: if (input.activeFocus)
                    form.typedStart(text)
            }
            Label {
                visible: !form.twoRows && !form.value.all_day
                anchors.verticalCenter: parent.verticalCenter
                width: Look.space.md
                horizontalAlignment: Text.AlignHCenter
                role: "body"
                color: Theme.outline
                text: "–"
            }
        }
        Caption {
            visible: form.twoRows
            text: "Ends"
        }
        Row {
            id: endRow
            visible: form.twoRows
            width: parent.width
            spacing: Look.space.sm

            CalendarPick {
                id: endDayPick
                width: parent.width - (form.value.all_day ? 0 : CalendarLook.timeField + parent.spacing)
                maxWidth: width
                height: form.fieldH
                icon: "calendar_today"
                text: Qt.formatDate(C.toDate(form.value.endDay), form.full ? "ddd d MMM yyyy" : "ddd d MMM")
                onClicked: form.pickDay(endDayPick, true)
            }
            // In the first row while it is one row.
            TimeField {
                id: endTime
                parent: form.twoRows ? endRow : startRow
                visible: !form.value.all_day
                bad: form.badEnd
                onTextChanged: if (input.activeFocus)
                    form.typedEnd(text)
            }
        }

        // Compact: all day and the calendar on one line.
        Item {
            visible: !form.full
            width: parent.width
            height: Look.control.md

            Row {
                id: allDayRow
                anchors.verticalCenter: parent.verticalCenter
                spacing: Look.space.sm

                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    role: "body"
                    color: Theme.onSurfaceVariant
                    text: "All day"
                }
                Switch {
                    anchors.verticalCenter: parent.verticalCenter
                    checked: form.value.all_day
                    accessibleName: "All day"
                    onToggled: form.set("all_day", !checked)
                }
            }
            CalendarPick {
                id: calPickLine
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                maxWidth: parent.width - allDayRow.width - Look.space.md
                height: Look.control.md
                dot: form.calInfo?.color ?? ""
                text: form.calInfo?.name ?? "Calendar"
                quiet: form.calInfo === null
                chevron: true
                onClicked: form.pickCalendar(calPickLine)
            }
        }

        Caption {
            visible: form.full && form.isNew
            text: "Repeat"
        }
        CalendarPick {
            id: repeatPick
            visible: form.full && form.isNew
            width: parent.width
            maxWidth: width
            height: form.fieldH
            icon: "repeat"
            text: form.repeats.find(r => r.key === form.value.repeat)?.text ?? "Does not repeat"
            chevron: true
            onClicked: form.pickRepeat(repeatPick)
        }

        Caption {
            text: "Location"
        }
        Field {
            id: place
            width: parent.width
            height: form.fieldH
            icon: "location_on"
            placeholder: "Add a place"
            Component.onCompleted: input.activeFocusOnTab = true
            onTextChanged: form.set("location", text)
            onAccepted: form.save(false)
        }

        Caption {
            text: "Notes"
        }
        Field {
            id: notesLine
            visible: !form.full
            width: parent.width
            height: form.fieldH
            icon: "notes"
            placeholder: "Add notes"
            Component.onCompleted: input.activeFocusOnTab = true
            onTextChanged: if (input.activeFocus)
                form.set("notes", text)
            onAccepted: form.save(false)
        }
        // Full: a box with lines.
        CalendarNotesBox {
            id: notesBox
            visible: form.full
            width: parent.width
            onEdited: t => form.set("notes", t)
        }

        // What is wrong, or why it was not saved.
        CalendarFormError {
            form: form
            width: parent.width
        }

        // More options (compact), Cancel, Save.
        CalendarFormActions {
            form: form
            visible: !form.full
            width: parent.width
        }
    }

    component Caption: Label {
        visible: form.full
        role: "caption"
        color: Theme.onSurfaceVariant
    }

    component TimeField: Field {
        property bool bad: false
        width: CalendarLook.timeField
        height: form.fieldH
        error: bad
        Component.onCompleted: input.activeFocusOnTab = true
        onAccepted: form.save(false)
    }
}

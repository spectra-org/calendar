pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../../../modules/calendar/keys.js" as K
import "../../blocks"
import ".."

// The calendar window's content: the sidebar (folds with
// the header's menu button, Ctrl+B), the header (‹ › Today, title, search,
// the views) over the view (Day, Week, Month, Agenda, Year, or the search
// results), and the side pane: the selected event's details (CalendarPopover
// laid in the pane) or the editor (CalendarEditor; New event, n, a drag on
// Week or Day, Edit, e). Menus and the date picker over everything
// (CalendarOverlay), the undo snackbar at the foot, the cheat sheet on `?`.
// Keys from modules/calendar/keys.js; Esc closes the menu, the sheet, the
// editor, the search, the selection, then nothing (never the window).
// While a screen is shared (busy): grey blocks, no names, no search, no
// calendars, no editor; hidden: one calm line.
FocusScope {
    id: root

    readonly property string screen: CalendarDesk.screen
    readonly property bool busy: Calendar.privacy === "busy"
    readonly property bool hidden: Calendar.privacy === "hidden"
    readonly property var selected: Calendar.popScreen === screen ? Calendar.popEvent : null
    readonly property var editing: Calendar.editor?.screen === screen ? Calendar.editor : null
    // The accounts page in the main area (the sidebar's Accounts row),
    // also while there is no account at all: Add account first.
    readonly property bool accounts: CalendarDesk.page === "accounts" || Calendar.noAccounts
    readonly property bool paneOpen: (selected !== null || editing !== null) && !hidden && !accounts
    readonly property bool sidebarShown: CalendarDesk.sidebar && (!paneOpen || width >= CalendarLook.roomy)
    property bool sheetOpen: false

    // The forms' and the sidebar's menus and date picker.
    function openMenu(items: var, anchor: Item, cb: var): void {
        overlay.openMenu(items, anchor, cb);
    }
    function openDate(day: string, anchor: Item, cb: var): void {
        overlay.openDate(day, anchor, cb);
    }

    function select(ev: var): void {
        if (ev)
            Calendar.openPopover(ev, screen);
    }
    // A new event on the shown day: the next full hour today, else 09:00.
    function newEvent(): void {
        if (!Calendar.canAdd || busy)
            return;
        const day = CalendarDesk.shown;
        const sm = day === Calendar.today ? Math.min(23 * 60, (Math.floor(Calendar.nowMinute / 60) + 1) * 60) : 9 * 60;
        Calendar.openEditor(screen, C.newDraft(day, sm, sm + 60, Calendar.target), null);
    }
    function editSelected(): void {
        if (selected && Calendar.canEdit(selected))
            Calendar.openEditor(screen, C.draftOf(selected), selected);
    }
    // ↑ ↓: the previous or next event of what the view shows.
    function selectNext(n: int): void {
        const r = CalendarDesk.rangeOf(CalendarDesk.view, CalendarDesk.shown);
        const list = CalendarDesk.query !== "" ? (CalendarDesk.found?.events ?? []) : Calendar.events.filter(e => e.d0 < r.to && e.d1 >= r.from);
        if (list.length === 0)
            return;
        const i = selected ? list.findIndex(e => e.id === selected.id) : -1;
        select(list[Math.max(0, Math.min(list.length - 1, i < 0 ? (n > 0 ? 0 : list.length - 1) : i + n))]);
    }

    function run(act: string, arg: var): void {
        // A view's key leaves the accounts page.
        if (!["help", "sidebar", "sync"].includes(act))
            CalendarDesk.page = "";
        switch (act) {
        case "view":
            CalendarDesk.clearSearch();
            CalendarDesk.setView(arg);
            break;
        case "today":
            CalendarDesk.goToday();
            break;
        case "step":
            CalendarDesk.step(arg);
            break;
        case "search":
            header.focusSearch();
            break;
        case "sync":
            CalendarLink.send({
                type: "calendar_sync"
            });
            break;
        case "sidebar":
            CalendarDesk.toggleSidebar();
            break;
        case "help":
            sheetOpen = !sheetOpen;
            break;
        case "new":
            newEvent();
            break;
        case "select":
            selectNext(arg);
            break;
        case "edit":
            editSelected();
            break;
        case "delete":
            if (selected && Calendar.canEdit(selected))
                CalendarWrites.remove(selected, false);
            break;
        }
    }
    function closeTop(): bool {
        if (overlay.kind !== "")
            overlay.close();
        else if (sheetOpen)
            sheetOpen = false;
        else if (accounts)
            CalendarDesk.page = "";
        else if (editing !== null)
            Calendar.editor = null;
        else if (CalendarDesk.query !== "")
            CalendarDesk.clearSearch();
        else if (selected !== null)
            Calendar.closePopover();
        else
            return false;
        root.forceActiveFocus();
        return true;
    }

    Keys.onPressed: e => {
        const c = K.combo(e.key, e.text, e.modifiers);
        if (c === "escape") {
            e.accepted = closeTop();
            return;
        }
        if (c === "ctrl+enter" && editing !== null) {
            editorLoader.item?.save();
            e.accepted = true;
            return;
        }
        const f = root.Window.activeFocusItem;
        const field = f !== null && f.cursorPosition !== undefined && f.readOnly !== true;
        if ((editing !== null || accounts) && !c.startsWith("ctrl+"))
            return;
        const r = K.step(c, {
            field: field
        });
        if (r.act !== null) {
            run(r.act, r.arg);
            e.accepted = true;
        }
    }

    // The pane's popover asks to edit: the editor takes the pane.
    Connections {
        target: Calendar
        function onPopModeChanged() {
            if (Calendar.popMode === "edit" && Calendar.popScreen === root.screen && Calendar.popEvent)
                Calendar.openEditor(root.screen, C.draftOf(Calendar.popEvent), Calendar.popEvent);
        }
    }
    // The keyboard comes back here when the editor or a selection closes.
    onEditingChanged: {
        if (editing === null)
            Qt.callLater(() => root.forceActiveFocus());
    }

    Row {
        id: body
        x: Look.space.md
        y: Look.space.md
        width: parent.width - 2 * Look.space.md
        height: parent.height - 2 * Look.space.md
        spacing: Look.space.md

        CalendarSidebar {
            id: sidebar
            visible: root.sidebarShown
            height: body.height
            host: root
            busy: root.busy || root.hidden
        }

        Item {
            id: main
            width: body.width - (sidebar.visible ? sidebar.width + body.spacing : 0) - (pane.visible ? pane.width + body.spacing : 0)
            height: body.height

            // The accounts page; hidden while a screen is shared.
            Loader {
                anchors.fill: parent
                active: root.accounts
                sourceComponent: (root.busy || root.hidden) ? sharingNote : accountsPage
            }
            Component {
                id: accountsPage
                CalendarAccountsPage {}
            }
            Component {
                id: sharingNote
                Item {
                    Label {
                        anchors.centerIn: parent
                        role: "title"
                        text: "Accounts hidden while sharing"
                    }
                }
            }

            CalendarHeader {
                id: header
                visible: !root.accounts
                width: parent.width
                compact: root.paneOpen
                busy: root.busy || root.hidden
                onDone: root.forceActiveFocus()
            }

            Item {
                id: view
                visible: !root.accounts
                anchors.top: header.bottom
                anchors.topMargin: Look.space.md
                width: parent.width
                height: parent.height - header.height - Look.space.md
                clip: true

                readonly property string current: root.hidden ? "hidden" : CalendarDesk.query !== "" ? "search" : CalendarDesk.view

                Loader {
                    anchors.fill: parent
                    active: view.current === "week" || view.current === "day"
                    sourceComponent: CalendarWeek {
                        shown: CalendarDesk.shown
                        days: view.current === "day" ? 1 : 7
                        hourHeight: CalendarLook.windowHour
                        busy: root.busy
                        ringedId: root.selected?.id ?? ""
                        canCreate: Calendar.canAdd && !root.busy
                        ghost: root.editing && root.editing.ev === null ? root.editing.draft : null
                        onEventClicked: (ev, item) => root.select(ev)
                        onCreateRequested: (day, sm, em, item) => Calendar.openEditor(root.screen, C.newDraft(day, sm, em, Calendar.target), null)
                    }
                }
                Loader {
                    anchors.fill: parent
                    active: view.current === "month"
                    sourceComponent: CalendarMonth {
                        shown: CalendarDesk.shown
                        selected: CalendarDesk.shown
                        showSelection: CalendarDesk.anchor !== ""
                        marks: "bars"
                        busy: root.busy
                        onDayClicked: day => CalendarDesk.openDay(day, "day")
                    }
                }
                Loader {
                    anchors.fill: parent
                    active: view.current === "agenda"
                    sourceComponent: CalendarAgenda {
                        from: CalendarDesk.shown
                        busy: root.busy
                        ringedId: root.selected?.id ?? ""
                        onEventClicked: (ev, item) => root.select(ev)
                    }
                }
                Loader {
                    anchors.fill: parent
                    active: view.current === "year"
                    sourceComponent: CalendarYear {
                        shown: CalendarDesk.shown
                        busy: root.busy
                        onDayClicked: day => CalendarDesk.openDay(day, "day")
                        onMonthClicked: day => CalendarDesk.openDay(day, "month")
                    }
                }
                Loader {
                    anchors.fill: parent
                    active: view.current === "search"
                    sourceComponent: CalendarSearchView {
                        ringedId: root.selected?.id ?? ""
                        onEventClicked: (ev, item) => root.select(ev)
                    }
                }
                Column {
                    visible: view.current === "hidden"
                    anchors.centerIn: parent
                    spacing: Look.space.sm

                    Icon {
                        anchors.horizontalCenter: parent.horizontalCenter
                        name: "visibility_off"
                        size: Look.icon.xl
                        color: Theme.outline
                    }
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        role: "title"
                        text: "Calendar hidden while sharing"
                    }
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        role: "bodySmall"
                        color: Theme.outline
                        text: "It comes back when the screen share ends."
                    }
                }
            }
        }

        // The details or the editor.
        Item {
            id: pane
            visible: root.paneOpen
            width: CalendarLook.pane
            height: body.height

            Surface {
                visible: root.editing === null
                anchors.fill: parent
                radius: Look.radiusInside(Look.radiusLarge)
                level: "high"
                bordered: false

                CalendarPopover {
                    width: parent.width
                    ev: root.selected
                    busy: root.busy
                    host: root
                    floating: false
                    level: "high"
                    onClosed: Calendar.closePopover()
                }
            }
            Loader {
                id: editorLoader
                anchors.fill: parent
                active: root.editing !== null
                onLoaded: Qt.callLater(() => item?.focusForm())

                sourceComponent: CalendarEditor {
                    ev: root.editing?.ev ?? null
                    draft: root.editing?.draft ?? null
                    host: root
                    level: "high"
                    radius: Look.radiusInside(Look.radiusLarge)
                    onClosed: Calendar.editor = null
                }
            }
        }
    }

    CalendarUndoSnack {
        visible: undoItem !== null && !root.hidden
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Look.space.xl
        width: Math.min(480, parent.width - 2 * Look.space.xl)
        z: 3
    }

    // `?`: the keys.
    KeysOverlay {
        anchors.fill: parent
        visible: root.sheetOpen
        z: 4
        groups: K.sheet()
        onClosed: root.sheetOpen = false
    }

    CalendarOverlay {
        id: overlay
        anchors.fill: parent
        z: 5
    }
}

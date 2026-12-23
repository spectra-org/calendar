pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../.."
import "../../../../modules/calendar"
import "../../../../modules/calendar/calendar.js" as C
import "../../../../modules/calendar/keys.js" as K
import "../../blocks"
import ".."

// The calendar window's content (CA1): three cards on the window, the
// sidebar (Ctrl+B), the main card (CalendarHeader over the view: Day,
// Week, Month, Agenda or the search results, CalendarWindowViews) and the
// details card (CalendarDetails: the selected event or the editor; New
// event, n, a drag on Week or Day, Edit, e); the sidebar stays while the
// details are open. Under CalendarLook.narrow the sidebar is a drawer
// behind the header's menu button and the details a sheet over the side of
// the grid away from the event. Menus and the date picker over everything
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
    readonly property bool narrow: width < CalendarLook.narrow
    readonly property bool sidebarShown: CalendarDesk.sidebar && !narrow
    // Narrow: the sidebar drawer is open.
    property bool drawer: false
    onNarrowChanged: drawer = false
    // Narrow: the details sheet goes to the side away from the event: the
    // left in Week and Month when it is in the second half of the week.
    readonly property bool sheetLeft: selected !== null && (CalendarDesk.view === "week" || CalendarDesk.view === "month") && CalendarDesk.query === "" && (C.weekday(selected.d0) - Calendar.weekStart + 7) % 7 >= 4
    property bool sheetOpen: false
    // The strip above the cards for the window's own buttons (none without them).
    readonly property real barHeight: controls.shown ? Look.control.sm + 2 * Look.space.xs : 0
    readonly property real inset: barHeight > 0 ? barHeight : Look.space.md

    // The forms' and the sidebar's menus and date picker.
    function openMenu(items: var, anchor: Item, cb: var): void {
        overlay.openMenu(items, anchor, cb);
    }
    function openDate(day: string, anchor: Item, cb: var): void {
        overlay.openDate(day, anchor, cb);
    }

    function select(ev: var, item: Item): void {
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
        select(list[Math.max(0, Math.min(list.length - 1, i < 0 ? (n > 0 ? 0 : list.length - 1) : i + n))], null);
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
        else if (drawer)
            drawer = false;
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
            (narrow ? sheet : pane).save();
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

    // Three cards on the window: the sidebar, the main card (header and
    // view), the details; narrow: the sidebar a drawer over the main card,
    // the details a sheet on the side of the grid away from the event.
    Row {
        id: body
        x: Look.space.md
        y: root.inset
        width: parent.width - 2 * Look.space.md
        height: parent.height - root.inset - Look.space.md
        spacing: Look.space.md

        Item {
            visible: root.sidebarShown && !root.narrow
            width: CalendarLook.sidebar
            height: body.height
        }

        Surface {
            id: main
            width: body.width - (root.sidebarShown && !root.narrow ? CalendarLook.sidebar + body.spacing : 0) - (root.paneOpen && !root.narrow ? CalendarLook.pane + body.spacing : 0)
            height: body.height
            radius: Look.radiusLarge
            color: Theme.surface

            // The accounts page; hidden while a screen is shared.
            Loader {
                anchors.fill: parent
                anchors.margins: Look.space.md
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
                x: Look.space.md
                y: Look.space.md
                width: parent.width - 2 * Look.space.md
                narrow: root.narrow
                busy: root.busy || root.hidden
                host: root
                onDone: root.forceActiveFocus()
                onMenuClicked: root.drawer = !root.drawer
            }

            CalendarWindowViews {
                id: view
                visible: !root.accounts
                host: root
                x: Look.space.md
                anchors.top: header.bottom
                anchors.topMargin: Look.space.md
                anchors.bottom: parent.bottom
                anchors.bottomMargin: Look.space.md
                width: parent.width - 2 * Look.space.md
                clip: true
            }
        }

        CalendarDetails {
            id: pane
            visible: root.paneOpen && !root.narrow
            width: CalendarLook.pane
            height: body.height
            host: root
        }
    }

    // Narrow: the sidebar as a drawer over the main card.
    MouseArea {
        anchors.fill: parent
        visible: root.narrow && root.drawer
        onClicked: root.drawer = false

        Rectangle {
            anchors.fill: parent
            color: Theme.scrim
            opacity: 0.4
        }
    }
    CalendarSidebar {
        id: sidebar
        visible: root.sidebarShown || (root.narrow && root.drawer)
        x: Look.space.md
        y: root.inset
        height: body.height
        host: root
        busy: root.busy || root.hidden
        floating: root.narrow
        z: 1
    }

    // Narrow: the details as a sheet over the side of the grid away from
    // the event.
    CalendarDetails {
        id: sheet
        visible: root.paneOpen && root.narrow
        x: root.sheetLeft ? main.x + body.x + Look.space.md : main.x + body.x + main.width - width - Look.space.md
        y: body.y + header.y + header.height + Look.space.md
        width: Math.min(CalendarLook.pane, main.width / 2)
        height: implicitHeight > 0 ? Math.min(implicitHeight, body.height - y) : body.height - y
        host: root
        floating: true
        z: 2
    }

    // The empty strip moves the window when the desktop draws no title bar;
    // the window's own minimize, maximize and close at its end.
    WindowDragArea {
        width: root.width
        height: root.barHeight
    }
    Item {
        x: root.width - Look.space.md - controls.width
        y: 0
        width: controls.width
        height: root.barHeight
        z: 6
        WindowControls {
            id: controls
            anchors.verticalCenter: parent.verticalCenter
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

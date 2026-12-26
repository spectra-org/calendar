pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell
import QtQuick
import "../../core"
import "calendar.js" as C

// Calendar state. Data only, no visuals. The calendar service
// (CalendarLink) syncs, expands repeating events and applies privacy; this
// holds the configuration (its `state.calendar`; the widget's monitors come
// from the host, `hostWidget`), asks for the days the widget shows (plus today, for the
// lock entry) and indexes the reply per day. It also keeps the widget's
// navigation (view, shown month or week, selected day), which widget is
// expanded and the open event popover. Event text is never logged.
Singleton {
    id: root

    // Equal to CalendarInfo's default, used without a daemon.
    readonly property var defaultInfo: ({
            enable: false,
            week_start: "monday",
            time_format: "24h",
            widget: {
                enable: true,
                monitor: "main",
                monitors: [],
                position: "top-left",
                size: "m",
                view: "agenda",
                look: "quiet",
                expand: true,
                follow: "covered",
                follow_monitors: [],
                follow_targets: [],
                height: null,
                toggles: "sheet",
                month: "split",
                shared_mark: "end"
            },
            lock: {
                look: "line+count",
                empty: "hidden"
            },
            sharing: "busy",
            private: "none",
            accounts: [],
            from: "",
            to: ""
        })
    readonly property var info: CalendarLink.info ?? defaultInfo
    // The service answered and has no account: the window shows its
    // accounts page (Add account), as home's overview does.
    readonly property bool noAccounts: (CalendarLink.info ?? null) !== null && (CalendarLink.info.accounts ?? []).length === 0
    // The host (Spectra's shell) resolves monitor roles: `hosted`
    // while its daemon is connected, `hostWidget` its state.calendar.widget
    // (monitors, follow_targets). Hosted but not resolved yet: no widget
    // (never a flash on the wrong screen); not hosted: the largest screen.
    property bool hosted: false
    property var hostWidget: null
    readonly property var widgetConf: {
        const w = Object.assign({}, info.widget ?? defaultInfo.widget);
        w.monitors = hostWidget?.monitors ?? [];
        w.follow_targets = hostWidget?.follow_targets ?? [];
        return w;
    }
    readonly property var lockConf: info.lock ?? defaultInfo.lock
    readonly property bool enabled: info.enable === true

    // 1 Monday, 0 Sunday.
    readonly property int weekStart: info.week_start === "sunday" ? 0 : 1
    readonly property bool use24h: info.time_format !== "12h"
    // What the daemon applies now: "none" | "busy" | "hidden".
    readonly property string privacy: {
        const p = info.private ?? "none";
        return (p === "busy" || p === "hidden") ? p : "none";
    }

    // SPECTRA_CALENDAR_DEBUG=1 logs each reply's event count and range
    // (never event text).
    readonly property bool debug: Quickshell.env("SPECTRA_CALENDAR_DEBUG") === "1"

    // --- Now ---------------------------------------------------------------

    // fixedNow: a Date that stops the clock (gallery only).
    property var fixedNow: null
    property var liveNow: new Date()
    readonly property var now: fixedNow ?? liveNow
    readonly property real nowMs: now.getTime()
    readonly property string today: C.localDay(now)
    readonly property int nowMinute: now.getHours() * 60 + now.getMinutes()

    // Reads the wall clock every second and moves on at a new minute (so today
    // turns at midnight): a timer aimed at the next minute runs on the
    // monotonic clock and would be late by the time spent asleep.
    Timer {
        running: root.fixedNow === null
        repeat: true
        interval: 1000
        onTriggered: {
            const t = new Date();
            if (Math.floor(t.getTime() / 60000) !== Math.floor(root.liveNow.getTime() / 60000))
                root.liveNow = t;
        }
    }

    // --- Navigation --------------------------------------------------------

    // The view "auto" starts with (Agenda at every size), and the L
    // layout's.
    readonly property string sizeView: "agenda"
    readonly property string configView: ["month", "week", "agenda", "days"].includes(widgetConf.view) ? widgetConf.view : ""
    // Picked in the header switch, collapsed and expanded apart ("" = the
    // default). Kept while the shell runs.
    property string pickedView: ""
    property string pickedViewL: ""
    // Month, Week and Agenda at every size.
    readonly property string collapsedView: pickedView || configView || sizeView
    // The month view: "split", "bars" or "heat".
    readonly property string monthLook: ["split", "bars", "heat"].includes(widgetConf.month) ? widgetConf.month : "split"
    readonly property string expandedView: pickedViewL || configView || sizeView

    // A day in the shown month or week, or the agenda's first day ("" = today).
    property string anchor: ""
    readonly property string shownDay: anchor || today
    // The selected day (L day list, Days view; "" = today).
    property string selected: ""
    readonly property string selectedDay: selected || today

    // The screen whose widget is expanded ("" = none).
    property string expandedOn: ""
    // The open event popover: the event and the screen, or null.
    property var popEvent: null
    property string popScreen: ""

    function viewFor(expanded: bool): string {
        return expanded ? expandedView : collapsedView;
    }

    function pickView(view: string, expanded: bool): void {
        closePopover();
        if (expanded)
            pickedViewL = view;
        else
            pickedView = view;
    }

    // ‹ ›: a month in Month, a day in a week of fewer than seven days
    // (`days` 1-6, the widget's strip; 0: none), a week elsewhere.
    function step(view: string, n: int, days: int): void {
        closePopover();
        if (view === "month") {
            anchor = C.addMonths(shownDay, n);
            // The day list shows the month's first day (today in its month).
            selected = C.monthOf(today) === anchor ? "" : anchor;
            return;
        }
        if (view === "week" && days > 0 && days < 7) {
            const d = C.addDays(shownDay, n);
            anchor = d === today ? "" : d;
            return;
        }
        anchor = C.addDays(shownDay, 7 * n);
        if (view === "week" || view === "days") {
            // Keep the selected weekday in the new week.
            selected = C.addDays(selectedDay, 7 * n);
        }
    }

    function goToday(): void {
        closePopover();
        anchor = "";
        selected = "";
    }

    function selectDay(day: string): void {
        closePopover();
        selected = day === today ? "" : day;
        // A day outside the shown month moves the month (Month view).
        if (C.monthOf(day) !== C.monthOf(shownDay))
            anchor = day === today ? "" : day;
    }

    // A day opened from a month without a list (bars, heat at S and M): the
    // agenda from that day.
    function openDay(day: string, expanded: bool): void {
        selectDay(day);
        anchor = day === today ? "" : day;
        pickView("agenda", expanded);
    }

    function expand(screen: string): void {
        if (widgetConf.expand === false || widgetConf.size === "l")
            return;
        closePopover();
        expandedOn = screen;
    }

    function collapse(): void {
        closeAll();
        expandedOn = "";
    }

    function openPopover(ev: var, screen: string): void {
        sheetOn = "";
        quickOn = "";
        drag = null;
        popMode = "view";
        popEvent = ev;
        popScreen = screen;
    }

    function closePopover(): void {
        popMode = "view";
        popEvent = null;
        popScreen = "";
    }

    onEnabledChanged: {
        if (!enabled)
            collapse();
    }
    onPrivacyChanged: closeAll()

    // --- Ranges ------------------------------------------------------------

    function rangeOf(view: string): var {
        if (view === "month") {
            const from = C.gridStart(shownDay, weekStart);
            return {
                from: from,
                to: C.addDays(from, 42)
            };
        }
        if (view === "agenda")
            return {
                from: shownDay,
                to: C.addDays(shownDay, agendaDays)
            };
        const from = C.weekOf(shownDay, weekStart);
        return {
            from: from,
            to: C.addDays(from, 7)
        };
    }

    // How far the agenda looks ahead.
    readonly property int agendaDays: 21

    // What is asked: the collapsed view, the expanded one while expanded,
    // and today (the lock entry); the views alone when that is too long.
    // What the calendar window shows (null: no window). The app has no
    // widget, so then it is asked alone.
    property var windowRange: null
    readonly property var range: {
        let r = windowRange ?? rangeOf(collapsedView);
        if (windowRange === null && expandedOn !== "")
            r = C.union(r, rangeOf(expandedView), 400);
        const withToday = C.union(r, {
            from: today,
            to: C.addDays(today, 1)
        }, 1000);
        return C.diffDays(withToday.from, withToday.to) <= 400 ? withToday : r;
    }
    readonly property string rangeKey: enabled ? range.from + ".." + range.to : ""
    onRangeKeyChanged: Qt.callLater(request)

    function request(): void {
        if (!enabled || !CalendarLink.connected)
            return;
        CalendarLink.send({
            type: "calendar",
            from: range.from,
            to: range.to
        });
    }

    Connections {
        target: CalendarLink

        function onHello() {
            root.request();
        }
    }

    Component.onCompleted: request()

    // --- Events ------------------------------------------------------------

    readonly property var reply: CalendarLink.reply
    readonly property var events: (reply.events ?? []).map(C.prepare)
    readonly property var byDay: C.byDay(events)
    onEventsChanged: {
        if (debug)
            console.log("calendar: " + events.length + " events for " + reply.from + ".." + reply.to);
    }

    function eventsOn(day: string): var {
        return byDay[day] ?? [];
    }

    function isPast(ev: var): bool {
        return ev ? ev.t1 <= nowMs : false;
    }

    // Today's timed events that have not ended (the lock entry, the "left"
    // counts): the first one is the next (or the one on now).
    readonly property var todayLeft: eventsOn(today).filter(e => !e.all_day && e.t1 > nowMs)

    // A calendar's name for the popover.
    function calendarName(account: string, id: string): string {
        for (const a of info.accounts ?? []) {
            if (a.name !== account)
                continue;
            for (const c of a.calendars ?? []) {
                if (c.id === id)
                    return c.name || id;
            }
        }
        return id;
    }

    // The legend and the sheet: one entry per enabled calendar,
    // {account, id, name, color, shown, writable, shared}. Hidden ones stay listed (hollow chips); the daemon
    // leaves their events out.
    readonly property var legend: {
        const out = [];
        for (const a of info.accounts ?? []) {
            for (const c of a.calendars ?? []) {
                if (c.enable !== false)
                    out.push({
                        account: a.name,
                        id: c.id,
                        name: c.name || c.id,
                        color: c.color,
                        shown: c.shown !== false,
                        writable: c.writable === true,
                        shared: CalendarShares.sharedMarks ? (c.shared ?? null) : null
                    });
            }
        }
        return out;
    }

    // Shows or hides a calendar everywhere (the daemon remembers it).
    function setShown(account: string, id: string, shown: bool): void {
        CalendarLink.send({
            type: "calendar_show",
            account: account,
            calendar: id,
            shown: shown
        });
    }

    // --- Editing -----------------------------------------------------------

    // [calendar] edit: add, change and delete in the shell. An old daemon
    // sends none of the fields: no edit UI.
    readonly property bool editOn: info.edit === true
    readonly property int undoSec: typeof info.undo_sec === "number" ? info.undo_sec : 6
    // How calendars are shown and hidden: "sheet" or "chips".
    readonly property string toggles: widgetConf.toggles === "chips" ? "chips" : "sheet"

    // Calendars new events can go to: writable and shown.
    readonly property var writable: legend.filter(c => c.writable && c.shown)
    // Where new events go: [calendar] default_calendar, else the first
    // writable shown one; null: nowhere (no add).
    readonly property var target: {
        const d = info.default ?? null;
        if (d && writable.some(c => c.account === d.account && c.id === d.calendar))
            return {
                account: d.account,
                calendar: d.calendar
            };
        const w = writable[0];
        return w ? {
            account: w.account,
            calendar: w.id
        } : null;
    }
    readonly property bool canAdd: enabled && editOn && target !== null && privacy === "none"

    function isWritable(account: string, id: string): bool {
        return writable.some(c => c.account === account && c.id === id);
    }
    // Edit and delete in place: single events of a writable calendar.
    function canEdit(ev: var): bool {
        return editOn && privacy === "none" && ev !== null && ev.editable === true && !ev.recurring;
    }
    // A repeating event: only the whole series can go (behind a confirm).
    function canDeleteSeries(ev: var): bool {
        return editOn && privacy === "none" && ev !== null && ev.recurring === true && (ev.editable === true || isWritable(ev.account ?? "", ev.calendar ?? ""));
    }

    // What is open besides the popover, per screen ("" / null = nothing):
    // the calendars sheet, the quick-add line, the editor sheet ({screen,
    // draft, ev}; ev null for a new event) and the new event from a drag on
    // the week ({screen, draft}).
    property string sheetOn: ""
    property string quickOn: ""
    property var editor: null
    property var drag: null
    // The popover's mode: "view", "edit" (the small form), "series" (confirm
    // deleting a repeating event's series).
    property string popMode: "view"

    // Something on this screen's widget wants the keyboard.
    function interacting(screen: string): bool {
        return screen !== "" && (popScreen === screen || sheetOn === screen || quickOn === screen || editor?.screen === screen || drag?.screen === screen);
    }

    function closeAll(): void {
        closePopover();
        sheetOn = "";
        quickOn = "";
        editor = null;
        drag = null;
    }

    function toggleSheet(screen: string): void {
        const open = sheetOn !== screen;
        closeAll();
        sheetOn = open ? screen : "";
    }
    function toggleQuick(screen: string): void {
        const open = quickOn !== screen;
        closeAll();
        quickOn = open ? screen : "";
    }
    function openEditor(screen: string, draft: var, ev: var): void {
        closeAll();
        editor = {
            screen: screen,
            draft: draft,
            ev: ev ?? null
        };
    }
    function startDrag(screen: string, day: string, sm: int, em: int): void {
        closeAll();
        drag = {
            screen: screen,
            draft: C.newDraft(day, sm, em, target)
        };
    }

    // Only this calendar shown (the sheet's menu), or every one.
    function showOnly(account: string, id: string): void {
        for (const c of legend) {
            const want = c.account === account && c.id === id;
            if (c.shown !== want)
                setShown(c.account, c.id, want);
        }
    }
    function showAll(): void {
        for (const c of legend) {
            if (!c.shown)
                setShown(c.account, c.id, true);
        }
    }

    // Events of a calendar in the month of `day`, or -1 when the reply
    // doesn't cover that whole month.
    function monthCount(account: string, id: string, day: string): int {
        const first = C.monthOf(day), next = C.addMonths(day, 1);
        if (!reply.from || reply.from > first || reply.to < next)
            return -1;
        let n = 0;
        for (const e of events) {
            if (e.account === account && e.calendar === id && e.d1 >= first && e.d0 < next)
                n++;
        }
        return n;
    }

    // --- Where it shows ----------------------------------------------------

    // Largest screen by area (first on a tie): the widget's monitor when the
    // daemon resolved none (or is down).
    readonly property string largestScreen: {
        let best = null;
        for (const s of Quickshell.screens) {
            if (best === null || s.width * s.height > best.width * best.height)
                best = s;
        }
        return best?.name ?? "";
    }

    function widgetOn(name: string): bool {
        const w = widgetConf;
        if (!enabled || !w.enable || (hosted && hostWidget === null))
            return false;
        const list = w.monitors ?? [];
        return list.length > 0 ? list.includes(name) : name === largestScreen;
    }

    // The lock entry: on, nothing private, something left today (or the
    // empty text wanted).
    readonly property bool lockShown: enabled && privacy === "none" && (todayLeft.length > 0 || lockConf.empty === "text")
}

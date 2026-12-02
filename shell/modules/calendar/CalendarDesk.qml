pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell
import Quickshell.Io
import QtQuick
import "calendar.js" as C
import "../../core"

// The calendar window's navigation. Data only. The view (Day, Week,
// Month, Agenda, Year; the first time `[calendar.window] view`, then the
// last one, kept with the sidebar's state in calendar/window-view.json in
// the state dir), the day shown, the search and its results. While the
// window lives it sets Calendar.windowRange: the view's days and the
// sidebar's month (dots), so the service sends just those. The selected
// event is Calendar's popover (screen "window"), the editor Calendar's
// editor: the app has no widget, so they are the window's.
Singleton {
    id: root

    // The screen name the window's selection and editor use in Calendar.
    readonly property string screen: "window"

    property string view: CalendarApp.view
    property bool sidebar: CalendarApp.sidebar
    // The main area shows the views ("") or the accounts page ("accounts").
    property string page: ""
    // A day of the shown range ("" = today).
    property string anchor: ""
    readonly property string shown: anchor || Calendar.today
    // The window is there: ask for its range.
    property bool active: false

    // How far Agenda looks ahead in the window.
    readonly property int agendaDays: 30

    function rangeOf(v: string, day: string): var {
        switch (v) {
        case "day":
            return {
                from: day,
                to: C.addDays(day, 1)
            };
        case "month":
            {
                const f = C.gridStart(day, Calendar.weekStart);
                return {
                    from: f,
                    to: C.addDays(f, 42)
                };
            }
        case "agenda":
            return {
                from: day,
                to: C.addDays(day, agendaDays)
            };
        case "year":
            {
                const y = day.slice(0, 4);
                return {
                    from: y + "-01-01",
                    to: (Number(y) + 1) + "-01-01"
                };
            }
        default:
            {
                const f = C.weekOf(day, Calendar.weekStart);
                return {
                    from: f,
                    to: C.addDays(f, 7)
                };
            }
        }
    }
    readonly property var range: C.union(rangeOf(view, shown), rangeOf("month", shown), 400)
    Binding {
        target: Calendar
        property: "windowRange"
        value: root.active ? root.range : null
    }

    // The title: "November 2026", "2026", "Monday 23 November".
    readonly property string title: {
        const d = C.toDate(shown);
        if (view === "year")
            return String(d.getFullYear());
        if (view === "day")
            return d.toLocaleDateString(Qt.locale("en_GB"), "dddd d MMMM");
        return d.toLocaleDateString(Qt.locale("en_GB"), "MMMM yyyy");
    }
    // Beside it: "Week 48 · 23 – 29 Nov", "today", "from today".
    readonly property string subtitle: {
        if (view === "week") {
            const f = C.weekOf(shown, Calendar.weekStart), l = C.addDays(f, 6);
            const a = C.toDate(f), b = C.toDate(l);
            return "Week " + C.isoWeek(f) + " · " + a.getDate() + " – " + b.getDate() + " " + b.toLocaleDateString(Qt.locale("en_GB"), "MMM");
        }
        if (view === "day")
            return shown === Calendar.today ? "today" : "";
        if (view === "agenda")
            return shown === Calendar.today ? "from today" : "from " + C.toDate(shown).toLocaleDateString(Qt.locale("en_GB"), "d MMM");
        return "";
    }

    function setView(v: string): void {
        if (!["day", "week", "month", "agenda", "year"].includes(v))
            return;
        view = v;
        save();
    }
    function toggleSidebar(): void {
        sidebar = !sidebar;
        save();
    }
    // ‹ ›: a day, week, month, the agenda's span or a year.
    function step(n: int): void {
        switch (view) {
        case "day":
            anchor = C.addDays(shown, n);
            break;
        case "month":
            anchor = C.addMonths(shown, n);
            break;
        case "agenda":
            anchor = C.addDays(shown, n * 7);
            break;
        case "year":
            anchor = C.addMonths(shown, 12 * n);
            break;
        default:
            anchor = C.addDays(shown, 7 * n);
        }
        if (anchor === Calendar.today)
            anchor = "";
    }
    function goToday(): void {
        anchor = "";
    }
    function goTo(day: string): void {
        anchor = day === Calendar.today ? "" : day;
    }
    // A day picked (mini month, month or year): that day in `v` ("" = the
    // current view).
    function openDay(day: string, v: string): void {
        goTo(day);
        if (v !== "")
            setView(v);
    }

    // --- Search ------------------------------------------------------------

    // The text in the header field ("" = no search: the view shows).
    property string query: ""
    // The last answer: {text, hidden, more, events (prepared)} or null.
    property var found: null
    property bool searching: false
    property string error: ""

    function search(text: string): void {
        query = text;
        if (text.trim() === "") {
            found = null;
            searching = false;
            error = "";
            return;
        }
        searching = true;
        CalendarWrites.search(text, msg => {
            if (msg.text !== undefined && msg.text !== root.query)
                return;
            root.searching = false;
            if (msg.ok === false) {
                root.error = msg.error ?? "server";
                root.found = null;
                return;
            }
            root.error = "";
            root.found = {
                text: msg.text ?? text,
                hidden: msg.hidden === true,
                more: msg.more === true,
                events: (msg.events ?? []).map(C.prepare)
            };
        });
    }
    function clearSearch(): void {
        search("");
    }
    // A share starts: no search results stay on screen.
    readonly property string privacy: Calendar.privacy
    onPrivacyChanged: {
        if (privacy !== "none")
            clearSearch();
    }

    // --- Remembered view ---------------------------------------------------

    FileView {
        id: file
        path: CalendarApp.app ? Paths.stateDir + "/calendar/window-view.json" : ""
        blockLoading: true
        printErrors: false
        atomicWrites: true
    }
    function save(): void {
        if (CalendarApp.app)
            file.setText(JSON.stringify({
                version: 1,
                view: view,
                sidebar: sidebar
            }) + "\n");
    }
    Component.onCompleted: {
        if (!CalendarApp.app)
            return;
        const t = (file.text() ?? "").trim();
        if (t === "")
            return;
        try {
            const j = JSON.parse(t);
            if (["day", "week", "month", "agenda", "year"].includes(j.view))
                view = j.view;
            if (typeof j.sidebar === "boolean")
                sidebar = j.sidebar;
        } catch (e) {
            console.warn("calendar: window-view.json is not valid JSON; starting over");
        }
    }
}

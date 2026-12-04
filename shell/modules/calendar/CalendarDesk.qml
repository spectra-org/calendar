pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell
import Quickshell.Io
import QtQuick
import "calendar.js" as C
import "../../core"

// The calendar window's navigation. Data only. The view (Day, Week,
// Month, Agenda; the first time `[calendar.window] view`, then the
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

    function fmt(day: string, f: string): string {
        return C.toDate(day).toLocaleDateString(Qt.locale("en_GB"), f);
    }
    // The title: "November 2026", "Friday 20 November", "From today".
    readonly property string title: {
        if (view === "day")
            return fmt(shown, "dddd d MMMM");
        if (view === "agenda")
            return shown === Calendar.today ? "From today" : "From " + fmt(shown, "d MMM");
        return fmt(shown, "MMMM yyyy");
    }
    // The narrow window's title: "16 – 22 Nov", "Nov 2026", "Fri 20 Nov".
    readonly property string shortTitle: {
        if (view === "week") {
            const f = C.weekOf(shown, Calendar.weekStart), l = C.addDays(f, 6);
            return (f.slice(0, 7) === l.slice(0, 7) ? String(C.toDate(f).getDate()) : fmt(f, "d MMM")) + " – " + fmt(l, "d MMM");
        }
        if (view === "day")
            return fmt(shown, "ddd d MMM");
        if (view === "agenda")
            return title;
        return fmt(shown, "MMM yyyy");
    }
    // Beside the title: "week 48", "today", "20 Nov – 19 Dec".
    readonly property string subtitle: {
        if (view === "week")
            return "week " + C.isoWeek(C.weekOf(shown, Calendar.weekStart));
        if (view === "day")
            return shown === Calendar.today ? "today" : "";
        if (view === "agenda")
            return fmt(shown, "d MMM") + " – " + fmt(C.addDays(shown, agendaDays - 1), "d MMM");
        return "";
    }

    function setView(v: string): void {
        if (!["day", "week", "month", "agenda"].includes(v))
            return;
        view = v;
        save();
    }
    function toggleSidebar(): void {
        sidebar = !sidebar;
        save();
    }
    // ‹ ›: a day, week, month or the agenda's span.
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
    // A day picked (mini month or month): that day in `v` ("" = the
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
            if (["day", "week", "month", "agenda"].includes(j.view))
                view = j.view;
            if (typeof j.sidebar === "boolean")
                sidebar = j.sidebar;
        } catch (e) {
            console.warn("calendar: window-view.json is not valid JSON; starting over");
        }
    }
}

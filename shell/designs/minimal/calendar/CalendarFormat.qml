pragma Singleton

import Quickshell
import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C

// Display strings and colours for calendar events, shared by the
// widget and the lock entry.
Singleton {
    id: root

    // A calendar colour: a palette role name maps to the scheme's role,
    // "#rrggbb" is used as is; none (busy) or a role the scheme lacks:
    // outline (busy) or primary.
    function colorOf(c: string): color {
        if (!c)
            return Theme.outline;
        if (c.startsWith("#"))
            return c;
        return Theme.paletteNames.includes(c) ? Theme[c] : Theme.primary;
    }

    // The colour an event is drawn in (busy: outline).
    function eventColor(ev: var, busy: bool): color {
        return busy ? Theme.outline : colorOf(ev?.color ?? "");
    }

    // A minute of the day: "14:00" (24 h) or "2:00p" (12 h, short so it
    // fits the time column).
    function minute(m: int): string {
        const h = Math.floor(m / 60) % 24, mm = m % 60;
        if (Calendar.use24h)
            return C.pad(h) + ":" + C.pad(mm);
        return ((h + 11) % 12 + 1) + ":" + C.pad(mm) + (h < 12 ? "a" : "p");
    }

    // An hour label on the week axis: "14:00" or "2 PM".
    function hour(h: int): string {
        if (Calendar.use24h)
            return C.pad(h) + ":00";
        return ((h + 11) % 12 + 1) + (h < 12 ? " AM" : " PM");
    }

    // The start and end shown on `day` ("" for all-day).
    function startOn(ev: var, day: string): string {
        if (!ev || ev.all_day)
            return "";
        return ev.d0 === day ? minute(ev.sm) : "…";
    }
    function endOn(ev: var, day: string): string {
        if (!ev || ev.all_day)
            return "";
        return ev.d1 === day ? minute(ev.em) : "…";
    }

    // "in 20 min", "in 2 h", "now", or "" (over, or later than 12 h).
    function relative(ev: var): string {
        if (!ev)
            return "";
        const now = Calendar.nowMs;
        if (ev.t0 <= now)
            return ev.t1 > now ? "now" : "";
        const min = Math.ceil((ev.t0 - now) / 60000);
        if (min < 60)
            return "in " + min + " min";
        if (min < 12 * 60)
            return "in " + Math.round(min / 60) + " h";
        return "";
    }

    // "45 min long", "2 h long", "1 h 30 min long".
    function duration(ev: var): string {
        const min = Math.round((ev.t1 - ev.t0) / 60000);
        if (min < 60)
            return min + " min long";
        const h = Math.floor(min / 60), r = min % 60;
        return h + " h" + (r > 0 ? " " + r + " min" : "") + " long";
    }

    // "Friday 20 November", "Fri 20", "November", "16 – 22 Nov".
    function dayTitle(day: string): string {
        return Qt.formatDate(C.toDate(day), "dddd d MMMM");
    }
    function dayShort(day: string): string {
        return Qt.formatDate(C.toDate(day), "ddd d");
    }
    function weekdayShort(day: string): string {
        return Qt.formatDate(C.toDate(day), "ddd");
    }
    function monthName(day: string): string {
        return Qt.formatDate(C.toDate(day), "MMMM");
    }
    function year(day: string): string {
        return day.slice(0, 4);
    }
    function weekRange(first: string): string {
        const last = C.addDays(first, 6);
        if (first.slice(0, 7) === last.slice(0, 7))
            return parseInt(first.slice(8), 10) + " – " + Qt.formatDate(C.toDate(last), "d MMM");
        return Qt.formatDate(C.toDate(first), "d MMM") + " – " + Qt.formatDate(C.toDate(last), "d MMM");
    }

    // A length of time: "45 min", "2 h", "1 h 15".
    function span(min: int): string {
        if (min < 60)
            return min + " min";
        const h = Math.floor(min / 60), r = min % 60;
        return h + " h" + (r > 0 ? " " + r : "");
    }
    // A free stretch ({s, e, toEnd}): "14:45 – 16:00 · 1 h 15", "after 21:00".
    function stretch(f: var): string {
        if (f.toEnd)
            return "after " + minute(f.s);
        return minute(f.s) + " – " + minute(f.e) + " · " + span(f.e - f.s);
    }

    // The widget week's days: "Thu 19 – Sun 22", "Mon 30 Nov – Wed 2 Dec".
    function dayRange(first: string, last: string): string {
        const same = first.slice(0, 7) === last.slice(0, 7);
        return Qt.formatDate(C.toDate(first), same ? "ddd d" : "ddd d MMM") + " – " + Qt.formatDate(C.toDate(last), same ? "ddd d" : "ddd d MMM");
    }

    // The popover's when: "Friday 20 November, 14:00 – 14:45",
    // "Friday 20 November, all day", "21 – 22 November, all day".
    function when(ev: var): string {
        if (ev.all_day) {
            if (ev.d0 === ev.d1)
                return dayTitle(ev.d0) + ", all day";
            return Qt.formatDate(C.toDate(ev.d0), "d MMM") + " – " + Qt.formatDate(C.toDate(ev.d1), "d MMM") + ", all day";
        }
        if (ev.d0 === ev.d1)
            return dayTitle(ev.d0) + ", " + minute(ev.sm) + " – " + minute(ev.em);
        return Qt.formatDate(C.toDate(ev.d0), "d MMM") + " " + minute(ev.sm) + " – " + Qt.formatDate(C.toDate(ev.d1), "d MMM") + " " + minute(ev.em);
    }

    // The footer's sync line.
    function syncText(s: var): string {
        switch (s.kind) {
        case "none":
            return "no accounts";
        case "error":
            return "sync error: " + (errorText[s.error] ?? s.error ?? "unknown");
        case "offline":
            return s.since ? "offline since " + Qt.formatDateTime(new Date(s.since * 1000), Calendar.use24h ? "HH:mm" : "h:mm AP") : "offline";
        case "syncing":
            return "syncing…";
        case "never":
            return "not synced yet";
        default:
            {
                const min = Math.max(0, Math.floor((Calendar.nowMs / 1000 - s.last) / 60));
                if (min < 1)
                    return "synced just now";
                if (min < 60)
                    return "synced " + min + " min ago";
                const h = Math.floor(min / 60);
                return h < 48 ? "synced " + h + " h ago" : "synced " + Math.floor(h / 24) + " days ago";
            }
        }
    }
    function syncIcon(s: var): string {
        switch (s.kind) {
        case "error":
            return "sync_problem";
        case "offline":
            return "cloud_off";
        case "syncing":
            return "cloud_sync";
        case "ok":
            return "cloud_done";
        default:
            return "cloud";
        }
    }

    readonly property var errorText: ({
            auth: "login refused",
            forbidden: "no access",
            not_found: "not found",
            server: "server error",
            bad_reply: "bad reply",
            no_calendars: "no calendars",
            redirect: "redirect refused",
            timeout: "timeout",
            network: "network",
            no_password: "no password",
            password_file: "password file",
            password_command: "password command",
            keyring: "keyring",
            keyring_locked: "keyring locked"
        })
}

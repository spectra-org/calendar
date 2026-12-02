.pragma library

// Calendar helpers. Pure: no Quickshell, no QML types. Days are local
// "YYYY-MM-DD" strings; arithmetic runs on UTC midnights so a DST change
// never shifts a day. Events are the daemon's (docs/protocol.md `calendar`):
// local RFC 3339 times with offset, or dates with `all_day` (`end`
// exclusive). Their wall-clock parts are read as they are (the daemon and the
// shell share the time zone).

var DAY_MS = 86400000;

function pad(n) {
    return (n < 10 ? "0" : "") + n;
}

function fromUtc(ms) {
    var t = new Date(ms);
    return t.getUTCFullYear() + "-" + pad(t.getUTCMonth() + 1) + "-" + pad(t.getUTCDate());
}

function utc(day) {
    return Date.UTC(parseInt(day.slice(0, 4), 10), parseInt(day.slice(5, 7), 10) - 1, parseInt(day.slice(8, 10), 10));
}

// The local day of a Date.
function localDay(d) {
    return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate());
}

// A local Date at midnight of `day` (for Qt.formatDate and epoch math).
function toDate(day) {
    return new Date(parseInt(day.slice(0, 4), 10), parseInt(day.slice(5, 7), 10) - 1, parseInt(day.slice(8, 10), 10));
}

function addDays(day, n) {
    return fromUtc(utc(day) + n * DAY_MS);
}

function diffDays(a, b) {
    return Math.round((utc(b) - utc(a)) / DAY_MS);
}

// 0 Sunday .. 6 Saturday.
function weekday(day) {
    return new Date(utc(day)).getUTCDay();
}

// The first day of the week holding `day`; weekStart 1 Monday, 0 Sunday.
function weekOf(day, weekStart) {
    return addDays(day, -((weekday(day) - weekStart + 7) % 7));
}

function monthOf(day) {
    return day.slice(0, 8) + "01";
}

function addMonths(day, n) {
    var y = parseInt(day.slice(0, 4), 10);
    var m = parseInt(day.slice(5, 7), 10) - 1 + n;
    y += Math.floor(m / 12);
    m = ((m % 12) + 12) % 12;
    return y + "-" + pad(m + 1) + "-01";
}

// The month grid's first day: the week start on or before the 1st.
function gridStart(day, weekStart) {
    return weekOf(monthOf(day), weekStart);
}

// ISO 8601 week number.
function isoWeek(day) {
    var t = utc(day);
    var wd = (new Date(t).getUTCDay() + 6) % 7; // Monday 0
    var thursday = t + (3 - wd) * DAY_MS;
    var year = new Date(thursday).getUTCFullYear();
    var jan4 = Date.UTC(year, 0, 4);
    var wd4 = (new Date(jan4).getUTCDay() + 6) % 7;
    var week1 = jan4 - wd4 * DAY_MS;
    return 1 + Math.round((thursday - 3 * DAY_MS - week1) / (7 * DAY_MS));
}

function days(from, n) {
    var out = [];
    for (var i = 0; i < n; i++)
        out.push(addDays(from, i));
    return out;
}

function minutesOf(rfc) {
    return parseInt(rfc.slice(11, 13), 10) * 60 + parseInt(rfc.slice(14, 16), 10);
}

// The event with what the views need: d0/d1 its first and last day
// (inclusive), sm/em its start and end minute on those days (0..1440), t0/t1
// epoch ms, multi (it covers more than one day).
function prepare(ev) {
    var o = {};
    for (var k in ev)
        o[k] = ev[k];
    if (ev.all_day) {
        o.d0 = ev.start.slice(0, 10);
        var last = addDays((ev.end || ev.start).slice(0, 10), -1);
        o.d1 = last < o.d0 ? o.d0 : last;
        o.sm = 0;
        o.em = 1440;
        o.t0 = toDate(o.d0).getTime();
        o.t1 = toDate(addDays(o.d1, 1)).getTime();
    } else {
        o.d0 = ev.start.slice(0, 10);
        o.sm = minutesOf(ev.start);
        var end = ev.end || ev.start;
        var ed = end.slice(0, 10);
        var em = minutesOf(end);
        if (em === 0 && ed > o.d0) {
            o.d1 = addDays(ed, -1);
            o.em = 1440;
        } else {
            o.d1 = ed < o.d0 ? o.d0 : ed;
            o.em = em;
        }
        o.t0 = Date.parse(ev.start);
        o.t1 = Date.parse(end);
    }
    o.multi = o.d1 > o.d0;
    return o;
}

// All-day and multi-day first, then by start, longer first.
function order(a, b) {
    var aw = a.all_day ? 0 : 1, bw = b.all_day ? 0 : 1;
    if (aw !== bw)
        return aw - bw;
    if (a.t0 !== b.t0)
        return a.t0 - b.t0;
    return b.t1 - a.t1;
}

// {day: [events]} for every day an event covers.
function byDay(events) {
    var map = {};
    for (var i = 0; i < events.length; i++) {
        var ev = events[i];
        var n = Math.min(diffDays(ev.d0, ev.d1), 400);
        for (var j = 0; j <= n; j++) {
            var d = addDays(ev.d0, j);
            (map[d] = map[d] || []).push(ev);
        }
    }
    for (var key in map)
        map[key].sort(order);
    return map;
}

// Timed parts of a day side by side: [{ev, s, e, col, cols}] with s/e the
// minutes on `day` (at least `minLen` long for the layout). Overlapping
// events share the width; a cluster of overlaps uses as many columns as it
// needs at most.
function columns(events, day, minLen) {
    var items = [];
    for (var i = 0; i < events.length; i++) {
        var ev = events[i];
        if (ev.all_day)
            continue;
        var s = ev.d0 === day ? ev.sm : 0;
        var e = ev.d1 === day ? ev.em : 1440;
        items.push({
            ev: ev,
            s: s,
            e: Math.max(e, Math.min(1440, s + minLen))
        });
    }
    items.sort(function (a, b) {
        return a.s - b.s || b.e - a.e;
    });
    var group = [], ends = [], groupEnd = -1;
    function flush() {
        for (var g = 0; g < group.length; g++)
            group[g].cols = ends.length;
        group = [];
        ends = [];
    }
    for (var j = 0; j < items.length; j++) {
        var it = items[j];
        if (group.length > 0 && it.s >= groupEnd) {
            flush();
            groupEnd = -1;
        }
        var c = -1;
        for (var k = 0; k < ends.length; k++) {
            if (ends[k] <= it.s) {
                c = k;
                break;
            }
        }
        if (c < 0) {
            c = ends.length;
            ends.push(it.e);
        } else {
            ends[c] = it.e;
        }
        it.col = c;
        group.push(it);
        groupEnd = Math.max(groupEnd, it.e);
    }
    flush();
    return items;
}

// Bars across a row of days (the week's all-day row, a month row's
// multi-day spans): [{ev, col, span, row, contL, contR}]. `pick` chooses the
// events; contL/contR: it goes on before or after the row.
function spans(eventsByDay, rowDays, pick) {
    var seen = {}, list = [];
    for (var i = 0; i < rowDays.length; i++) {
        var evs = eventsByDay[rowDays[i]] || [];
        for (var j = 0; j < evs.length; j++) {
            var ev = evs[j];
            if (!pick(ev) || seen[ev.id + "|" + ev.d0])
                continue;
            seen[ev.id + "|" + ev.d0] = true;
            list.push(ev);
        }
    }
    list.sort(order);
    var first = rowDays[0], last = rowDays[rowDays.length - 1];
    var rows = []; // rows[r] = last column taken
    var out = [];
    for (var n = 0; n < list.length; n++) {
        var e = list[n];
        var a = e.d0 < first ? first : e.d0;
        var b = e.d1 > last ? last : e.d1;
        var col = diffDays(first, a), end = diffDays(first, b);
        var r = 0;
        while (r < rows.length && rows[r] >= col)
            r++;
        rows[r] = end;
        out.push({
            ev: e,
            col: col,
            span: end - col + 1,
            row: r,
            contL: e.d0 < first,
            contR: e.d1 > last
        });
    }
    return out;
}

// The days `from`..`to` (exclusive) covering both ranges, at most `max` days.
function union(a, b, max) {
    var from = a.from < b.from ? a.from : b.from;
    var to = a.to > b.to ? a.to : b.to;
    if (diffDays(from, to) > max)
        to = addDays(from, max);
    return {
        from: from,
        to: to
    };
}

// --- Editing -----------------------------------------------------------------
// A draft is what the forms edit: {title, day, endDay, sm, em, all_day,
// account, calendar, location, notes, repeat}. day/endDay: the first and
// last day (inclusive); sm/em: start and end minute (timed; em may be 1440).

// "+01:00" for the local offset at `day` `minute` (DST aware).
function offsetAt(day, minute) {
    var d = toDate(day);
    d.setHours(Math.floor(minute / 60), minute % 60, 0, 0);
    var o = -d.getTimezoneOffset();
    return (o < 0 ? "-" : "+") + pad(Math.floor(Math.abs(o) / 60)) + ":" + pad(Math.abs(o) % 60);
}

// Local RFC 3339 with offset; minute 1440 is the next day's 00:00.
function rfc(day, minute) {
    if (minute >= 1440) {
        day = addDays(day, Math.floor(minute / 1440));
        minute = minute % 1440;
    }
    return day + "T" + pad(Math.floor(minute / 60)) + ":" + pad(minute % 60) + ":00" + offsetAt(day, minute);
}

// A draft from an event (prepared, as the views hold them).
function draftOf(ev) {
    return {
        title: ev.title || "",
        day: ev.d0,
        endDay: ev.d1,
        sm: ev.all_day ? 9 * 60 : ev.sm,
        em: ev.all_day ? 10 * 60 : ev.em,
        all_day: ev.all_day === true,
        account: ev.account || "",
        calendar: ev.calendar || "",
        location: ev.location || "",
        notes: ev.notes || "",
        repeat: "none"
    };
}

// A new draft: `day` from `sm` to `em` (all day when sm < 0).
function newDraft(day, sm, em, target) {
    var allDay = sm < 0;
    return {
        title: "",
        day: day,
        endDay: day,
        sm: allDay ? 9 * 60 : sm,
        em: allDay ? 10 * 60 : em,
        all_day: allDay,
        account: target ? target.account : "",
        calendar: target ? target.calendar : "",
        location: "",
        notes: "",
        repeat: "none"
    };
}

// A draft from a `calendar_parsed` reply (null fields: the target's).
function draftOfParsed(p, target, today) {
    var allDay = p.all_day === true;
    var day = p.start ? p.start.slice(0, 10) : today;
    var endDay = day, sm = 9 * 60, em = 10 * 60;
    if (allDay) {
        if (p.end)
            endDay = addDays(p.end.slice(0, 10), -1);
    } else if (p.start) {
        sm = minutesOf(p.start);
        if (p.end) {
            var ed = p.end.slice(0, 10);
            em = minutesOf(p.end) + 1440 * diffDays(day, ed);
            endDay = day;
            if (em > 1440) {
                endDay = addDays(day, Math.floor((em - 1) / 1440));
                em = em - 1440 * diffDays(day, endDay);
            }
        } else
            em = Math.min(1440, sm + 60);
    }
    return {
        title: p.title || "",
        day: day,
        endDay: endDay < day ? day : endDay,
        sm: sm,
        em: em,
        all_day: allDay,
        account: p.account || (target ? target.account : ""),
        calendar: p.calendar || (target ? target.calendar : ""),
        location: p.location || "",
        notes: "",
        repeat: "none"
    };
}

// What a draft is wrong in ("" = fine): an end before the start.
function draftProblem(d) {
    if (d.endDay < d.day)
        return "ends before it starts";
    if (!d.all_day && d.endDay === d.day && d.em <= d.sm)
        return "ends before it starts";
    return "";
}

// The protocol's event object of a draft (`calendar_create`/`_update`).
function eventOf(d) {
    var o = {
        title: d.title.trim(),
        all_day: d.all_day,
        location: d.location.trim(),
        notes: d.notes
    };
    if (d.all_day) {
        o.start = d.day;
        o.end = addDays(d.endDay, 1);
    } else {
        o.start = rfc(d.day, d.sm);
        o.end = rfc(d.endDay, d.em);
    }
    return o;
}

// Moves a draft to another first day, keeping its length.
function moveDraft(d, day) {
    var o = copy(d);
    var n = diffDays(d.day, day);
    o.day = day;
    o.endDay = addDays(d.endDay, n);
    return o;
}

function copy(o) {
    var c = {};
    for (var k in o)
        c[k] = o[k];
    return c;
}

// A typed time to a minute of the day, or -1: "14:00", "14", "1400",
// "2pm", "2:30 pm", "2:30p", "24:00" (1440, an end).
function parseTime(text) {
    var t = (text || "").trim().toLowerCase().replace(/\s+/g, "");
    var m = /^(\d{1,2})(?:[:.h]?(\d{2}))?(am|pm|a|p)?$/.exec(t);
    if (!m)
        return -1;
    var h = parseInt(m[1], 10), mm = m[2] ? parseInt(m[2], 10) : 0;
    if (mm > 59)
        return -1;
    if (m[3]) {
        if (h < 1 || h > 12)
            return -1;
        h = h % 12 + (m[3][0] === "p" ? 12 : 0);
    }
    if (h === 24 && mm === 0)
        return 1440;
    if (h > 23)
        return -1;
    return h * 60 + mm;
}

// Snaps a minute to `step` (15: the week grid's).
function snap(minute, step) {
    return Math.max(0, Math.min(1440, Math.round(minute / step) * step));
}

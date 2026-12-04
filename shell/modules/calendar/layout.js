.pragma library
.import "calendar.js" as C

// Layout helpers of the views (pure, like calendar.js): the widget week's
// days, free stretches of a day, the app month's week rows, what is coming.
// Tests: tools/calendar-layout-test.

// How many day columns fit `width` at about `dayWidth` each (1..7).
function fitDays(width, dayWidth) {
    return Math.max(1, Math.min(7, Math.round(width / dayWidth)));
}

// The first day of a strip of `count` days around `anchor`: from the day
// before when there is room for four or more, else from the anchor.
function stripStart(anchor, count) {
    return count >= 4 ? C.addDays(anchor, -1) : anchor;
}

// The free stretches of `day` between minute `from` and `to`, starting at
// `nowMin` when it is later (-1: the whole span): [{s, e, toEnd}], each at
// least `minLen` minutes; toEnd: it runs to `to` ("after 21:00").
// All-day events do not take time.
function freeStretches(events, day, from, to, nowMin, minLen) {
    var busy = [];
    for (var i = 0; i < events.length; i++) {
        var e = events[i];
        if (e.all_day || e.d0 > day || e.d1 < day)
            continue;
        busy.push([e.d0 < day ? 0 : e.sm, e.d1 > day ? 1440 : e.em]);
    }
    busy.sort(function (a, b) {
        return a[0] - b[0];
    });
    var out = [], t = Math.max(from, nowMin);
    function add(s, e) {
        if (e - s >= minLen)
            out.push({
                s: s,
                e: e,
                toEnd: e === to
            });
    }
    for (var j = 0; j < busy.length && t < to; j++) {
        var b = busy[j];
        if (b[1] <= t)
            continue;
        if (b[0] > t)
            add(t, Math.min(b[0], to));
        t = Math.max(t, b[1]);
    }
    if (t < to)
        add(t, to);
    return out;
}

// One week row of the month grid with `slots` lines per cell: all-day and
// multi-day events as bars across their days (lanes on top, at most
// slots - 1 of them), timed events as lines under the cell's own bars, and
// per cell how many do not fit ("+N more" takes the last line). {bars,
// lanes, cells: [{day, top, lines, more}]}; top: the lanes the cell's bars
// take (its lines start under them).
function monthWeek(byDay, weekDays, slots) {
    var spans = C.spans(byDay, weekDays, function (e) {
        return e.all_day || e.multi;
    });
    var used = 0;
    for (var i = 0; i < spans.length; i++)
        used = Math.max(used, spans[i].row + 1);
    var lanes = Math.min(used, Math.max(0, slots - 1));
    var bars = spans.filter(function (s) {
        return s.row < lanes;
    });
    var cells = [];
    for (var c = 0; c < weekDays.length; c++) {
        var day = weekDays[c];
        var top = 0;
        for (var k = 0; k < bars.length; k++) {
            if (bars[k].col <= c && c < bars[k].col + bars[k].span)
                top = Math.max(top, bars[k].row + 1);
        }
        var room = slots - top;
        var hidden = spans.filter(function (s) {
            return s.row >= lanes && s.col <= c && c < s.col + s.span;
        }).length;
        var timed = (byDay[day] || []).filter(function (e) {
            return !e.all_day && !e.multi;
        });
        var lines = timed;
        var more = hidden;
        if (timed.length + hidden > room) {
            lines = timed.slice(0, Math.max(0, room - 1));
            more = timed.length - lines.length + hidden;
        }
        cells.push({
            day: day,
            top: top,
            lines: lines,
            more: more
        });
    }
    return {
        bars: bars,
        lanes: lanes,
        cells: cells
    };
}

// What is coming: events still to start today after `nowMs`, tomorrow's
// count, and the next multi-day event starting within `days` days
// ({left, tomorrow, trip, tripIn}).
function comingUp(byDay, today, nowMs, days) {
    var evs = byDay[today] || [];
    var left = evs.filter(function (e) {
        return !e.all_day && e.t0 > nowMs;
    }).length;
    var tomorrow = (byDay[C.addDays(today, 1)] || []).length;
    var trip = null, tripIn = -1;
    for (var d = 1; d <= days && trip === null; d++) {
        var day = C.addDays(today, d);
        var on = byDay[day] || [];
        for (var i = 0; i < on.length; i++) {
            if (on[i].multi && on[i].d0 === day) {
                trip = on[i];
                tripIn = d;
                break;
            }
        }
    }
    return {
        left: left,
        tomorrow: tomorrow,
        trip: trip,
        tripIn: tripIn
    };
}

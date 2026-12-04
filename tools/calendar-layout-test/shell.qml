import Quickshell
import QtQuick
import "calendar/calendar.js" as C
import "calendar/layout.js" as L

// Tests for the views' layout helpers (shell/modules/calendar/layout.js):
// the widget week's days, free stretches, the app month's week rows, the
// "coming up" counts. Run with run.sh (it copies calendar.js and layout.js
// beside it). Prints "LAYOUT OK <n>" or "LAYOUT FAIL ..." lines, then quits.
ShellRoot {
    Component.onCompleted: {
        let n = 0;
        let fails = 0;
        function eq(name, got, want) {
            n++;
            const g = JSON.stringify(got), w = JSON.stringify(want);
            if (g !== w) {
                fails++;
                console.log("LAYOUT FAIL " + name + ": got " + g + " want " + w);
            }
        }
        function timed(id, day, s, e, extra) {
            return C.prepare(Object.assign({
                id: id,
                title: id,
                start: day + "T" + s + ":00+01:00",
                end: day + "T" + e + ":00+01:00"
            }, extra ?? {}));
        }
        function allDay(id, d0, endExcl) {
            return C.prepare({
                id: id,
                title: id,
                all_day: true,
                start: d0,
                end: endExcl
            });
        }

        // WW2: days at ~110 px; M (464 px of grid) 4, S (284) 3; 1..7.
        eq("fit M", L.fitDays(464, 110), 4);
        eq("fit S", L.fitDays(284, 110), 3);
        eq("fit tiny", L.fitDays(40, 110), 1);
        eq("fit wide", L.fitDays(2000, 110), 7);
        eq("start 4 from yesterday", L.stripStart("2026-11-20", 4), "2026-11-19");
        eq("start 3 from today", L.stripStart("2026-11-20", 3), "2026-11-20");

        // Free stretches from now (13:40) in 08:00-22:00, at least 30 min.
        const day = "2026-11-20";
        const evs = [allDay("birthday", day, "2026-11-21"), timed("lunch", day, "12:30", "13:30"), timed("dentist", day, "14:00", "14:45"), timed("review", day, "16:00", "17:00"), timed("dinner", day, "19:00", "21:00")];
        eq("free from now", L.freeStretches(evs, day, 8 * 60, 22 * 60, 13 * 60 + 40, 30), [
            {
                s: 885,
                e: 960,
                toEnd: false
            },
            {
                s: 1020,
                e: 1140,
                toEnd: false
            },
            {
                s: 1260,
                e: 1320,
                toEnd: true
            }
        ]);
        eq("free whole day", L.freeStretches(evs, day, 8 * 60, 22 * 60, -1, 30)[0], {
            s: 480,
            e: 750,
            toEnd: false
        });
        const overlap = [timed("a", day, "09:00", "11:00"), timed("b", day, "10:00", "12:00")];
        eq("free overlaps merge", L.freeStretches(overlap, day, 8 * 60, 13 * 60, -1, 30), [
            {
                s: 480,
                e: 540,
                toEnd: false
            },
            {
                s: 720,
                e: 780,
                toEnd: true
            }
        ]);
        eq("free none after the day", L.freeStretches(evs, day, 8 * 60, 22 * 60, 23 * 60, 30), []);

        // AM1: a week row. Fri 20 has a bar and 6 timed events; 5 slots: the
        // bar, three lines, "+3 more".
        const week = C.days("2026-11-16", 7);
        const fri = [allDay("bday", "2026-11-20", "2026-11-21")];
        for (let i = 0; i < 6; i++)
            fri.push(timed("t" + i, "2026-11-20", "0" + (i + 1) + ":00", "0" + (i + 1) + ":30"));
        const conf = allDay("conf", "2026-11-25", "2026-11-28");
        const all = fri.concat([conf, timed("tue", "2026-11-17", "13:00", "14:00")]);
        const byDay = C.byDay(all);
        const w = L.monthWeek(byDay, week, 5);
        eq("bars", w.bars.map(b => [b.ev.id, b.col, b.span, b.row]), [["bday", 4, 1, 0]]);
        eq("lanes", w.lanes, 1);
        eq("fri lines", w.cells[4].lines.map(e => e.id), ["t0", "t1", "t2"]);
        eq("fri more", w.cells[4].more, 3);
        eq("tue lines", w.cells[1].lines.map(e => e.id), ["tue"]);
        eq("tue more", w.cells[1].more, 0);
        eq("tue lines from the top", w.cells[1].top, 0);
        eq("fri lines under the bar", w.cells[4].top, 1);
        const busyTue = [];
        for (let i = 0; i < 6; i++)
            busyTue.push(timed("u" + i, "2026-11-17", "0" + (i + 1) + ":00", "0" + (i + 1) + ":30"));
        const w4 = L.monthWeek(C.byDay(fri.concat(busyTue)), week, 5);
        eq("no bar: all slots for lines", [w4.cells[1].lines.length, w4.cells[1].more], [4, 2]);
        const w2 = L.monthWeek(C.byDay(all), C.days("2026-11-23", 7), 5);
        eq("span one bar", w2.bars.map(b => [b.ev.id, b.col, b.span]), [["conf", 2, 3]]);
        eq("span cells empty", w2.cells[3].lines.length, 0);
        // Fewer slots than lanes: the hidden bars count as more.
        const crowd = [allDay("x", "2026-11-17", "2026-11-18"), allDay("y", "2026-11-17", "2026-11-18"), allDay("z", "2026-11-17", "2026-11-18")];
        const w3 = L.monthWeek(C.byDay(crowd), week, 2);
        eq("lanes capped", w3.lanes, 1);
        eq("hidden bars more", w3.cells[1].more, 2);

        // Coming up: left today (starts after now), tomorrow, the next
        // multi-day event.
        const now = Date.parse("2026-11-20T13:40:00+01:00");
        const tom = [timed("m", "2026-11-21", "09:00", "11:00"), timed("k", "2026-11-21", "15:00", "17:00")];
        const cu = L.comingUp(C.byDay(evs.concat(tom, [conf])), day, now, 30);
        eq("coming left", cu.left, 3);
        eq("coming tomorrow", cu.tomorrow, 2);
        eq("coming trip", [cu.trip?.id ?? "", cu.tripIn], ["conf", 5]);

        if (fails === 0)
            console.log("LAYOUT OK " + n);
        Qt.quit();
    }
}

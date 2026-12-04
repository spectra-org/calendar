import Quickshell
import QtQuick
import "calendar/keys.js" as K

// Tests for the calendar window's keymap. Run with run.sh (it copies
// shell/modules/calendar/keys.js and the shared engine,
// shell/modules/windows/keymap.js, beside it). Prints "KEYS OK <n>" or
// "KEYS FAIL ..." lines, then quits.
ShellRoot {
    Component.onCompleted: {
        let n = 0;
        let fails = 0;
        function eq(name, got, want) {
            n++;
            const g = JSON.stringify(got), w = JSON.stringify(want);
            if (g !== w) {
                fails++;
                console.log("KEYS FAIL " + name + ": got " + g + " want " + w);
            }
        }
        const S = Qt.ShiftModifier, C = Qt.ControlModifier;
        const none = {
            field: false
        };
        const field = {
            field: true
        };
        function act(c, ctx) {
            const r = K.step(c, ctx ?? none);
            return r.act === null ? null : [r.act, r.arg ?? null];
        }

        eq("t", K.combo(Qt.Key_T, "t", 0), "t");
        eq("? (shift)", K.combo(Qt.Key_Question, "?", S), "?");
        eq("/", K.combo(Qt.Key_Slash, "/", 0), "/");
        eq("ctrl+f", K.combo(Qt.Key_F, "\u0006", C), "ctrl+f");
        eq("delete", K.combo(Qt.Key_Delete, "", 0), "delete");
        eq("super is none", K.combo(Qt.Key_T, "t", Qt.MetaModifier), "");

        eq("t today", act("t"), ["today", null]);
        eq("j previous", act("j"), ["step", -1]);
        eq("left previous", act("left"), ["step", -1]);
        eq("k next", act("k"), ["step", 1]);
        eq("right next", act("right"), ["step", 1]);
        eq("d day", act("d"), ["view", "day"]);
        eq("w week", act("w"), ["view", "week"]);
        eq("m month", act("m"), ["view", "month"]);
        eq("a agenda", act("a"), ["view", "agenda"]);
        eq("y is no view (Year dropped)", act("y"), null);
        eq("n new", act("n"), ["new", null]);
        eq("/ search", act("/"), ["search", null]);
        eq("ctrl+f search", act("ctrl+f"), ["search", null]);
        eq("e edit", act("e"), ["edit", null]);
        eq("enter edit", act("enter"), ["edit", null]);
        eq("delete", act("delete"), ["delete", null]);
        eq("down next event", act("down"), ["select", 1]);
        eq("? help", act("?"), ["help", null]);
        eq("ctrl+b sidebar", act("ctrl+b"), ["sidebar", null]);
        eq("escape is the window's", act("escape"), null);
        eq("unknown", act("q"), null);

        // In a text field only Esc and Ctrl combos act.
        eq("t in a field types", act("t", field), null);
        eq("/ in a field types", act("/", field), null);
        eq("ctrl+f in a field", act("ctrl+f", field), ["search", null]);
        eq("a field keeps escape", K.step("escape", field).eat, false);

        // Every key once.
        const seen = {};
        for (const e of K.keymap)
            for (const k of e.keys) {
                if (seen[k])
                    eq("key " + k + " twice", e.text, seen[k]);
                seen[k] = e.text;
            }

        // The sheet: every group, every entry, caps.
        const sh = K.sheet();
        eq("sheet groups", sh.map(g => g.title), ["Views", "Moving", "Events"]);
        eq("sheet rows", sh.reduce((a, g) => a + g.rows.length, 0), K.keymap.length);
        eq("caps", K.caps("ctrl+f"), [["Ctrl", "F"]]);

        console.log(fails === 0 ? "KEYS OK " + n : "KEYS FAIL " + fails + " of " + n);
        Qt.quit();
    }
}

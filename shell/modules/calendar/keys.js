.pragma library
.import "../windows/keymap.js" as Km

// The calendar window's keymap: one table, read by the key handler
// (designs' CalendarKeys) and the cheat sheet (?), so the sheet never
// drifts from what the keys do. The engine (combos, the text-field rule,
// the sheet) is shared with the music app: modules/windows/keymap.js. Pure
// functions: tools/calendar-keys-test runs them.

const groups = [
    {
        id: "views",
        title: "Views"
    },
    {
        id: "move",
        title: "Moving"
    },
    {
        id: "events",
        title: "Events"
    }
];

const keymap = [
    {
        group: "views",
        act: "view",
        arg: "day",
        keys: ["d"],
        text: "Day"
    },
    {
        group: "views",
        act: "view",
        arg: "week",
        keys: ["w"],
        text: "Week"
    },
    {
        group: "views",
        act: "view",
        arg: "month",
        keys: ["m"],
        text: "Month"
    },
    {
        group: "views",
        act: "view",
        arg: "agenda",
        keys: ["a"],
        text: "Agenda"
    },
    {
        group: "views",
        act: "view",
        arg: "year",
        keys: ["y"],
        text: "Year"
    },
    {
        group: "views",
        act: "sidebar",
        keys: ["ctrl+b"],
        text: "Sidebar on / off"
    },
    {
        group: "views",
        act: "help",
        keys: ["?"],
        text: "These keys"
    },
    {
        group: "move",
        act: "today",
        keys: ["t"],
        text: "Today"
    },
    {
        group: "move",
        act: "step",
        arg: -1,
        keys: ["j", "left"],
        text: "Previous"
    },
    {
        group: "move",
        act: "step",
        arg: 1,
        keys: ["k", "right"],
        text: "Next"
    },
    {
        group: "move",
        act: "search",
        keys: ["/", "ctrl+f"],
        text: "Search events"
    },
    {
        group: "move",
        act: "sync",
        keys: ["ctrl+r"],
        text: "Sync now"
    },
    {
        group: "events",
        act: "new",
        keys: ["n"],
        text: "New event"
    },
    {
        group: "events",
        act: "select",
        arg: -1,
        keys: ["up"],
        text: "Previous event"
    },
    {
        group: "events",
        act: "select",
        arg: 1,
        keys: ["down"],
        text: "Next event"
    },
    {
        group: "events",
        act: "edit",
        keys: ["e", "enter"],
        text: "Edit the selected event"
    },
    {
        group: "events",
        act: "delete",
        keys: ["delete"],
        text: "Delete it (Undo)"
    },
    {
        group: "events",
        keys: ["ctrl+enter"],
        text: "Save (editor)"
    },
    {
        group: "events",
        keys: ["escape"],
        text: "Close: menu, editor, search, selection"
    }
];

function combo(key, text, mods) {
    return Km.combo(key, text, mods);
}
function find(c) {
    return Km.find(keymap, c);
}
// One key press: {act, arg, pending, eat} (keymap.js step(); no chords).
function step(c, ctx) {
    return Km.step(keymap, "", c, ctx);
}
function caps(k) {
    return Km.caps(k);
}
// The cheat sheet: [{title, rows: [{keys: [caps(k)], text}]}].
function sheet() {
    return Km.sheet(groups, keymap);
}

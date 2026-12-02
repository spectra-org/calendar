pragma Singleton

import Quickshell
import QtQuick

// How calendars are shared, for the marks on rows, blocks, bars and chips.
// Data only.
Singleton {
    // Share marks, `shared_mark`: "end" (at the end of rows, blocks, bars,
    // chips), "marker" (in place of the calendar's colour marker) or "off".
    // The design views take it as `shareMark`.
    readonly property string sharedMark: ["end", "marker", "off"].includes(Calendar.widgetConf.shared_mark) ? Calendar.widgetConf.shared_mark : "end"
    // Never while a privacy is in force (the daemon also sends no `shared` then).
    readonly property bool sharedMarks: sharedMark !== "off" && Calendar.privacy === "none"

    // How a calendar is shared: {by: "you" | "other", owner, with}, or null
    // (not shared, marks off, or unknown).
    function sharedOf(account: string, id: string): var {
        if (!sharedMarks)
            return null;
        for (const c of Calendar.legend) {
            if (c.account === account && c.id === id)
                return c.shared;
        }
        return null;
    }
    function eventShared(ev: var): var {
        return ev ? sharedOf(ev.account ?? "", ev.calendar ?? "") : null;
    }
    // The glyph: "group" (shared with you), "share" (shared by you), "".
    function sharedIcon(s: var): string {
        return s ? (s.by === "you" ? "share" : "group") : "";
    }
    // "shared by Anna", "shared with 2", "shared with you", "shared", "".
    function sharedText(s: var): string {
        if (!s)
            return "";
        if (s.by === "you")
            return typeof s.with === "number" && s.with > 0 ? "shared with " + s.with : "shared";
        return s.owner ? "shared by " + s.owner : "shared with you";
    }
    // The short form at the end of the popover's calendar line ("end"): "Anna",
    // "with 3", "shared".
    function sharedShort(s: var): string {
        if (!s)
            return "";
        if (s.by === "you")
            return typeof s.with === "number" && s.with > 0 ? "with " + s.with : "shared";
        return s.owner || "shared";
    }
}

pragma Singleton

import Quickshell
import QtQuick
import "../../../core"
import ".."

// The calendar's sizes (the widget, its views, the window), on Look's scale.
Singleton {
    // The card per size (S agenda, M month, L month + day list;
    // [calendar.widget] height overrides the height), the expanded card (at most this
    // big and this share of the usable area), the L month column's share of the
    // width (bold: wider), the L view switch's width, a month day's number circle,
    // the dots under it (and a multi-day span line), a bold bar's height, a list row
    // (agenda rows are Look.control.sm), a week hour's height and the time axis, a week
    // block's corners, the days strip's number, the time column of a row, the
    // popover's width, the opacity of what is over, the tint of a calendar colour
    // behind its text, the lock entry's title and the two-row box, the legend chip
    // (its height; the dot is Look.calendarChipDot).
    readonly property var width: ({
            s: 340,
            m: 540,
            l: 960
        })
    readonly property var height: ({
            s: 600,
            m: 600,
            l: 600
        })
    readonly property var expanded: ({
            w: 1100,
            h: 760
        })
    readonly property var expandedShare: ({
            w: 0.7,
            h: 0.75
        })
    readonly property real monthShare: 0.58
    readonly property real monthShareBold: 0.64
    readonly property int switchWidth: 300
    readonly property int dayNumber: 26
    readonly property int dot: 5
    readonly property int span: Look.space.xs
    readonly property int bar: 14
    readonly property int row: 38
    readonly property int hour: 48
    readonly property int axis: 44
    readonly property int blockRadius: 6
    readonly property int stripNumber: 30
    readonly property int timeWidth: 40
    readonly property int popoverWidth: 322
    readonly property real past: 0.45
    readonly property real tint: 0.18
    readonly property int lockTitle: 200
    readonly property int lockBox: 220
    readonly property int chip: 24
    // Month: a week's height in the "split" month (the selected day's list under
    // it), the "heat" tints by event count (none, 1, 2, 3 or more; other months'
    // days half), the narrowest week block that still shows its title (narrower:
    // the colour only).
    readonly property int splitRow: 34
    readonly property var heat: [0, 0.10, 0.24, 0.42]
    readonly property int weekTitleMin: 40
    // The narrowest week block that shows a shared calendar's mark.
    readonly property int weekShareMin: 80
    // Editing and the calendars sheet: the sheet's width at L (S, M: the card's
    // width), the popover's width while it is a form, a time field, the date
    // picker, the editor's notes box, the snap of a drag on the week (minutes) and
    // the quick-add line's read delay (ms).
    readonly property int sheetWidth: 400
    readonly property int formWidth: 360
    readonly property int timeField: 72
    readonly property int pickerWidth: 280
    readonly property int notesHeight: 88
    readonly property int snap: 15
    readonly property int parseDelay: 250

    // The window: the float size (as the music window), the most of a monitor it
    // takes, the smallest size, the sidebar and the side pane, an hour in Week
    // and Day, the search field.
    readonly property var floatSize: ({
            w: 1760,
            h: 1040
        })
    readonly property real floatShare: 0.8
    readonly property var windowMin: ({
            w: 720,
            h: 520
        })
    readonly property int sidebar: 280
    readonly property int pane: 400
    // Narrower windows hide the sidebar while the pane is open.
    readonly property int roomy: 1600
    readonly property int windowHour: 54
    readonly property int search: 300
    // The mini month's row height.
    readonly property int miniRow: 32
    // The accounts page: its list, the facts' keys, narrow below.
    readonly property int accountList: 240
    readonly property int accountKey: 96
    readonly property int accountsNarrow: 600

    // Past calendar events: dimmed by opacity on a dark scheme; on a light one
    // opacity washes the text out, so the fill is mixed toward the surface instead
    // and the text stays solid.
    function pastFill(c: color): color {
        return Theme.dark ? c : Qt.tint(c, Qt.alpha(Theme.surface, 1 - past));
    }
    readonly property real pastOpacity: Theme.dark ? past : 1
    // Text in a calendar's colour on its own tint (month bars, bold rows): as is on
    // a dark scheme; on a light one pastel calendar colours vanish on their tint, so
    // the text is mixed toward the scheme's text colour, keeping the hue.
    function tintText(c: color): color {
        return Theme.dark ? c : Qt.tint(c, Qt.alpha(Theme.onSurface, 0.6));
    }
}

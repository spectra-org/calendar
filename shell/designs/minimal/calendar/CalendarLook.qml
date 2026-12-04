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
    // width (bold: wider), a month day's number circle,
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
    readonly property real past: 0.5
    readonly property real tint: 0.22
    // An event block's colour edge (week, all-day, month bars, list rows).
    readonly property int edge: 3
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
    // The widget's week: a day column's width (as many days as fit), the hours
    // that fit the height (08-22; the rest scrolls) and a narrow axis (S).
    readonly property int weekDay: 110
    readonly property int fitFrom: 8
    readonly property int fitTo: 22
    readonly property int axisNarrow: 28
    // The end of a scrolling list: the fade into the card, the scroll thumb.
    readonly property int fade: 48
    readonly property int thumb: 3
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
    // takes, the smallest size, the sidebar and the details card, the search
    // field.
    readonly property var floatSize: ({
            w: 1760,
            h: 1040
        })
    readonly property real floatShare: 0.8
    readonly property var windowMin: ({
            w: 720,
            h: 520
        })
    readonly property int sidebar: 260
    readonly property int pane: 320
    // Narrower windows (the window's width): the sidebar folds behind the menu
    // button, the view switch becomes a menu, the details float as a sheet.
    readonly property int narrow: 1100
    // Agenda: the list's column, the side part (the week, free time) only from
    // this main card width; Day: the time grid's column, its side from this
    // width (narrower: a strip of chips).
    readonly property int agendaColumn: 520
    readonly property int agendaSide: 1000
    readonly property int dayColumn: 560
    readonly property int daySide: 900
    // Month (AM1): a line's height in a cell, the times dropped under this
    // cell width.
    readonly property int monthLine: 18
    readonly property int monthTimeMin: 140
    readonly property int search: 300
    // The mini month's row height.
    readonly property int miniRow: 32
    // The accounts page: its list, the facts' keys, narrow below.
    readonly property int accountList: 240
    readonly property int accountKey: 96
    readonly property int accountsNarrow: 600

    // Text in a calendar's colour on its own tint (month bars, bold rows): as is on
    // a dark scheme; on a light one pastel calendar colours vanish on their tint, so
    // the text is mixed toward the scheme's text colour, keeping the hue.
    function tintText(c: color): color {
        return Theme.dark ? c : Qt.tint(c, Qt.alpha(Theme.onSurface, 0.6));
    }
}

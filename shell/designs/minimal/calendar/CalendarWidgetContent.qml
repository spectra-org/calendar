pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../../../modules/calendar/layout.js" as L
import "../blocks"

// Calendar widget card: one header row (the title, ‹ › in Week and Month,
// the view switch as icons: Agenda | Week | Month at every size, Days only
// by config; the ⋯ menu), then the view; with `toggles = "chips"` a footer
// legend (a chip per calendar that shows or hides it). Sync trouble is a
// chip in the header, nothing while all is well. Editing: the menu's
// Calendars drops the sheet, Add event opens the quick-add line, the popover edits and deletes, a drag on the week
// creates, "More options" opens the editor sheet over the card; Undo after
// a delete. Menus and the date picker are drawn inside the card.
// Layouts: S (the agenda), M (the month; "split": the compact month with
// the selected day's list under it), L (the month with the selected day's
// list beside it; the other views full width; also the expanded card, at
// the window's larger size). A day click selects the day (it never expands
// the card). Busy: a "sharing" chip, grey marks, no Today; hidden: one
// calm card instead. A click on an event opens the popover (a click
// elsewhere on the card or Esc closes it); a click on the card itself
// emits expandRequested() (the window decides). The card's own size is set
// by the window (it grows); the content keeps its layout's size, pinned to
// the card's corner, and is clipped.
//   layout:     "s" | "m" | "l"
//   expanded:   shown as the expanded card (its view, its footer)
//   shareChip:  the "sharing" chip in the header while busy (false in
//               the dock)
//   view:       "month" | "week" | "agenda" | "days" (default: Calendar's)
//   look:       "quiet" | "bold" | "balanced" (default: config)
//   month:      "split" | "bars" | "heat" (default: config)
//   privacy:    "none" | "busy" | "hidden" (default: Calendar's)
//   shareMark:  "end" | "marker" | "off" (default: Calendar's)
//   screenName: the popover belongs to this screen's widget
//   wantWidth, wantHeight: the content size (0: the layout's)
//   maxWidth, maxHeight: the most the layout may take (the usable area)
//   atRight, atBottom: the corner the content is pinned to
//   popEvent, popAnchor: the open popover's event and the clicked item's
//               rect in the card (default: Calendar's, for this screen)
//   base:       the colour under the content, for the lists' fades (its
//               own; transparent, as in the dock: the dock's bar colour)
Surface {
    id: card

    property string layout: Calendar.widgetConf.size ?? "m"
    // A fade into a transparent card draws nothing (a hard cut).
    property color base: color.a > 0 ? color : Look.surfaceColor(Look.barLevel)
    property bool expanded: false
    property bool shareChip: true
    property string view: Calendar.viewFor(expanded)
    property string look: Calendar.widgetConf.look ?? "quiet"
    property string privacy: Calendar.privacy
    property string shareMark: CalendarShares.sharedMark
    property string screenName: ""
    // The content size (0: the layout's, CalendarLook.width/Height).
    property real wantWidth: 0
    property real wantHeight: 0
    property real maxWidth: 100000
    property real maxHeight: 100000
    property bool atRight: false
    property bool atBottom: false
    property string shown: Calendar.shownDay
    property string selected: Calendar.selectedDay
    property var popEvent: Calendar.popScreen === screenName ? Calendar.popEvent : null
    property rect popAnchor: Qt.rect(0, 0, 0, 0)
    // The legend's chips (default: Calendar's).
    property var legend: Calendar.legend
    // How calendars are shown and hidden: "sheet" (the header's Calendars
    // button) or "chips" (the footer legend).
    property string toggles: Calendar.toggles
    // What is open on this card (default: Calendar's for this screen;
    // the gallery sets them): the calendars sheet, the quick-add line, the
    // editor ({draft, ev, status}), the new event from a week drag
    // ({draft}), the popover's mode and its form's status, the undo
    // snackbar ({title, until, error}).
    readonly property bool mine: screenName !== ""
    property bool sheetOpen: mine && Calendar.sheetOn === screenName
    property bool quickOpen: mine && Calendar.quickOn === screenName
    property var editorState: mine && Calendar.editor?.screen === screenName ? Calendar.editor : null
    property var dragState: mine && Calendar.drag?.screen === screenName ? Calendar.drag : null
    property string popMode: Calendar.popMode
    property string popStatus: "idle"
    property var undoItem: CalendarWrites.undoItem
    // Gallery: the agenda opens scrolled to its end.
    property bool agendaEnd: false
    // Gallery: the quick-add line's text and its reading.
    property string quickText: ""
    property var quickParsed: null
    // Adding is possible: editing on, a writable shown calendar, not
    // while sharing.
    property bool canAdd: Calendar.canAdd && !busy && !hiddenCard
    readonly property bool sheetMode: toggles === "sheet" && !busy
    readonly property int shownCount: legend.filter(c => c.shown).length
    // Week: as many days as fit at CalendarLook.weekDay (seven: the week),
    // from the day before (four or more) or from the shown day.
    readonly property int stripDays: L.fitDays(contentWidth - 2 * Look.padding - (layout === "s" && !expanded ? CalendarLook.axisNarrow : CalendarLook.axis), CalendarLook.weekDay)
    readonly property string stripFirst: stripDays >= 7 ? weekFirst : L.stripStart(shown, stripDays)

    signal expandRequested
    signal dismissed

    readonly property bool busy: privacy === "busy"
    readonly property bool hiddenCard: privacy === "hidden"
    readonly property bool large: layout === "l"
    readonly property real contentWidth: Math.min(wantWidth > 0 ? wantWidth : (CalendarLook.width[layout] ?? CalendarLook.width.m), maxWidth)
    readonly property real contentHeight: Math.min(wantHeight > 0 ? wantHeight : (CalendarLook.height[layout] ?? CalendarLook.height.m), maxHeight)
    // The switch: Month, Week and Agenda at every size, Agenda first (the
    // default). Days is a config value only (`view = "days"`), never in the
    // switch.
    readonly property var views: [
        {
            key: "agenda",
            icon: "view_agenda",
            text: "Agenda"
        },
        {
            key: "week",
            icon: "view_week",
            text: "Week"
        },
        {
            key: "month",
            icon: "calendar_month",
            text: "Month"
        }
    ]
    // The month: "split" (the compact month, the selected day's list
    // under it), "bars" (at S dots, as "split") or "heat".
    // At L and expanded every one has the day list beside it.
    property string month: Calendar.monthLook
    readonly property string monthMode: month === "bars" && layout === "s" && !expanded ? "split" : month
    readonly property bool splitBelow: !large && monthMode === "split"
    readonly property string weekFirst: C.weekOf(shown, Calendar.weekStart)

    implicitWidth: contentWidth
    implicitHeight: contentHeight
    radius: Look.radiusLarge
    floating: true

    focus: true
    Keys.onEscapePressed: {
        if (overlay.kind !== "")
            card.closeOverlay();
        else if (card.editorState !== null)
            Calendar.editor = null;
        else if (card.popEvent !== null && card.popMode !== "view")
            Calendar.popMode = "view";
        else if (card.popEvent !== null)
            Calendar.closePopover();
        else if (card.dragState !== null)
            Calendar.drag = null;
        else if (card.quickOpen)
            Calendar.quickOn = "";
        else if (card.sheetOpen)
            Calendar.sheetOn = "";
        else
            card.dismissed();
    }

    // The keyboard comes back to the card when a form closes (Esc).
    readonly property string openKey: [sheetOpen, quickOpen, editorState !== null, dragState !== null, popEvent?.id ?? "", popMode].join("|")
    onOpenKeyChanged: Qt.callLater(() => {
        if (!card.quickOpen && card.editorState === null && card.dragState === null && card.popMode !== "edit")
            card.forceActiveFocus();
    })

    // Menus and the date picker of the forms and the sheet (one at a time,
    // over everything in the card; a click beside it closes it).
    //   openMenu(items, anchor, cb(key)), openDate(day, anchor, cb(day))
    function openMenu(items: var, anchor: Item, cb: var): void {
        overlay.openMenu(items, anchor, cb);
    }
    function openDate(day: string, anchor: Item, cb: var): void {
        overlay.openDate(day, anchor, cb);
    }
    function closeOverlay(): void {
        overlay.close();
    }

    function showPopover(ev: var, item: Item): void {
        const r = item.mapToItem(body, 0, 0, item.width, item.height);
        popAnchor = Qt.rect(r.x, r.y, r.width, r.height);
        Calendar.openPopover(ev, screenName);
    }

    // Under `r` (a rect in the card), above it without room, else as low
    // as fits.
    function placeY(r: rect, h: real): real {
        const below = r.y + r.height + Look.space.sm;
        if (below + h <= body.height - Look.space.sm)
            return below;
        const above = r.y - h - Look.space.sm;
        return Math.max(Look.space.sm, above >= Look.space.sm ? above : body.height - h - Look.space.sm);
    }

    // A drag on the week; the title popover sits at the ghost.
    property rect newAnchor: Qt.rect(0, 0, 0, 0)
    function startNew(day: string, sm: int, em: int, item: Item): void {
        const r = item.mapToItem(body, 0, 0, item.width, item.height);
        newAnchor = Qt.rect(r.x, r.y, r.width, r.height);
        Calendar.startDrag(screenName, day, sm, em);
    }

    // A day click: selects it (its list beside or under the month); bars
    // and heat without a list open the agenda at that day.
    function pickDay(day: string): void {
        if (card.large || card.splitBelow)
            Calendar.selectDay(day);
        else
            Calendar.openDay(day, card.expanded);
    }

    // A click on the card itself (not on an event or a control).
    MouseArea {
        anchors.fill: parent
        onClicked: {
            if (card.popEvent !== null)
                Calendar.closePopover();
            else
                card.expandRequested();
        }
    }

    Item {
        anchors.fill: parent
        clip: true

        Item {
            id: body
            x: card.atRight ? parent.width - width : 0
            y: card.atBottom ? parent.height - height : 0
            width: card.contentWidth
            height: card.contentHeight

            // Hidden: one calm card.
            CalendarCardHidden {
                visible: card.hiddenCard
                anchors.centerIn: parent
                width: parent.width - 2 * Look.padding
            }

            Item {
                id: main
                visible: !card.hiddenCard
                x: Look.padding
                y: Look.padding
                width: parent.width - 2 * Look.padding
                height: parent.height - 2 * Look.padding

                // Header: title, (L: switch), ‹ ›, Today.
                CalendarCardHeader {
                    id: header
                    card: card
                    width: parent.width
                }

                // The quick-add line under the header.
                Item {
                    id: quickBox
                    anchors.top: header.bottom
                    anchors.topMargin: card.quickOpen ? Look.spacing : 0
                    width: parent.width
                    height: card.quickOpen ? quickLoader.height : 0
                    clip: true

                    Loader {
                        id: quickLoader
                        width: parent.width
                        height: item ? item.implicitHeight : 0
                        active: card.quickOpen
                        onLoaded: {
                            if (card.quickText !== "")
                                item.text = card.quickText;
                            if (card.quickParsed !== null)
                                item.parsed = card.quickParsed;
                            Qt.callLater(() => item?.focusField());
                        }

                        sourceComponent: CalendarQuickAdd {
                            mode: "line"
                            host: card
                            onAdded: Calendar.quickOn = ""
                            onMore: d => Calendar.openEditor(card.screenName, d, null)
                        }
                    }
                }

                // What is next today.
                CalendarTodayLine {
                    id: todayLine
                    card: card
                    visible: card.look === "balanced"
                    anchors.top: quickBox.bottom
                    anchors.topMargin: visible ? Look.spacing : 0
                    width: parent.width
                    height: visible ? implicitHeight : 0
                }

                // The view.
                CalendarCardViews {
                    id: viewBox
                    card: card
                    anchors.top: todayLine.bottom
                    anchors.topMargin: Look.spacing
                    anchors.bottom: footer.top
                    anchors.bottomMargin: footer.visible ? Look.spacing : 0
                    width: parent.width
                }

                // Footer: the legend chips (toggles = "chips" only).
                CalendarLegend {
                    id: footer
                    visible: card.toggles === "chips"
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: visible ? implicitHeight : 0
                    legend: card.legend
                    fade: card.base
                    busy: card.busy
                    shareMark: card.shareMark
                }

                // The calendars sheet over the view (under the header; at L
                // at the right).
                MouseArea {
                    anchors.fill: parent
                    visible: card.sheetOpen
                    onClicked: Calendar.sheetOn = ""

                    // A dim over the view, so rows cut off at the sheet's
                    // edge read as behind it.
                    Rectangle {
                        anchors.fill: parent
                        anchors.topMargin: sheetLoader.topY - Look.spacing
                        radius: Look.radiusNormal
                        color: Theme.scrim
                        opacity: 0.4
                    }
                }
                Loader {
                    id: sheetLoader
                    readonly property real topY: header.y + header.height + Look.spacing
                    active: card.sheetOpen && card.sheetMode
                    x: card.large ? parent.width - width : 0
                    y: topY
                    width: card.large ? Math.min(CalendarLook.sheetWidth, parent.width) : parent.width
                    height: item ? item.implicitHeight : 0

                    sourceComponent: CalendarSheet {
                        width: sheetLoader.width
                        legend: card.legend
                        month: card.shown
                        host: card
                        maxHeight: main.height - sheetLoader.topY
                        shareMark: card.shareMark
                    }
                }
            }

            // The popover: under the clicked event (above it when there is no
            // room), inside the card; a click beside it closes it.
            MouseArea {
                anchors.fill: parent
                visible: card.popEvent !== null
                onClicked: Calendar.closePopover()
            }
            CalendarPopover {
                id: popover
                visible: card.popEvent !== null
                ev: card.popEvent
                busy: card.busy
                shareMark: card.shareMark
                mode: card.popMode
                formStatus: card.popStatus
                host: card
                maxWidth: body.width - 2 * Look.space.sm
                x: Math.max(Look.space.sm, Math.min(card.popAnchor.x, body.width - width - Look.space.sm))
                y: card.placeY(card.popAnchor, height)
                onClosed: Calendar.closePopover()
            }

            // The new event's title, under (or over) its ghost.
            MouseArea {
                anchors.fill: parent
                visible: card.dragState !== null
                onClicked: Calendar.drag = null
            }
            CalendarNewPop {
                card: card
                visible: card.dragState !== null
                width: Math.min(CalendarLook.popoverWidth, body.width - 2 * Look.space.sm)
                x: Math.max(Look.space.sm, Math.min(card.newAnchor.x + card.newAnchor.width / 2 - width / 2, body.width - width - Look.space.sm))
                y: card.placeY(card.newAnchor, height)
            }

            // The editor sheet over the whole card.
            Loader {
                id: editorLoader
                active: card.editorState !== null
                width: body.width
                height: body.height
                onLoaded: {
                    slide.restart();
                    Qt.callLater(() => item?.focusForm());
                }

                NumberAnimation {
                    id: slide
                    target: editorLoader
                    property: "y"
                    from: body.height
                    to: 0
                    duration: 400
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: [0.05, 0.7, 0.1, 1, 1, 1]
                }

                sourceComponent: CalendarEditor {
                    ev: card.editorState?.ev ?? null
                    draft: card.editorState?.draft ?? null
                    status: card.editorState?.status ?? "idle"
                    host: card
                    onClosed: Calendar.editor = null
                }
            }

            // The undo snackbar: "Deleted <title>", the seconds left,
            // Undo; a failed delete: why, and a close button.
            CalendarUndoSnack {
                undoItem: card.undoItem
                visible: card.undoItem !== null && !card.hiddenCard
                x: Look.padding
                y: body.height - height - Look.padding
                width: body.width - 2 * Look.padding
                z: 3
            }

            // Menus and the date picker (openMenu, openDate).
            CalendarOverlay {
                id: overlay
                anchors.fill: parent
                z: 5
            }
        }
    }
}

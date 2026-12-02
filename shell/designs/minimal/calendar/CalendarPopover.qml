import QtQuick
import "../../../core"
import ".."
import "../../../modules/calendar"
import "../../../modules/calendar/calendar.js" as C
import "../blocks"

// The event popover: the title (and its calendar colour),
// when (and how soon, how long), the calendar and account, the place and
// the notes. Busy: the time only. With editing on: edit and
// delete buttons for single events of writable calendars; edit turns the
// popover into the small form in place (CalendarEditForm), delete is at
// once (the card shows Undo). A repeating event: "Repeats · edit in
// Nextcloud" with the open-in-browser button, and "Delete series" behind a
// confirm. Read-only calendars: a "read-only" mark, no buttons. The close
// button emits closed(); Esc and a click outside are the widget's.
//   ev:       the event
//   busy:     a privacy is in force
//   mode:     "view" | "edit" | "series" (default: Calendar.popMode)
//   host:     the card (the form's menus and date picker)
//   maxWidth: the most it may take (the form wants CalendarLook.formWidth)
//   formStatus: the form's status to start with (gallery)
//   shareMark: the calendar line of a shared calendar: "end" (the glyph
//             and who at its end) | "marker" (the glyph in the calendar
//             colour for the icon, "Family · shared by Anna") | "off"
Surface {
    id: pop

    property var ev: null
    property bool busy: false
    property string mode: Calendar.popMode
    property var host: null
    property real maxWidth: 100000
    property string formStatus: "idle"
    property string shareMark: CalendarShares.sharedMark

    signal closed

    readonly property color hue: CalendarFormat.eventColor(ev, busy)
    readonly property string rel: ev ? CalendarFormat.relative(ev) : ""
    readonly property bool editing: mode === "edit" && ev !== null && Calendar.canEdit(ev)
    readonly property bool canEdit: !busy && Calendar.canEdit(ev)
    readonly property bool canSeries: !busy && Calendar.canDeleteSeries(ev)
    readonly property bool readOnly: !busy && ev !== null && Calendar.editOn && !Calendar.isWritable(ev.account ?? "", ev.calendar ?? "") && !canEdit
    readonly property string webUrl: busy || !ev ? "" : CalendarAccounts.webUrl(ev.account ?? "")
    readonly property var shared: busy || shareMark === "off" ? null : CalendarShares.eventShared(ev)
    readonly property string webText: webUrl.includes("/apps/calendar") ? "Nextcloud" : "browser"

    width: Math.min(maxWidth, editing ? CalendarLook.formWidth : CalendarLook.popoverWidth)
    height: (editing ? formLoader.height : col.implicitHeight) + 2 * Look.padding
    radius: Look.radiusNormal
    floating: true
    level: "normal"

    function focusForm(): void {
        formLoader.item?.focusTitle();
    }

    Rectangle {
        anchors.fill: parent
        radius: pop.radius
        color: "transparent"
        border.width: Look.stroke.hairline
        border.color: Look.surfaceColor("high")
    }

    // Clicks inside stay inside (the card's outside-click closes it).
    MouseArea {
        anchors.fill: parent
    }

    // The form in place.
    Loader {
        id: formLoader
        x: Look.padding
        y: Look.padding
        width: parent.width - 2 * Look.padding
        height: item ? item.implicitHeight : 0
        active: pop.editing
        onLoaded: Qt.callLater(pop.focusForm)

        sourceComponent: CalendarEditForm {
            ev: pop.ev
            draft: C.draftOf(pop.ev)
            host: pop.host
            status: pop.formStatus
            onSaved: Calendar.closePopover()
            onCancelled: Calendar.popMode = "view"
            onMore: d => Calendar.openEditor(Calendar.popScreen, d, pop.ev)
        }
    }

    Column {
        id: col
        visible: !pop.editing
        x: Look.padding
        y: Look.padding
        width: parent.width - 2 * Look.padding
        spacing: Look.spacing

        Row {
            width: parent.width
            spacing: Look.space.sm + Look.stroke.ring

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: Look.space.md
                height: width
                radius: Look.space.xs
                color: pop.hue
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - Look.space.md - close.width - (marks.visible ? marks.width + parent.spacing : 0) - 2 * parent.spacing
                role: "headline"
                color: pop.busy ? Theme.onSurfaceVariant : Theme.onSurface
                elide: Text.ElideRight
                text: pop.busy ? "Busy" : (pop.ev?.title || "(no title)")
            }
            // Read-only or repeating.
            Row {
                id: marks
                visible: pop.readOnly || (!pop.busy && (pop.ev?.recurring ?? false))
                anchors.verticalCenter: parent.verticalCenter
                spacing: Look.space.xs

                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: pop.readOnly ? "lock" : "repeat"
                    size: Look.icon.sm
                    color: Theme.outline
                }
                Label {
                    visible: pop.readOnly
                    anchors.verticalCenter: parent.verticalCenter
                    role: "caption"
                    color: Theme.outline
                    text: "read-only"
                }
            }
            IconButton {
                id: close
                anchors.verticalCenter: parent.verticalCenter
                icon: "close"
                kind: "plain"
                size: "sm"
                accessibleName: "Close"
                onClicked: pop.closed()
            }
        }

        PopRow {
            icon: "schedule"
            text: pop.ev ? CalendarFormat.when(pop.ev) : ""
            small: pop.ev ? [pop.rel, pop.ev.all_day ? "" : CalendarFormat.duration(pop.ev), pop.ev.recurring ? "repeats" : ""].filter(s => s !== "").join(" · ") : ""
        }
        PopRow {
            visible: !pop.busy
            // A shared calendar's line carries its mark and who shares it.
            readonly property bool marker: pop.shared !== null && pop.shareMark === "marker"
            icon: marker ? CalendarShares.sharedIcon(pop.shared) : "event"
            iconColor: marker ? pop.hue : Theme.onSurfaceVariant
            iconFilled: marker
            text: pop.ev ? [Calendar.calendarName(pop.ev.account ?? "", pop.ev.calendar ?? ""), marker ? CalendarShares.sharedText(pop.shared) : ""].filter(s => s !== "").join(" · ") : ""
            endIcon: pop.shared !== null && pop.shareMark === "end" ? CalendarShares.sharedIcon(pop.shared) : ""
            endText: endIcon !== "" ? CalendarShares.sharedShort(pop.shared) : ""
            small: pop.ev?.account ?? ""
        }
        PopRow {
            visible: !pop.busy && text !== ""
            icon: "location_on"
            text: pop.ev?.location ?? ""
        }
        PopRow {
            visible: !pop.busy && text !== ""
            icon: "notes"
            text: pop.ev?.notes ?? ""
            dim: true
        }
        PopRow {
            visible: pop.busy
            icon: "visibility_off"
            text: "Details hidden while sharing"
            dim: true
        }

        // A repeating event of a writable calendar: changes go to Nextcloud.
        Rectangle {
            visible: Calendar.editOn && !pop.busy && (pop.ev?.recurring ?? false) && pop.mode !== "series" && (pop.canSeries || pop.webUrl !== "")
            width: parent.width
            height: visible ? note.implicitHeight + 2 * Look.space.md : 0
            radius: Look.radiusInside(Look.radiusNormal)
            color: Look.surfaceColor("high")

            Row {
                id: note
                x: Look.space.md
                y: Look.space.md
                width: parent.width - 2 * Look.space.md
                spacing: Look.space.sm

                Icon {
                    name: "info"
                    size: Look.icon.md
                    color: Theme.primary
                }
                Label {
                    width: parent.width - Look.icon.md - parent.spacing
                    role: "bodySmall"
                    wrapMode: Text.Wrap
                    text: "Repeats · edit in Nextcloud for now (one or all of them)."
                }
            }
        }

        // Delete series: the confirm.
        Rectangle {
            visible: pop.mode === "series" && pop.canSeries
            width: parent.width
            height: visible ? confirm.implicitHeight + 2 * Look.space.md : 0
            radius: Look.radiusInside(Look.radiusNormal)
            color: Theme.errorContainer

            Column {
                id: confirm
                x: Look.space.md
                y: Look.space.md
                width: parent.width - 2 * Look.space.md
                spacing: Look.space.sm

                Label {
                    width: parent.width
                    role: "bodyStrong"
                    color: Theme.onErrorContainer
                    wrapMode: Text.Wrap
                    text: "Delete every “" + (pop.ev?.title || "(no title)") + "”, past and future?"
                }
                Row {
                    anchors.right: parent.right
                    spacing: Look.space.sm

                    Button {
                        kind: "tonal"
                        size: "sm"
                        text: "Cancel"
                        onClicked: Calendar.popMode = "view"
                    }
                    Button {
                        size: "sm"
                        icon: "delete"
                        text: "Delete series"
                        fill: Theme.error
                        contentColor: Theme.onError
                        onClicked: CalendarWrites.remove(pop.ev, true)
                    }
                }
            }
        }

        // Actions: edit, delete (or delete series), open in browser.
        Item {
            visible: pop.canEdit || (pop.canSeries && pop.mode !== "series") || pop.webUrl !== ""
            width: parent.width
            height: visible ? Look.control.sm : 0

            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: Look.space.sm

                IconButton {
                    visible: pop.canEdit
                    icon: "edit"
                    size: "sm"
                    accessibleName: "Edit"
                    onClicked: Calendar.popMode = "edit"
                }
                IconButton {
                    visible: pop.canEdit
                    icon: "delete"
                    size: "sm"
                    contentColor: Theme.error
                    accessibleName: "Delete"
                    onClicked: CalendarWrites.remove(pop.ev, false)
                }
                Button {
                    visible: pop.canSeries && pop.mode !== "series"
                    kind: "tonal"
                    size: "sm"
                    icon: "delete"
                    text: "Delete series"
                    onClicked: Calendar.popMode = "series"
                }
            }
            // Open in browser: the event's account's web calendar. Not while
            // sharing.
            Button {
                visible: pop.webUrl !== ""
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                kind: (pop.ev?.recurring ?? false) && Calendar.editOn ? "filled" : "tonal"
                size: "sm"
                icon: "open_in_new"
                text: Calendar.editOn && (pop.ev?.recurring ?? false) ? "Edit in " + pop.webText : Calendar.editOn && pop.webText === "Nextcloud" ? "Nextcloud" : "Open in " + pop.webText
                onClicked: {
                    CalendarAccounts.openWebFor(pop.ev.account ?? "");
                    pop.closed();
                }
            }
        }
    }

    component PopRow: Row {
        id: pr
        property string icon: ""
        property string text: ""
        property string small: ""
        property bool dim: false
        property color iconColor: Theme.onSurfaceVariant
        property bool iconFilled: false
        // At the first line's end ("end"): a glyph and a short text.
        property string endIcon: ""
        property string endText: ""

        width: col.width
        spacing: Look.spacing

        Icon {
            name: pr.icon
            size: Look.icon.md
            filled: pr.iconFilled
            color: pr.iconColor
        }
        Column {
            width: pr.width - Look.icon.md - pr.spacing

            Item {
                width: parent.width
                height: firstLine.height

                Label {
                    id: firstLine
                    width: parent.width - (endRow.visible ? endRow.width + Look.space.sm : 0)
                    role: "body"
                    paragraph: true
                    color: pr.dim ? Theme.onSurfaceVariant : Theme.onSurface
                    wrapMode: Text.Wrap
                    maximumLineCount: 6
                    elide: Text.ElideRight
                    text: pr.text
                }
                Row {
                    id: endRow
                    visible: pr.endIcon !== ""
                    anchors.right: parent.right
                    y: Math.max(0, (Look.icon.sm - height) / 2)
                    spacing: Look.space.xs

                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: pr.endIcon
                        size: Look.icon.sm
                        filled: true
                        color: Theme.onSurfaceVariant
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        role: "caption"
                        color: Theme.onSurfaceVariant
                        text: pr.endText
                    }
                }
            }
            Label {
                visible: pr.small !== ""
                width: parent.width
                role: "caption"
                color: Theme.outline
                elide: Text.ElideRight
                text: pr.small
            }
        }
    }
}

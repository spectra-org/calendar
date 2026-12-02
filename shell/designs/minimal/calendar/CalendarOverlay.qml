pragma ComponentBehavior: Bound

import QtQuick
import "../../../core"
import ".."

// The menus and the date picker of the forms, the sheet and the sidebar
// (one at a time, over everything in its area: the widget card or the
// window). Placed under the item that opened it (above it without
// room), kept inside the area; a click beside it closes it, the keyboard
// goes to it and back to where it was (a form's field) when it closes.
// Fills its parent.
//   openMenu(items, anchor, cb(key)), openDate(day, anchor, cb(day)),
//   close(), kind ("" | "menu" | "date")
Item {
    id: root

    property string kind: ""
    property var items: []
    property string day: ""
    property var cb: null
    property rect at: Qt.rect(0, 0, 0, 0)
    property Item back: null
    readonly property Item shown: kind === "menu" ? menu : kind === "date" ? datePicker : null

    function openMenu(list: var, anchor: Item, f: var): void {
        place(anchor);
        items = list;
        cb = f;
        kind = "menu";
    }
    function openDate(d: string, anchor: Item, f: var): void {
        place(anchor);
        day = d;
        cb = f;
        kind = "date";
    }
    function close(): void {
        kind = "";
        cb = null;
        const b = back;
        back = null;
        if (b)
            b.forceActiveFocus();
    }

    function place(anchor: Item): void {
        if (kind === "")
            back = root.Window.activeFocusItem;
        const r = anchor.mapToItem(root, 0, 0, anchor.width, anchor.height);
        at = Qt.rect(r.x, r.y, r.width, r.height);
    }
    function pick(v: var): void {
        const f = cb;
        close();
        f?.(v);
    }
    // Under `r`, above it without room, else as low as fits.
    function placeY(r: rect, h: real): real {
        const below = r.y + r.height + Look.space.sm;
        if (below + h <= height - Look.space.sm)
            return below;
        const above = r.y - h - Look.space.sm;
        return Math.max(Look.space.sm, above >= Look.space.sm ? above : height - h - Look.space.sm);
    }

    visible: kind !== ""

    MouseArea {
        anchors.fill: parent
        onClicked: root.close()
    }

    Item {
        id: box
        x: root.shown ? Math.max(Look.space.sm, Math.min(root.at.x, root.width - root.shown.width - Look.space.sm)) : 0
        y: root.shown ? root.placeY(root.at, root.shown.height) : 0
        width: root.shown?.width ?? 0
        height: root.shown?.height ?? 0
        onVisibleChanged: {
            if (visible) {
                menu.current = -1;
                box.forceActiveFocus();
            }
        }
        visible: root.kind !== ""
        Keys.forwardTo: [menu]
        Keys.onEscapePressed: root.close()

        CalendarMenu {
            id: menu
            visible: root.kind === "menu"
            items: root.items
            onPicked: key => root.pick(key)
        }
        CalendarDatePicker {
            id: datePicker
            visible: root.kind === "date"
            day: root.day
            onPicked: d => root.pick(d)
        }
    }
}

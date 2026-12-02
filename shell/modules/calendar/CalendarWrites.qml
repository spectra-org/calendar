pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell
import QtQuick
import "calendar.js" as C

// The calendar's requests to the service and its writes: create, update,
// delete (with Undo), the quick-add reading and the search. Data only;
// event text is never logged.
Singleton {
    id: root

    // The last delete, while it can be undone: {req, title, until, error}.
    property var undoItem: null

    // Requests: each gets a `req`; the reply (calendar_write or
    // calendar_parsed; `req` "r<n>") goes to its callback. No daemon: error
    // "offline"; no answer within 80 s (the daemon answers within 75):
    // "server". A delete's req answers twice when it is undone.
    property int reqSeq: 0
    property var pending: ({})

    function sendReq(type: string, body: var, cb: var): string {
        const req = "r" + (++reqSeq);
        if (!CalendarLink.connected) {
            Qt.callLater(() => cb?.({
                    req: req,
                    ok: false,
                    error: "offline"
                }));
            return req;
        }
        pending[req] = {
            cb: cb,
            at: Date.now()
        };
        const msg = {
            type: type,
            req: req
        };
        for (const k in body)
            msg[k] = body[k];
        CalendarLink.send(msg);
        sweep.start();
        return req;
    }
    function answer(msg: var): void {
        const p = pending[msg.req];
        if (!p)
            return;
        delete pending[msg.req];
        p.cb?.(msg);
    }
    function failAll(): void {
        const all = pending;
        pending = {};
        for (const k in all)
            all[k].cb?.({
                req: k,
                ok: false,
                error: "offline"
            });
    }
    Timer {
        id: sweep
        interval: 5000
        repeat: true
        onTriggered: {
            const old = Date.now() - 80000;
            let left = false;
            for (const k in root.pending) {
                if (root.pending[k].at < old)
                    root.answer({
                        req: k,
                        ok: false,
                        error: "server"
                    });
                else
                    left = true;
            }
            if (!left)
                stop();
        }
    }
    Connections {
        target: CalendarLink

        function onCalendarWrite(msg) {
            root.answer(msg);
        }
        function onCalendarParsed(msg) {
            root.answer(msg);
        }
        function onCalendarFound(msg) {
            root.answer(msg);
        }
        function onCalendarDone(msg) {
            root.answer(msg);
        }
        function onConnectedChanged() {
            if (!CalendarLink.connected)
                root.failAll();
        }
    }

    // Adds a draft (its account and calendar).
    function create(draft: var, cb: var): string {
        const ev = C.eventOf(draft);
        ev.repeat = draft.repeat || "none";
        return sendReq("calendar_create", {
            account: draft.account,
            calendar: draft.calendar,
            event: ev
        }, cb);
    }
    // Changes `ev` to the draft (moved when its calendar changed); force:
    // overwrite a newer version on the server.
    function update(ev: var, draft: var, force: bool, cb: var): string {
        const o = C.eventOf(draft);
        if (draft.account !== ev.account || draft.calendar !== ev.calendar) {
            o.account = draft.account;
            o.calendar = draft.calendar;
        }
        return sendReq("calendar_update", {
            id: ev.id,
            event: o,
            force: force
        }, cb);
    }
    // Deletes at once (the daemon holds it undo_sec, then sends it); the
    // snackbar offers Undo meanwhile. series: a repeating event's series.
    function remove(ev: var, series: bool): void {
        const title = ev.title || "(no title)";
        const body = series ? {
            id: ev.id,
            series: true
        } : {
            id: ev.id
        };
        const req = sendReq("calendar_delete", body, msg => {
            if (!msg.ok)
                root.undoItem = {
                    req: msg.req,
                    title: title,
                    until: Date.now() + 6000,
                    error: msg.error || "server"
                };
            else if (root.undoItem?.req === msg.req && typeof msg.undo_until === "number") {
                const until = msg.undo_until < 1e12 ? msg.undo_until * 1000 : msg.undo_until;
                root.undoItem = {
                    req: msg.req,
                    title: title,
                    until: until,
                    error: ""
                };
            }
        });
        Calendar.closeAll();
        undoItem = Calendar.undoSec > 0 ? {
            req: req,
            title: title,
            until: Date.now() + Calendar.undoSec * 1000,
            error: ""
        } : null;
    }
    // Undo of the last delete: calendar_undo carries the delete's req.
    function undo(): void {
        const u = undoItem;
        if (!u || u.error !== "")
            return;
        undoItem = null;
        if (!CalendarLink.connected)
            return;
        pending[u.req] = {
            cb: msg => {
                if (!msg.ok)
                    root.undoItem = {
                        req: u.req,
                        title: u.title,
                        until: Date.now() + 6000,
                        error: msg.error || "server"
                    };
            },
            at: Date.now()
        };
        CalendarLink.send({
            type: "calendar_undo",
            req: u.req
        });
        sweep.start();
    }
    function dropUndo(): void {
        undoItem = null;
    }
    Timer {
        running: root.undoItem !== null
        interval: Math.max(100, (root.undoItem?.until ?? 0) - Date.now())
        onTriggered: root.undoItem = null
    }

    // Reads a quick-add line into {title, start, end, all_day,
    // location, account, calendar}.
    function parse(text: string, cb: var): string {
        return sendReq("calendar_parse", {
            text: text
        }, cb);
    }

    // Searches the synced events (title, place, notes, in the service,
    // never the daemon): cb({req, text, hidden, more, events}); never while
    // a privacy is in force (the service answers hidden then too).
    function search(text: string, cb: var): string {
        if (Calendar.privacy !== "none") {
            Qt.callLater(() => cb?.({
                    req: "",
                    text: text,
                    hidden: true,
                    more: false,
                    events: []
                }));
            return "";
        }
        return sendReq("calendar_search", {
            text: text,
            limit: 200
        }, cb);
    }

    // A write's error for people.
    function writeError(e: string): string {
        return ({
                conflict: "changed in Nextcloud",
                read_only: "calendar is read-only",
                recurring: "repeats: edit in Nextcloud",
                not_found: "event is gone",
                offline: "offline",
                auth: "login refused",
                server: "server error",
                bad_request: "not accepted",
                disabled: "editing is off",
                private: "hidden while sharing"
            })[e] ?? (e || "error");
    }
}

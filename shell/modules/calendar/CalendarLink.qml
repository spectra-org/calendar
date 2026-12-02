pragma Singleton

import Quickshell
import QtQuick
import "../../core"

// The calendar module's own connection to `spectra-calendar` (ServiceLink;
// docs/protocol.md). Spectra's daemon keeps the service
// running; as a fallback the shell starts it too when none answered for a
// few seconds and `autoStart` (the host says the calendar is on), unless it
// was quit on purpose (`bye`, until one answers again). Data only; event
// text is never logged.
//   info:      the last state's `calendar` (null while not connected)
//   reply:     the last `calendar` reply or push (the asked range's events)
//   send(obj), connected, hello(), calendarWrite(msg), calendarParsed(msg),
//              calendarFound(msg) (a search's answer), calendarDone(msg)
//              (an account action's answer)
//   autoStart, stopped, starting, ensure()
Singleton {
    id: root

    readonly property bool connected: link.connected && link.versionOk
    property var info: null
    property bool autoStart: false
    property bool stopped: false
    readonly property bool starting: link.starting
    // Tries without an answer since the last connection.
    property int misses: 0

    // Starts the service unless it answers or a start is under way (a
    // second one started at the same time gives up: one per socket).
    function ensure(): void {
        if (connected || starting)
            return;
        stopped = false;
        console.info("calendar: no service answers; starting one");
        link.start();
    }
    onConnectedChanged: {
        if (connected)
            misses = 0;
    }
    readonly property var replyDefault: ({
            from: "",
            to: "",
            hidden: false,
            events: []
        })
    property var reply: replyDefault

    signal hello
    signal calendarWrite(var msg)
    signal calendarParsed(var msg)
    signal calendarFound(var msg)
    signal calendarDone(var msg)

    function send(obj: var): void {
        if (connected)
            link.send(obj);
    }

    ServiceLink {
        id: link
        app: "calendar"
        binEnv: "SPECTRA_CALENDAR"
        onHello: ok => {
            // One answers: an earlier quit no longer holds.
            root.stopped = false;
            if (ok)
                root.hello();
        }
        onLost: {
            root.reply = root.replyDefault;
            root.info = null;
        }
        onRetried: {
            // The daemon starts it first; the shell after ~4 s without one.
            root.misses += 1;
            if (root.autoStart && !root.stopped && root.misses >= 2)
                root.ensure();
        }
        onMessage: msg => {
            if (msg.type === "bye") {
                root.stopped = true;
            } else if (msg.type === "state") {
                root.info = msg.calendar ?? null;
            } else if (msg.type === "calendar") {
                root.reply = {
                    from: msg.from ?? "",
                    to: msg.to ?? "",
                    hidden: msg.hidden === true,
                    events: msg.events ?? []
                };
            } else if (msg.type === "calendar_write") {
                root.calendarWrite(msg);
            } else if (msg.type === "calendar_parsed") {
                root.calendarParsed(msg);
            } else if (msg.type === "calendar_done") {
                root.calendarDone(msg);
            } else if (msg.type === "calendar_found") {
                root.calendarFound(msg);
            } else if (msg.type === "error") {
                console.warn("calendar: " + (msg.message ?? "error"));
            }
        }
    }
}

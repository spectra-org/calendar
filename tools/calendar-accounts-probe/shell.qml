//@ pragma UseQApplication
import Quickshell
import Quickshell.Io
import QtQuick
import "shell/core"
import "shell/designs/minimal"
import "shell/designs/minimal/blocks"
import "shell/designs/minimal/calendar/accounts"
import "shell/modules/calendar"

// tools/calendar-accounts-probe: see run.sh.
ShellRoot {
    id: root

    property int phase: 0
    property int fails: 0
    property bool vaultUp: false
    property var got: []
    readonly property real nowS: Date.now() / 1000
    readonly property var sharedNc: [
        {
            name: "nextcloud",
            kind: "nextcloud",
            url: "https://cloud.example.org",
            user: "alice",
            display_name: "Alice Example",
            secret: "spectra/nextcloud"
        }
    ]

    function log(s) {
        console.log("PROBE " + s);
    }
    function eq(name, got, want) {
        const g = JSON.stringify(got), w = JSON.stringify(want);
        if (g !== w) {
            fails++;
            log("FAIL " + name + ": got " + g + " want " + w);
        } else {
            log(name + " = " + g);
        }
    }
    // The first item under `item` (depth first) for which `pred` holds.
    function findIn(item, pred) {
        for (const c of item?.children ?? []) {
            if (pred(c))
                return c;
            const f = findIn(c, pred);
            if (f)
                return f;
        }
        return null;
    }
    function grab(file) {
        const dir = Quickshell.env("PROBE_OUT");
        if (dir)
            page.grabToImage(r => root.log("saved " + file + "=" + r.saveToFile(dir + "/" + file)));
    }

    // A fake vault: says hello, records what a form sends.
    SocketServer {
        active: root.vaultUp
        path: Paths.socket("vault")
        handler: Socket {
            id: conn
            parser: SplitParser {
                onRead: line => {
                    if (JSON.parse(line).type === "hello") {
                        conn.write(JSON.stringify({
                            type: "hello",
                            version: 1
                        }) + "\n");
                        conn.flush();
                    }
                    root.got = root.got.concat([line]);
                }
            }
        }
    }

    Component.onCompleted: {
        CalendarAccounts.sharedFake = sharedNc;
        CalendarLink.info = fakeInfo;
    }
    // Set again before each look: the link clears it while no service answers.
    readonly property var fakeInfo: ({
            enable: true,
            private: "none",
            accounts: [
                {
                    name: "alice",
                    kind: "nextcloud",
                    url: "https://cloud.example.org/remote.php/dav",
                    host: "cloud.example.org",
                    source: "app",
                    locked: [],
                    login: "ok",
                    auth: "shared",
                    shared: "nextcloud",
                    status: "ok",
                    last_sync: root.nowS - 120,
                    web_url: "https://cloud.example.org/apps/calendar/",
                    calendars: [
                        {
                            name: "Personal"
                        },
                        {
                            name: "Family"
                        }
                    ]
                },
                {
                    name: "old",
                    kind: "nextcloud",
                    url: "",
                    host: "",
                    source: "app",
                    locked: [],
                    login: "needed",
                    auth: "shared",
                    shared: "nextcloud-2",
                    status: "never",
                    calendars: []
                },
                {
                    name: "work",
                    kind: "caldav",
                    url: "https://dav.work.example/",
                    host: "dav.work.example",
                    source: "app",
                    locked: [],
                    login: "ok",
                    auth: "password",
                    status: "ok",
                    last_sync: root.nowS - 60,
                    calendars: []
                }
            ]
        })

    FloatingWindow {
        implicitWidth: 2080
        implicitHeight: 1080
        visible: true
        color: Theme.surface

        Rectangle {
            id: page
            anchors.fill: parent
            color: Theme.surface

            Grid {
                x: Look.space.xl
                y: Look.space.xl
                columns: 3
                spacing: Look.space.lg

                Surface {
                    width: 490
                    height: 500
                    level: "high"
                    bordered: false

                    CalendarAccountAdd {
                        id: addNc
                        anchors.fill: parent
                        anchors.margins: Look.space.xl
                        kind: "nextcloud"
                        step: 2
                    }
                }
                Surface {
                    width: 490
                    height: 500
                    level: "high"
                    bordered: false

                    CalendarAccountAdd {
                        id: addDav
                        anchors.fill: parent
                        anchors.margins: Look.space.xl
                        kind: "caldav"
                        step: 2
                    }
                }
                Surface {
                    width: 490
                    height: 500
                    level: "high"
                    bordered: false

                    CalendarAccountAdd {
                        id: addAgain
                        anchors.fill: parent
                        anchors.margins: Look.space.xl
                        again: CalendarAccounts.find("alice")
                    }
                }
                Surface {
                    width: 740
                    height: 500
                    level: "high"
                    bordered: false

                    CalendarAccountDetail {
                        id: detail
                        anchors.fill: parent
                        anchors.margins: Look.space.xl
                        account: CalendarAccounts.find("alice")
                    }
                }
                Surface {
                    width: 740
                    height: 500
                    level: "high"
                    bordered: false

                    CalendarAccountDetail {
                        id: gone
                        anchors.fill: parent
                        anchors.margins: Look.space.xl
                        account: CalendarAccounts.find("old")
                    }
                }
            }
        }
    }

    Timer {
        interval: 400
        running: true
        repeat: true
        onTriggered: {
            const shareBox = root.findIn(addNc, c => c.hasOwnProperty("apps") && c.hasOwnProperty("checked"));
            const fill = root.findIn(addDav, c => c.hasOwnProperty("cls") && c.hasOwnProperty("shown"));
            const buttons = item => {
                const out = [];
                const walk = i => {
                    for (const c of i?.children ?? []) {
                        if (c.hasOwnProperty("kind") && c.hasOwnProperty("text") && c.hasOwnProperty("icon") && c.visible && c.text)
                            out.push(c.text);
                        walk(c);
                    }
                };
                walk(item);
                return out;
            };
            switch (root.phase++) {
            case 1:
                CalendarLink.info = root.fakeInfo;
                break;
            case 2:
                // A shared account exists: preselected, no server, added at once.
                root.eq("shared offered", CalendarAccounts.shared?.user, "alice");
                root.eq("shared preselected", addNc.usingShared, true);
                root.eq("shared name (alice taken)", addNc.name, "alice-2");
                root.eq("shared form", addNc.formValues, {
                    kind: "nextcloud",
                    name: "alice-2",
                    shared: "nextcloud"
                });
                root.eq("shared labels", addNc.labels, ["Kind", "Account", "Done"]);
                root.eq("shared primary", addNc.primaryText, "Add");
                root.eq("shared no test", addNc.untested, false);
                root.eq("share box hidden with a shared account", shareBox?.visible, false);
                root.eq("again of a shared one renews it", addAgain.step, 3);
                root.eq("detail subtitle", detail.children[0].subtitle, "Nextcloud · your Nextcloud account");
                root.eq("detail buttons (no Sign in, Sign out or Remove)", buttons(detail), ["Sync now", "Remove from Calendar", "Manage account", "Test connection"]);
                root.eq("gone: its shared account missing", gone.sharedGone, true);
                root.eq("gone banner", gone.children[0].fixText, "Remove from Calendar");
                root.eq("row line", CalendarAccounts.stateOf(CalendarAccounts.find("alice")).text, "Synced 2 min ago · your Nextcloud account");
                root.eq("own account row untouched", CalendarAccounts.stateOf(CalendarAccounts.find("work")).text, "Synced 1 min ago");
                root.grab("shared.png");
                break;
            case 3:
                CalendarLink.info = root.fakeInfo;
                break;
            case 4:
                // "Sign in separately": the full own path (server, browser).
                addNc.useShared = false;
                break;
            case 5:
                root.eq("separately labels", addNc.labels, ["Kind", "Server", "Sign in"]);
                root.eq("separately share", addNc.formValues.share, false);
                root.eq("separately no shared field", addNc.formValues.shared, undefined);
                root.eq("separately tests first", addNc.untested, true);
                // No shared account at all.
                CalendarAccounts.sharedFake = [];
                root.vaultUp = true;
                break;
            case 6:
                root.eq("none: no choice", addNc.shared, null);
                root.eq("none: share box", shareBox?.visible, true);
                root.eq("none: share on by default", addNc.formValues.share, true);
                shareBox.checked = false;
                break;
            case 7:
                root.eq("none: share off keeps it Calendar's own", addNc.formValues.share, false);
                shareBox.checked = true;
                break;
            case 19:
                CalendarLink.info = root.fakeInfo;
                break;
            case 20:
                root.eq("fill from vault shown", fill?.shown, true);
                root.eq("fill class", fill?.cls, "spectra-calendar");
                root.grab("none.png");
                break;
            case 22:
                root.log(root.fails === 0 ? "OK" : "FAILED " + root.fails);
                Qt.quit();
                break;
            }
        }
    }
}

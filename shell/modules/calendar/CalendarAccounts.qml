pragma Singleton

import QtQuick
import Quickshell
import "."
import "../../core"
import "../accounts/accounts.js" as Accounts

// The calendar's accounts (the accounts kit's provider): every account
// from `state.calendar.accounts` (sync state, source, lock, sign-in), the
// sign-in the service runs (`signin`), the last test (`check`), and the
// actions. Accounts added here go to calendar/accounts.json in the service,
// passwords to the keyring; nothing to the config.
Singleton {
    id: root

    // The kit's shape: `sync.status` while syncing (the avatar's dot),
    // `enabled` false while the calendar is off.
    readonly property var list: (Calendar.info.accounts ?? []).map(a => Object.assign({}, a, {
            enabled: a.status !== "off",
            sync: {
                status: a.status === "syncing" ? "syncing" : ""
            }
        }))
    readonly property var signin: Calendar.info.signin ?? null
    readonly property var problems: list.filter(a => a.enabled && (a.status === "error" || a.login === "needed"))
    readonly property bool syncing: list.some(a => a.status === "syncing")
    readonly property bool offline: list.length > 0 && list.every(a => a.status === "offline")
    // The sidebar row's word: "1 problem", "Syncing", "Offline" or "".
    readonly property string note: problems.length > 0 ? (problems.length === 1 ? "1 problem" : problems.length + " problems") : syncing ? "Syncing" : offline ? "Offline" : ""

    function find(name: string): var {
        return list.find(a => a.name === name) ?? null;
    }

    // --- Actions --------------------------------------------------------------

    function syncAll(): void {
        CalendarLink.send({
            type: "calendar_sync"
        });
    }
    // form: {kind, name, url, username, password}; cb(reply): started or why not.
    function add(form: var, cb: var): void {
        CalendarWrites.sendReq("account_add", {
            form: form
        }, cb);
    }
    function login(name: string, form: var, cb: var): void {
        CalendarWrites.sendReq("account_login", {
            account: name,
            form: form
        }, cb);
    }
    function logout(name: string): void {
        CalendarWrites.sendReq("account_logout", {
            account: name
        }, null);
    }
    function remove(name: string): void {
        CalendarWrites.sendReq("account_remove", {
            account: name
        }, null);
    }
    function cancel(): void {
        CalendarWrites.sendReq("account_cancel", {}, null);
    }
    // A test the service refused or never got (none running: `offline`).
    property var failedCheck: null
    readonly property var check: failedCheck ?? Calendar.info.check ?? null
    function testDone(name: string): var {
        return r => {
            if (!r.ok)
                root.failedCheck = {
                    account: name,
                    step: "done",
                    ok: false,
                    problem: r.error === "offline" ? "no_service" : (r.error ?? "server")
                };
        };
    }
    function test(form: var): void {
        failedCheck = null;
        CalendarWrites.sendReq("account_test", {
            form: form
        }, testDone((form?.name ?? "").trim()));
    }
    function testAccount(name: string): void {
        failedCheck = null;
        CalendarWrites.sendReq("account_test", {
            account: name
        }, testDone(name));
    }
    function checkLine(c: var, kind: string): var {
        return Accounts.checkLine(c, {
            server: kindName(kind),
            warns: {
                unchecked: kind === "nextcloud" ? "Nextcloud answers; you sign in with the browser next." : "The server answers; user and password were not checked (none given)."
            },
            problems: {
                not_found: ["Nothing there (404)", kind === "nextcloud" ? "Use the address you open Nextcloud with." : "Use the CalDAV address (e.g. …/remote.php/dav or …/dav.php)."],
                wrong_kind: [kind === "nextcloud" ? "That is not a Nextcloud" : "That is not a CalDAV server", "Check the address."],
                no_service: ["The calendar service is not running", "It starts on use; try again in a moment."]
            }
        });
    }
    // The login page of a waiting Nextcloud sign-in, opened once (only
    // with a service: never from fake data).
    property string opened: ""
    onSigninChanged: {
        const u = signin?.step === "browser" ? (signin.url ?? "") : "";
        if (u !== "" && u !== opened && CalendarLink.connected) {
            opened = u;
            Qt.openUrlExternally(u);
        }
    }
    function openWeb(a: var): void {
        if (a?.web_url)
            Qt.openUrlExternally(a.web_url);
    }

    // --- Words ------------------------------------------------------------------

    function kindName(kind: string): string {
        return kind === "nextcloud" ? "Nextcloud" : "CalDAV";
    }
    function kindIcon(kind: string): string {
        return kind === "nextcloud" ? "cloud" : "calendar_month";
    }
    function kindTertiary(kind: string): bool {
        return kind !== "nextcloud";
    }
    function errorText(kind: string): string {
        return Accounts.errorText(kind, {
            auth: "The server refused the password (revoked?)",
            not_keyring: "Signed in by a password file or command: change it in the config",
            no_flow: "That server did not start a Nextcloud sign-in",
            other_origin: "The server named another address to sign in; refused",
            bad_kind: "Nextcloud or CalDAV only",
            forbidden: "No access",
            no_calendars: "No calendars found at that address",
            redirect: "Redirected to another server; refused",
            offline: "The calendar service is not running"
        });
    }
    function authText(a: var): string {
        return ({
                device: "Nextcloud sign-in (app password) · keyring",
                password: "User and password · keyring",
                file: "Password file or command"
            })[a?.auth ?? ""] ?? "";
    }
    function ago(sec: real): string {
        return Accounts.ago(Calendar.nowMs, sec ? sec * 1000 : 0);
    }
    // The account's one state line: {text, tone: ""|"primary"|"error"|"warn", icon}.
    function stateOf(a: var): var {
        if (!a)
            return {
                text: "",
                tone: "",
                icon: ""
            };
        if (a.status === "off")
            return {
                text: "Calendar off",
                tone: "",
                icon: "power_settings_new"
            };
        if (a.login === "needed" && a.auth !== "file")
            return {
                text: "Sign in needed",
                tone: "warn",
                icon: "login"
            };
        // A locked keyring (autologin): syncs once it unlocks.
        if (a.status === "keyring")
            return {
                text: "Waiting for the keyring to unlock",
                tone: "",
                icon: "lock_clock"
            };
        if (a.status === "syncing")
            return {
                text: "Syncing…",
                tone: "primary",
                icon: "sync"
            };
        if (a.status === "error")
            return {
                text: errorText(a.error ?? ""),
                tone: "error",
                icon: "error"
            };
        if (a.status === "offline")
            return {
                text: "Offline · cached copy",
                tone: "",
                icon: "cloud_off"
            };
        if (a.status === "never" || !a.last_sync)
            return {
                text: "Not synced yet",
                tone: "",
                icon: ""
            };
        return {
            text: "Synced " + ago(a.last_sync),
            tone: "",
            icon: ""
        };
    }
    function needsSignIn(a: var): bool {
        return Accounts.needsSignIn(a);
    }

    // The footer's sync line: {kind: "none" | "error" | "offline" | "syncing"
    // | "never" | "ok", error, since, last} from the account statuses (the
    // worst wins; `last` is the oldest last sync).
    readonly property var syncStatus: {
        const accs = Calendar.info.accounts ?? [];
        if (accs.length === 0)
            return {
                kind: "none"
            };
        const err = accs.find(a => a.status === "error");
        if (err)
            return {
                kind: "error",
                error: err.error ?? ""
            };
        const off = accs.find(a => a.status === "offline");
        if (off)
            return {
                kind: "offline",
                since: off.offline_since ?? null
            };
        if (accs.some(a => a.status === "syncing"))
            return {
                kind: "syncing"
            };
        const syncs = accs.map(a => a.last_sync).filter(s => typeof s === "number");
        if (syncs.length < accs.length)
            return {
                kind: "never"
            };
        return {
            kind: "ok",
            last: Math.min(...syncs)
        };
    }

    // Open in browser: an
    // account's web calendar (`web_url`, Nextcloud's by default). "" for
    // `account`: the first account that has one. "" when none.
    function webUrl(account: string): string {
        for (const a of Calendar.info.accounts ?? []) {
            if ((account === "" || a.name === account) && a.web_url)
                return a.web_url;
        }
        return "";
    }
    // Opens it with xdg-open (the session's own Qt settings).
    function openWebFor(account: string): void {
        const url = webUrl(account);
        if (url === "" || !url.startsWith("https://"))
            return;
        Quickshell.execDetached({
            command: ["xdg-open", url],
            workingDirectory: Quickshell.env("HOME"),
            environment: SessionEnv.restore
        });
    }
}

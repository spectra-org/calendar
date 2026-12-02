pragma ComponentBehavior: Bound

import QtQuick
import "../../../../modules/calendar"
import "../../accounts"
import ".."

// The selected calendar account on the accounts kit's frame: its problem
// first with the fix (Sign in, Sign in again, Try again), the sync (Sync
// now), server and sign-in (a config account's locked: change them
// there), its calendars, Test connection, then Sign in, Sign out or Remove.
// Open in browser in the header (its web calendar).
//   account: a `state.calendar.accounts` entry (CalendarAccounts.list)
//   signInAgain(): the sign-in steps for it
AccountDetailFrame {
    id: root

    readonly property var line: CalendarAccounts.stateOf(a)
    readonly property bool managed: a.source === "config"
    readonly property bool signIn: CalendarAccounts.needsSignIn(a)
    readonly property bool syncing: a.status === "syncing"
    readonly property var cals: (a.calendars ?? []).filter(c => c.enable !== false).map(c => c.name)

    icon: CalendarAccounts.kindIcon(a.kind ?? "")
    tertiary: CalendarAccounts.kindTertiary(a.kind ?? "")
    subtitle: CalendarAccounts.kindName(a.kind ?? "") + (a.host ? " · " + a.host : "")
    webShown: (a.web_url ?? "") !== ""
    webName: "Open the calendar in the browser"
    onOpenWeb: CalendarAccounts.openWeb(a)

    problem: a.enabled !== false && (signIn || a.status === "error" || a.status === "offline")
    offline: a.status === "offline" && !signIn
    problemText: signIn ? (a.login === "needed" ? "Sign in needed: this account has no password here yet." : "The server refused the stored password. Sign in again.") : offline ? "Offline: the server can't be reached. The cached calendars are shown; it is tried again by itself." : line.text + ". The cached calendars are shown."
    fixIcon: signIn ? "login" : "refresh"
    fixText: signIn ? (a.login === "needed" ? "Sign in" : "Sign in again") : "Try again"
    onFix: signIn ? signInAgain() : CalendarAccounts.syncAll()

    checking: CalendarAccounts.check?.step === "checking"
    checkLine: CalendarAccounts.check?.account === a.name ? CalendarAccounts.checkLine(CalendarAccounts.check, a.kind ?? "") : null
    onTest: CalendarAccounts.testAccount(a.name)
    onSignOut: CalendarAccounts.logout(a.name)
    onRemove: CalendarAccounts.remove(a.name)

    AccountSyncRow {
        width: parent.width
        syncing: root.syncing
        text: root.syncing ? "Syncing…" : root.a.last_sync ? "Synced " + CalendarAccounts.ago(root.a.last_sync) : "Not synced yet"
        showButton: root.a.enabled !== false && !root.syncing
        onSyncNow: CalendarAccounts.syncAll()
    }

    AccountFacts {
        width: parent.width
        keyWidth: CalendarLook.accountKey
        facts: [["Server", root.a.url || "hidden while sharing", root.managed], ["Sign-in", CalendarAccounts.authText(root.a), root.managed && root.file], ["Calendars", root.cals.length > 0 ? root.cals.join(", ") : "none yet"], ["From", !root.managed ? (root.a.adopted ? "Kept in the app (moved from the config)" : "Added in the app") : "Managed by " + (root.a.managed_by || "the config") + " (server and user: change them there)", root.managed]]
    }
}

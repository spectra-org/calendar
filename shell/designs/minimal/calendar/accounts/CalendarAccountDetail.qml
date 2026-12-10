pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/calendar"
import "../../../../modules/accounts/accounts.js" as Accounts
import "../../blocks"
import "../../accounts"
import "../.."
import ".."

// The selected calendar account on the accounts kit's frame: its problem
// first with the fix (Sign in, Sign in again, Try again), the sync (Sync
// now), server and sign-in (a config account's locked: change them
// there), its calendars, Test connection, then Sign in, Sign out or Remove.
// Open in browser in the header (its web calendar). One using the shared
// Nextcloud account (174 NA2) signs in and out there: "Remove from
// Calendar" (the account and the other apps stay signed in) and "Manage
// account" instead of Sign out.
//   account: a `state.calendar.accounts` entry (CalendarAccounts.list)
//   signInAgain(): the sign-in steps for it
Item {
    id: root

    property var account: null
    readonly property var e: account ?? ({})
    readonly property bool usesShared: (e.shared ?? "") !== ""
    readonly property var line: CalendarAccounts.stateOf(e)
    readonly property bool managed: e.source === "config"
    readonly property bool signIn: CalendarAccounts.needsSignIn(e)
    readonly property bool syncing: e.status === "syncing"
    readonly property var cals: (e.calendars ?? []).filter(c => c.enable !== false).map(c => c.name)
    readonly property bool sharedGone: usesShared && CalendarAccounts.sharedOf(e) === null

    signal signInAgain

    AccountDetailFrame {
        id: frame
        anchors.fill: parent
        // The frame's own Sign in / Sign out / Remove stay away for a shared one
        // (its buttons are below).
        account: root.usesShared ? Object.assign({}, root.e, {
            auth: "file",
            source: "shared"
        }) : root.account
        icon: CalendarAccounts.kindIcon(root.e.kind ?? "")
        tertiary: CalendarAccounts.kindTertiary(root.e.kind ?? "")
        subtitle: CalendarAccounts.kindName(root.e.kind ?? "") + (root.usesShared ? " · " + Accounts.sharedNote(root.e, "Nextcloud") : root.e.host ? " · " + root.e.host : "")
        webShown: (root.e.web_url ?? "") !== ""
        webName: "Open the calendar in the browser"
        onOpenWeb: CalendarAccounts.openWeb(root.e)

        problem: root.sharedGone || root.e.enabled !== false && (root.signIn || root.e.status === "error" || root.e.status === "offline")
        offline: root.e.status === "offline" && !root.signIn
        problemText: root.sharedGone ? "Your Nextcloud account was signed out everywhere. Sign it in again in its app, or remove it here and add Calendar's own sign-in." : root.signIn ? (root.e.login === "needed" ? "Sign in needed: this account has no password here yet." : root.usesShared ? "The server refused your Nextcloud account's app password. Sign in again: every app using it is signed in again." : "The server refused the stored password. Sign in again.") : frame.offline ? "Offline: the server can't be reached. The cached calendars are shown; it is tried again by itself." : root.line.text + ". The cached calendars are shown."
        fixIcon: root.sharedGone ? "delete" : root.signIn ? "login" : "refresh"
        fixText: root.sharedGone ? "Remove from Calendar" : root.signIn ? (root.e.login === "needed" ? "Sign in" : "Sign in again") : "Try again"
        onFix: root.sharedGone ? CalendarAccounts.remove(root.e.name) : root.signIn ? root.signInAgain() : CalendarAccounts.syncAll()
        onSignInAgain: root.signInAgain()

        checking: CalendarAccounts.check?.step === "checking"
        checkLine: CalendarAccounts.check?.account === root.e.name ? CalendarAccounts.checkLine(CalendarAccounts.check, root.e.kind ?? "") : null
        onTest: CalendarAccounts.testAccount(root.e.name)
        onSignOut: CalendarAccounts.logout(root.e.name)
        onRemove: CalendarAccounts.remove(root.e.name)

        AccountSyncRow {
            width: parent.width
            syncing: root.syncing
            text: root.syncing ? "Syncing…" : root.e.last_sync ? "Synced " + CalendarAccounts.ago(root.e.last_sync) : "Not synced yet"
            showButton: root.e.enabled !== false && !root.syncing
            onSyncNow: CalendarAccounts.syncAll()
        }

        AccountFacts {
            width: parent.width
            keyWidth: CalendarLook.accountKey
            facts: [["Server", root.e.url || (root.sharedGone ? "none: the shared account is gone" : "hidden while sharing"), root.managed], ["Sign-in", CalendarAccounts.authText(root.e), root.managed && root.e.auth === "file"], ["Calendars", root.cals.length > 0 ? root.cals.join(", ") : "none yet"], ["From", !root.managed ? (root.e.adopted ? "Kept in the app (moved from the config)" : "Added in the app") : "Managed by " + (root.e.managed_by || "the config") + " (server and user: change them there)", root.managed]]
        }

        // One using the shared account: what Remove does, and its buttons.
        Label {
            visible: root.usesShared && !root.sharedGone
            width: parent.width
            role: "bodySmall"
            wrapMode: Text.Wrap
            color: Theme.onSurfaceVariant
            text: "Removing it here stops Calendar using it; your Nextcloud account and the other apps stay signed in."
        }
        Row {
            visible: root.usesShared && !root.sharedGone
            spacing: Look.space.sm

            Button {
                kind: "tonal"
                size: "sm"
                icon: "delete"
                text: "Remove from Calendar"
                onClicked: CalendarAccounts.remove(root.e.name)
            }
            Button {
                kind: "tonal"
                size: "sm"
                icon: "open_in_new"
                text: "Manage account"
                onClicked: CalendarAccounts.manageShared(root.e)
            }
        }
    }
}

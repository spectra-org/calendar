pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/calendar"
import "../../../../modules/accounts/accounts.js" as Accounts
import "../../blocks"
import "../../accounts"
import "../.."
import ".."

// Adding a calendar account, or signing one in again (the accounts
// kit's steps): 1 the kind (Nextcloud, CalDAV), 2 the
// server (address and name; CalDAV also user and password, with Fill from
// vault) with Test connection, 3 Nextcloud's sign-in in the browser (Login
// Flow v2: the page opens on the press, the service polls until it is
// approved there). With a shared Nextcloud account (174 NA2), step 2
// offers "Use your Nextcloud account" (preselected: added at once, no
// server, no sign-in) or "Sign in separately"; with none, a Nextcloud
// sign-in may become it ("Let my other apps use this account"). Calendar
// works the same either way. The service checks it, keeps the password in
// the keyring and the account in calendar/accounts.json.
//   again:  an account to sign in again (null: a new one)
//   finished(name), cancelled()
AccountServiceAdd {
    id: root

    property string kind: again?.kind ?? "nextcloud"
    readonly property bool nextcloud: kind === "nextcloud"
    // The shared account to offer (a new Nextcloud account only).
    readonly property var shared: !again && nextcloud ? CalendarAccounts.shared : null
    property bool useShared: true
    readonly property bool usingShared: shared !== null && useShared
    readonly property string sharedName: CalendarAccounts.freeName(shared)

    service: CalendarAccounts
    opensBrowser: true
    step: again ? (nextcloud ? 3 : 2) : 1
    testStep: usingShared ? 0 : 2
    lastStep: nextcloud && !usingShared ? 3 : 2
    name: again ? again.name : usingShared ? sharedName : nameField.text.trim()
    formValues: usingShared ? ({
            kind: kind,
            name: name,
            shared: shared.name
        }) : ({
            kind: kind,
            name: name,
            url: urlField.text.trim(),
            username: login.user.trim(),
            password: nextcloud && step === 3 ? "" : login.password,
            share: nextcloud && shared === null && !again && shareBox.checked
        })
    formKey: JSON.stringify([kind, urlField.text, nameField.text, login.user, login.password])
    testable: usingShared || urlField.text.trim() !== ""
    fieldProblems: step === 2 && !again && !usingShared ? ({
            url: Accounts.urlProblem(urlField.text),
            name: Accounts.nameProblem(nameField.text, CalendarAccounts.list.map(a => a.name))
        }) : ({})
    labels: again ? (nextcloud ? ["Sign in"] : ["Password"]) : usingShared ? ["Kind", "Account", "Done"] : ["Kind", "Server", nextcloud ? "Sign in" : "Done"]
    title: again ? "Sign in to " + again.name + (again.login === "needed" ? "" : " again") : usingShared && step === 2 ? "Which Nextcloud account?" : "Add a calendar account"
    browserAgain: step === 3 && signin?.step === "browser" && browserUrl !== ""
    primaryText: step === 1 || (step === 2 && nextcloud && !usingShared) ? "Next" : step === 3 ? "Continue in the browser" : again ? "Sign in" : "Add"

    // 1 · The kind.
    Grid {
        visible: root.step === 1
        width: parent.width
        columns: 2
        columnSpacing: Look.space.md
        rowSpacing: Look.space.md

        Repeater {
            model: [
                {
                    kind: "nextcloud",
                    text: "Nextcloud",
                    body: "Sign in with the browser; your calendars are found by themselves."
                },
                {
                    kind: "caldav",
                    text: "CalDAV",
                    body: "Any CalDAV server (Radicale, Baïkal, Fastmail…) with a user and password."
                }
            ]

            AccountKindTile {
                required property var modelData
                width: (root.formWidth - Look.space.md) / 2
                kind: modelData.kind
                icon: CalendarAccounts.kindIcon(modelData.kind)
                tertiary: CalendarAccounts.kindTertiary(modelData.kind)
                title: modelData.text
                body: modelData.body
                selected: root.kind === modelData.kind
                onClicked: {
                    root.kind = modelData.kind;
                    root.flow.chose(true);
                }
            }
        }
    }

    // 2 · Which Nextcloud account (a shared one exists).
    AccountSharedChoice {
        visible: root.step === 2 && root.shared !== null
        width: parent.width
        shared: root.shared
        appName: "Calendar"
        serviceName: "Nextcloud"
        useShared: root.useShared
        onChose: use => root.useShared = use
    }

    // 2 · The server.
    Column {
        visible: (root.step === 2 || (root.step === 3 && !root.again)) && !root.usingShared
        width: parent.width
        spacing: Look.space.md
        enabled: root.step === 2

        Label {
            visible: root.nextcloud && !root.again && root.shared === null
            width: parent.width
            role: "body"
            wrapMode: Text.Wrap
            color: Theme.onSurfaceVariant
            text: "Calendar works on its own; your other apps can use this sign-in if you let them."
        }
        Row {
            visible: !root.again
            width: parent.width
            spacing: Look.space.md

            AccountFormField {
                width: (parent.width - Look.space.md) * 2 / 3
                label: root.nextcloud ? "Nextcloud address" : "CalDAV address"
                field: urlField
                problem: root.problemOf("url")
                showAll: root.showProblems
                Field {
                    id: urlField
                    width: parent.width
                    fill: Theme.surfaceContainerHighest
                    placeholder: root.nextcloud ? "https://cloud.example.net" : "https://dav.example.net/calendars/"
                }
            }
            AccountFormField {
                width: (parent.width - Look.space.md) / 3
                label: "Name"
                field: nameField
                problem: root.problemOf("name")
                showAll: root.showProblems
                Field {
                    id: nameField
                    width: parent.width
                    fill: Theme.surfaceContainerHighest
                    placeholder: root.nextcloud ? "nextcloud" : "work"
                }
            }
        }
        AccountUserPass {
            id: login
            visible: !root.nextcloud
            width: parent.width
            userShown: !root.again
            fillUrl: root.again?.url || urlField.text.trim()
            fillApp: "Calendar"
        }
        AccountShareBox {
            id: shareBox
            visible: root.nextcloud && !root.again && root.shared === null
            width: parent.width
        }
        AccountTestRow {
            add: root
            width: parent.width
            rowShown: !root.again && root.step === 2
            line: CalendarAccounts.checkLine(root.check, root.kind)
        }
    }

    // 3 · Nextcloud's sign-in in the browser.
    Column {
        visible: root.step === 3
        width: parent.width
        spacing: Look.space.md

        Label {
            visible: !root.busy
            width: parent.width
            role: "body"
            wrapMode: Text.Wrap
            color: Theme.onSurfaceVariant
            text: root.again?.shared ? "Your browser opens Nextcloud's sign-in. Log in there and allow access: this signs your Nextcloud account in again, for every app that uses it." : "Your browser opens Nextcloud's sign-in. Log in there and allow access: Nextcloud makes an app password for Spectra, which goes to your keyring."
        }
        AccountWait {
            visible: root.signin?.step === "browser"
            width: parent.width
            text: "Finish signing in in your browser and allow access. Waiting (20 min at most)…"
        }
    }
}

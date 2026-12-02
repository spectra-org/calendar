pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/calendar"
import "../../accounts"
import "../.."
import ".."

// The calendar window's accounts page: the accounts on the left, the selected
// one's detail or the add / sign-in steps on the right.
AccountsPage {
    id: root

    provider: CalendarAccounts
    addHint: "Nextcloud, CalDAV"
    backSize: "md"
    listWidth: CalendarLook.accountList
    narrowAt: CalendarLook.accountsNarrow

    detail: Component {
        CalendarAccountDetail {
            account: root.account
            onSignInAgain: root.again = root.account?.name ?? ""
        }
    }
    add: Component {
        CalendarAccountAdd {
            again: root.again !== "" ? CalendarAccounts.find(root.again) : null
            onFinished: name => root.finished(name)
            onCancelled: root.cancelled()
        }
    }
}

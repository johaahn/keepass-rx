import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Item {
    id: change
    visible: false

    property string entryUuid
    property string prompt
    property string actionText
    property var page
    property var returnPage: null
    property var savingPage: null
    property bool requested: false
    property bool codeRejected: false
    property bool codeFallback: false

    signal submitted(string credential)

    function beginSave(pageShown) {
        savingPage = pageShown;
        if (keepassrx.saveAuthMethod === "system") {
            submit("");
        } else {
            askForCode(false, false);
        }
    }

    function askForCode(rejected, fallback) {
        if (pageStack.busy) {
            codeRejected = rejected;
            codeFallback = fallback;
            codeTimer.restart();
            return;
        }
        var dialog = pageStack.push(Qt.resolvedUrl("../pages/SaveCodeDialog.qml"), {
            rejected: rejected,
            fallback: fallback,
            actionText: actionText,
            prompt: prompt
        });
        dialog.accepted.connect(function () {
            submit(dialog.password);
        });
        dialog.rejected.connect(function () {
            leave("back");
        });
    }

    function submit(credential) {
        requested = true;
        submitted(credential);
    }

    function leave(outcome) {
        requested = false;
        if (savingPage) {
            savingPage.finish(outcome);
        }
    }

    function finish(changedUuid) {
        if (requested && changedUuid === entryUuid) {
            leave("saved");
        }
    }

    function askAgain(rejected, fallback) {
        if (requested) {
            requested = false;
            askForCode(rejected, fallback);
        }
    }

    Timer {
        id: codeTimer
        interval: 50
        onTriggered: change.askForCode(change.codeRejected, change.codeFallback)
    }

    Connections {
        target: keepassrx

        onEntrySaveAuthRejected: change.askAgain(true, false)
        onEntrySavePasswordRejected: change.askAgain(true, false)
        onEntrySaveCodeRequired: change.askAgain(false, true)

        onEntrySaveFailed: {
            if (!change.requested) {
                return;
            }
            change.leave("back");
            Notices.show(conflict
                ? Tr.tr("The database file changed on disk. Close and reopen the database, then try again.")
                : message, Notice.Long);
        }
    }
}

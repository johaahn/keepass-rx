import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3
import keepassrx 1.0

Item {
    id: change
    visible: false
    property string entryUuid
    property string entryTitle
    property string codeTitle
    property string prompt
    property string actionText
    property string failureTitle
    property bool requested: false

    signal submitted(string code)
    signal finished()

    function start() {
        if (keepassrx.saveAuthMethod === "shortCode") {
            askForCode(false, 0);
        } else {
            submit("");
        }
    }

    function askForCode(rejected, triesLeft) {
        PopupUtils.open(codeDialog, change, {
            rejected: rejected,
            triesLeft: triesLeft
        });
    }

    function submit(code) {
        requested = true;
        submitted(code);
    }

    function finish(changedUuid) {
        if (requested && changedUuid === entryUuid) {
            requested = false;
            finished();
        }
    }

    Connections {
        target: keepassrx

        function onEntrySaveAuthRejected(left) {
            if (!change.requested) {
                return;
            }
            change.requested = false;
            if (left > 0) {
                change.askForCode(true, left);
            }
        }

        function onEntrySaveFailed(message, conflict) {
            if (!change.requested) {
                return;
            }
            change.requested = false;
            PopupUtils.open(failureDialog, change, {
                message: message,
                conflict: conflict
            });
        }
    }

    Component {
        id: codeDialog

        SaveCodeDialog {
            title: change.codeTitle
            prompt: change.prompt
            actionText: change.actionText
            onConfirmed: change.submit(code)
        }
    }

    Component {
        id: failureDialog

        SaveFailureDialog {
            title: change.failureTitle
        }
    }
}

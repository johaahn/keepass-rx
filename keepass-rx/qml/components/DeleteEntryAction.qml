import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3
import keepassrx 1.0

EntryChange {
    id: deletion
    property bool permanent: false
    property bool isGroup: false
    property bool groupDeletesPermanently: false

    codeTitle: i18n.tr("Unlock to Delete")
    prompt: i18n.tr("Enter your passcode to delete %1.").arg(entryTitle)
    actionText: i18n.tr("Delete")
    failureTitle: isGroup ? i18n.tr("Could Not Delete Group") : i18n.tr("Could Not Delete Entry")
    onSubmitted: {
        if (isGroup) {
            keepassrx.deleteGroup(entryUuid, permanent, code);
        } else {
            keepassrx.deleteEntry(entryUuid, permanent, code);
        }
    }

    function ask() {
        permanent = isGroup ? groupDeletesPermanently : deletedEntry.deletesPermanently();
        PopupUtils.open(confirmDialog, deletion);
    }

    RxUiEntry {
        id: deletedEntry
        entryUuid: deletion.entryUuid
        app: AppState
    }

    Connections {
        target: keepassrx

        function onEntryDeleted(deletedUuid) {
            deletion.finish(deletedUuid);
        }

        function onGroupDeleted(deletedUuid) {
            deletion.finish(deletedUuid);
        }
    }

    Component {
        id: confirmDialog

        Dialog {
            id: confirmDialogue
            title: deletion.isGroup ? i18n.tr("Delete Group?") : i18n.tr("Delete Entry?")
            text: deletion.isGroup
                ? (deletion.permanent
                    ? i18n.tr("%1 and everything in it will be deleted permanently. This cannot be undone.").arg(deletion.entryTitle)
                    : i18n.tr("%1 and everything in it will be moved to the recycle bin.").arg(deletion.entryTitle))
                : (deletion.permanent
                    ? i18n.tr("%1 will be deleted permanently. This cannot be undone.").arg(deletion.entryTitle)
                    : i18n.tr("%1 will be moved to the recycle bin.").arg(deletion.entryTitle))

            Button {
                text: i18n.tr("Delete")
                color: theme.palette.normal.negative
                onClicked: {
                    PopupUtils.close(confirmDialogue);
                    deletion.start();
                }
            }

            Button {
                text: i18n.tr("Cancel")
                onClicked: PopupUtils.close(confirmDialogue)
            }
        }
    }
}

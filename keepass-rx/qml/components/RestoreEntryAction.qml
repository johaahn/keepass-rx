import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3
import keepassrx 1.0

EntryChange {
    id: restoration
    property var savingDialog: null
    property bool isGroup: false

    codeTitle: i18n.tr("Unlock to Restore")
    prompt: i18n.tr("Enter your passcode to restore %1.").arg(entryTitle)
    actionText: i18n.tr("Restore")
    failureTitle: isGroup ? i18n.tr("Could Not Restore Group") : i18n.tr("Could Not Restore Entry")
    onSubmitted: {
        if (isGroup) {
            keepassrx.restoreGroup(entryUuid, code);
        } else {
            keepassrx.restoreEntry(entryUuid, code);
        }
    }

    function closeSavingDialog() {
        if (savingDialog) {
            PopupUtils.close(savingDialog);
            savingDialog = null;
        }
    }

    Component.onDestruction: closeSavingDialog()

    Connections {
        target: keepassrx

        function onSavingChanged() {
            if (!keepassrx.saving) {
                restoration.closeSavingDialog();
            } else if (restoration.requested && !restoration.savingDialog) {
                restoration.savingDialog = PopupUtils.open(savingDialogComponent, restoration);
            }
        }

        function onEntryRestored(restoredUuid) {
            restoration.finish(restoredUuid);
        }

        function onGroupSaved(savedUuid) {
            if (restoration.isGroup) {
                restoration.finish(savedUuid);
            }
        }
    }

    Component {
        id: savingDialogComponent

        SavingDialog {}
    }
}

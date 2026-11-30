import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Page {
    id: page
    property string entryTitle
    property bool entryChanged: false
    property int kind: RxStagedKindEnum.update
    property string error
    property bool busy: false

    backNavigation: false

    function fieldLabel(name, custom) {
        if (custom) return name;
        if (name === "title") return Tr.tr("Title");
        if (name === "username") return Tr.tr("Username");
        if (name === "password") return Tr.tr("Password");
        if (name === "url") return Tr.tr("URL");
        if (name === "urls") return Tr.tr("URLs");
        if (name === "tags") return Tr.tr("Tags");
        if (name === "expiry") return Tr.tr("Expiry");
        if (name === "otp") return Tr.tr("Two-Factor Code");
        if (name === "icon") return Tr.tr("Icon");
        if (name.indexOf("attachment:") === 0) return Tr.tr("Attachment %1").arg(name.substring(11));
        return Tr.tr("Notes");
    }

    function kindLabel(kind) {
        if (kind === "added") return Tr.tr("Added");
        if (kind === "deleted") return Tr.tr("Deleted");
        return Tr.tr("Modified");
    }

    function offerTitle() {
        if (page.error) return Tr.tr("Keep Unsaved Changes?");
        switch (page.kind) {
        case RxStagedKindEnum.delete:
        case RxStagedKindEnum.deletePermanently: return Tr.tr("Apply Unsaved Delete?");
        case RxStagedKindEnum.restore: return Tr.tr("Apply Unsaved Restore?");
        default: return Tr.tr("Apply Unsaved Changes?");
        }
    }

    function offerText() {
        if (page.error) {
            return Tr.tr("Your unsaved changes could not be read: %1. Do you want to keep them and try again later, or discard them?").arg(page.error);
        }
        switch (page.kind) {
        case RxStagedKindEnum.delete: return Tr.tr("KeePassRX closed before %1 was moved to the recycle bin. Do you want to apply the delete, or discard it?").arg(page.entryTitle);
        case RxStagedKindEnum.deletePermanently: return Tr.tr("KeePassRX closed before %1 was deleted permanently. Do you want to apply the delete, or discard it? Applying cannot be undone.").arg(page.entryTitle);
        case RxStagedKindEnum.restore: return Tr.tr("KeePassRX closed before %1 was restored from the recycle bin. Do you want to apply the restore, or discard it?").arg(page.entryTitle);
        default: return Tr.tr("KeePassRX closed before your changes to %1 were saved. Do you want to apply them, or discard them?").arg(page.entryTitle);
        }
    }

    function changedText() {
        return page.kind === RxStagedKindEnum.update
            ? Tr.tr("This entry was also changed somewhere else after your edit. Applying replaces those changes, and the replaced values stay in the entry history.")
            : Tr.tr("This entry was also changed somewhere else.");
    }

    function resolve(choice) {
        busy = true;
        keepassrx.resolveStagedEdit(choice);
    }

    Connections {
        target: keepassrx
        onStagedEditFailed: page.busy = false
    }

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: parent.width
            spacing: Theme.paddingLarge

            PageHeader {
                title: page.offerTitle()
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                text: page.offerText()
            }

            Column {
                width: parent.width
                visible: !page.error

                Repeater {
                    model: keepassrx.stagedChanges

                    DetailItem {
                        label: page.fieldLabel(model.name, model.custom)
                        value: page.kindLabel(model.kind)
                    }
                }
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                visible: page.entryChanged
                wrapMode: Text.Wrap
                color: Theme.errorColor
                text: page.changedText()
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                enabled: !page.busy
                text: page.error ? Tr.tr("Keep") : Tr.tr("Apply")
                onClicked: page.resolve(page.error ? "keep" : "apply")
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                enabled: !page.busy
                text: Tr.tr("Discard")
                onClicked: page.resolve("discard")
            }

            BusyIndicator {
                anchors.horizontalCenter: parent.horizontalCenter
                size: BusyIndicatorSize.Medium
                running: page.busy
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                horizontalAlignment: Text.AlignHCenter
                visible: keepassrx.saving
                color: Theme.secondaryHighlightColor
                text: Tr.tr("Saving... Do not close the app.")
            }
        }
    }
}

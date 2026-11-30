import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

import "../components"

Dialog {
    id: deleteDialog
    allowedOrientations: defaultAllowedOrientations
    acceptDestination: Qt.resolvedUrl("SavingPage.qml")
    acceptDestinationProperties: { "editor": deletion }

    property alias entryUuid: deletion.entryUuid
    property alias returnPage: deletion.returnPage
    property string entryTitle
    property bool permanent: false
    property bool isGroup: false

    EntryChange {
        id: deletion
        page: deleteDialog
        actionText: Tr.tr("Delete")
        prompt: Tr.tr("Enter your password to delete %1.").arg(deleteDialog.entryTitle)
        onSubmitted: {
            if (deleteDialog.isGroup) {
                keepassrx.deleteGroup(entryUuid, deleteDialog.permanent, credential);
            } else {
                keepassrx.deleteEntry(entryUuid, deleteDialog.permanent, credential);
            }
        }
    }

    Connections {
        target: keepassrx
        onEntryDeleted: deletion.finish(entryUuid)
        onGroupDeleted: deletion.finish(groupUuid)
    }

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: parent.width

            DialogHeader {
                title: deleteDialog.isGroup ? Tr.tr("Delete Group?") : Tr.tr("Delete Entry?")
                acceptText: Tr.tr("Delete")
                cancelText: Tr.tr("Cancel")
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                text: deleteDialog.isGroup
                    ? (deleteDialog.permanent
                        ? Tr.tr("%1 and everything in it will be deleted permanently. This cannot be undone.").arg(deleteDialog.entryTitle)
                        : Tr.tr("%1 and everything in it will be moved to the recycle bin.").arg(deleteDialog.entryTitle))
                    : (deleteDialog.permanent
                        ? Tr.tr("%1 will be deleted permanently. This cannot be undone.").arg(deleteDialog.entryTitle)
                        : Tr.tr("%1 will be moved to the recycle bin.").arg(deleteDialog.entryTitle))
            }
        }
    }

    SavingOverlay {
        anchors.fill: parent
    }
}

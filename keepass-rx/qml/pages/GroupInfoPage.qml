import QtQuick 2.12
import Lomiri.Components 1.3
import keepassrx 1.0

import "../components"

Page {
    id: groupInfoPage
    property string groupUuid
    property var group: null
    readonly property string groupName: group ? group.name : ""
    readonly property string groupNotes: group ? group.notes : ""

    function copyToClipboard(fieldName, fieldValue) {
        Clipboard.push(fieldValue);
        toast.show(i18n.tr('%1 copied to clipboard').arg(fieldName));
    }

    Component.onCompleted: keepassrx.getGroup(groupUuid)

    Connections {
        target: keepassrx

        function onGroupReceived(received) {
            if (received.uuid === groupInfoPage.groupUuid) {
                groupInfoPage.group = received;
            }
        }

        function onGroupSaved(savedUuid) {
            if (savedUuid === groupInfoPage.groupUuid) {
                keepassrx.getGroup(groupInfoPage.groupUuid);
            }
        }

        function onGroupDeleted(deletedUuid) {
            if (deletedUuid === groupInfoPage.groupUuid) {
                pageStack.removePages(groupInfoPage);
            }
        }
    }

    DeleteEntryAction {
        id: deletion
        isGroup: true
        groupDeletesPermanently: groupInfoPage.group !== null && groupInfoPage.group.deletesPermanently
        entryUuid: groupInfoPage.groupUuid
        entryTitle: groupInfoPage.groupName
        onFinished: pageStack.removePages(groupInfoPage)
    }

    RestoreEntryAction {
        id: restoration
        isGroup: true
        entryUuid: groupInfoPage.groupUuid
        entryTitle: groupInfoPage.groupName
    }

    header: PageHeader {
        title: groupInfoPage.groupName
        contents: HeaderTitle {
            title: groupInfoPage.groupName
            subtitle: i18n.tr("Group")
            iconSource: groupInfoPage.group
                ? root.iconSource(groupInfoPage.group.iconPath, groupInfoPage.group.iconBuiltin)
                : ""
        }

        leadingActionBar.actions: [
            Action {
                name: "Back"
                text: i18n.tr("Back")
                iconName: "previous"
                onTriggered: pageStack.removePages(groupInfoPage)
            }
        ]

        trailingActionBar.actions: [
            Action {
                name: "Edit"
                text: i18n.tr("Edit")
                iconName: "edit"
                visible: keepassrx.canEdit && groupInfoPage.group !== null
                    && !groupInfoPage.group.inRecycleBin
                enabled: groupInfoPage.group !== null && !keepassrx.saving
                onTriggered: pageStack.addPageToNextColumn(
                    groupInfoPage,
                    Qt.resolvedUrl("EditGroupPage.qml"),
                    { groupUuid: groupInfoPage.groupUuid }
                )
            },
            Action {
                name: "Move"
                text: i18n.tr("Move")
                iconName: "retweet"
                visible: keepassrx.canEdit && groupInfoPage.group !== null
                    && !groupInfoPage.group.isRoot && !groupInfoPage.group.inRecycleBin
                enabled: !keepassrx.saving
                onTriggered: pageStack.addPageToNextColumn(
                    groupInfoPage,
                    Qt.resolvedUrl("MoveToGroupPage.qml"),
                    { itemUuid: groupInfoPage.groupUuid, itemTitle: groupInfoPage.groupName, isGroup: true }
                )
            },
            Action {
                name: "Restore"
                text: i18n.tr("Restore")
                iconName: "undo"
                visible: keepassrx.canEdit && groupInfoPage.group !== null
                    && groupInfoPage.group.inRecycleBin && !groupInfoPage.group.isRecycleBin
                enabled: !keepassrx.saving
                onTriggered: restoration.start()
            },
            Action {
                id: deleteAction
                name: "Delete"
                text: i18n.tr("Delete")
                iconName: "delete"
                visible: keepassrx.canEdit && groupInfoPage.group !== null
                    && groupInfoPage.group.inRecycleBin && !groupInfoPage.group.holdsRecycleBin
                enabled: !keepassrx.saving
                onTriggered: deletion.ask()
            }
        ]
        trailingActionBar.delegate: HeaderActionButton {
            negative: modelData === deleteAction
        }
    }

    Flickable {
        anchors.top: groupInfoPage.header.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        contentHeight: infoColumn.height + units.gu(4)
        clip: true

        Column {
            id: infoColumn
            x: units.gu(2)
            y: units.gu(2)
            width: parent.width - units.gu(4)
            spacing: units.gu(1)

            ConfigurationGroup {
                title: i18n.tr("Main")

                DetailField {
                    title: i18n.tr("Name")
                    subtitle: groupInfoPage.groupName
                    onCopyClicked: groupInfoPage.copyToClipboard(title, subtitle)
                }
            }

            ConfigurationGroup {
                title: i18n.tr("Notes")
                visible: groupInfoPage.groupNotes.length > 0

                Label {
                    x: units.gu(2)
                    width: parent.width - units.gu(4)
                    text: groupInfoPage.groupNotes
                    wrapMode: Text.Wrap
                }
            }
        }
    }
}

import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

import "../components"

Page {
    id: groupPage
    allowedOrientations: defaultAllowedOrientations

    property string groupUuid
    property var entriesPage
    property var group: null
    readonly property string groupName: group ? group.name : ""
    readonly property string groupNotes: group ? group.notes : ""

    Component.onCompleted: keepassrx.getGroup(groupUuid)

    EntryChange {
        id: restoration
        page: groupPage
        entryUuid: groupPage.groupUuid
        actionText: Tr.tr("Restore")
        prompt: Tr.tr("Enter your password to restore %1.").arg(groupPage.groupName)
        onSubmitted: keepassrx.restoreGroup(entryUuid, credential)
    }

    Connections {
        target: keepassrx

        onGroupReceived: {
            if (group.uuid === groupPage.groupUuid) {
                groupPage.group = group;
            }
        }

        onGroupSaved: {
            if (groupUuid === groupPage.groupUuid) {
                restoration.finish(groupUuid);
                keepassrx.getGroup(groupPage.groupUuid);
            }
        }
    }

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: content.height

        VerticalScrollDecorator {}

        PullDownMenu {
            visible: keepassrx.canEdit && groupPage.group !== null
            MenuItem {
                text: Tr.tr("Delete")
                visible: groupPage.group !== null && !groupPage.group.isRoot
                    && !groupPage.group.holdsRecycleBin
                onClicked: pageStack.push(Qt.resolvedUrl("DeleteEntryDialog.qml"), {
                    entryUuid: groupPage.groupUuid,
                    entryTitle: groupPage.groupName,
                    permanent: groupPage.group.deletesPermanently,
                    isGroup: true,
                    returnPage: pageStack.previousPage(groupPage.entriesPage)
                })
            }
            MenuItem {
                text: Tr.tr("Restore")
                visible: groupPage.group !== null && groupPage.group.inRecycleBin
                    && !groupPage.group.isRecycleBin
                onClicked: {
                    restoration.returnPage = groupPage;
                    pageStack.push(Qt.resolvedUrl("SavingPage.qml"), { editor: restoration });
                }
            }
            MenuItem {
                text: Tr.tr("Move")
                visible: groupPage.group !== null && !groupPage.group.isRoot
                    && !groupPage.group.inRecycleBin
                onClicked: pageStack.push(Qt.resolvedUrl("MoveToGroupPage.qml"), {
                    itemUuid: groupPage.groupUuid,
                    itemTitle: groupPage.groupName,
                    isGroup: true,
                    returnPage: groupPage
                })
            }
            MenuItem {
                text: Tr.tr("Edit")
                visible: groupPage.group !== null && !groupPage.group.inRecycleBin
                onClicked: pageStack.push(Qt.resolvedUrl("EditGroupPage.qml"), {
                    groupUuid: groupPage.groupUuid,
                    returnPage: groupPage
                })
            }
        }

        Column {
            id: content
            width: parent.width

            PageHeader {
                id: pageHeader
                title: groupPage.groupName
                description: Tr.tr("Group")
                leftMargin: headerIcon.titleMargin

                HeaderIcon {
                    id: headerIcon
                    header: pageHeader
                    source: groupPage.group
                        ? applicationWindow.iconSource(groupPage.group.iconPath, groupPage.group.iconBuiltin)
                        : ""
                }
            }

            DetailField {
                label: Tr.tr("Name")
                value: groupPage.groupName
                onCopy: Clipboard.text = groupPage.groupName
            }

            SectionHeader {
                text: Tr.tr("Notes")
                visible: groupPage.groupNotes.length > 0
            }

            DetailField {
                visible: groupPage.groupNotes.length > 0
                label: Tr.tr("Notes")
                value: groupPage.groupNotes
                onCopy: Clipboard.text = groupPage.groupNotes
            }
        }
    }
}

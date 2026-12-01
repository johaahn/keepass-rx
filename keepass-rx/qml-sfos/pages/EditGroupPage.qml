import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

import "../components"

Dialog {
    id: editPage
    allowedOrientations: defaultAllowedOrientations
    acceptDestination: Qt.resolvedUrl("SavingPage.qml")
    acceptDestinationProperties: { "editor": change }

    canAccept: group !== null && nameText.trim().length > 0

    property alias groupUuid: change.entryUuid
    property alias returnPage: change.returnPage
    property string parentUuid: ""
    readonly property bool isNew: parentUuid.length > 0
    property var group: null
    property string nameText: ""
    property string notesText: ""
    property var icon: ({ kind: "builtin", id: "48", path: "" })
    property bool iconEdited: false

    function iconSource(choice) {
        return choice && applicationWindow.iconSource(choice.path, choice.kind === "builtin")
            || Qt.resolvedUrl("../../assets/placeholder.png");
    }

    function collectValues() {
        var values = { name: nameText, notes: notesText };
        if (isNew) {
            values.newIn = parentUuid;
        }
        if (iconEdited || isNew) {
            values.icon = icon;
        }
        return values;
    }

    Component.onCompleted: {
        if (isNew) {
            keepassrx.getNewGroup(groupUuid, parentUuid);
        } else {
            keepassrx.getGroup(groupUuid);
        }
    }

    EntryChange {
        id: change
        page: editPage
        actionText: Tr.tr("Save")
        prompt: Tr.tr("Enter your password to save %1.").arg(editPage.nameText)
        onSubmitted: keepassrx.saveGroup(entryUuid, editPage.collectValues(), credential)
    }

    Connections {
        target: keepassrx

        onGroupReceived: {
            if (editPage.group === null && group.uuid === editPage.groupUuid) {
                editPage.nameText = group.name;
                editPage.notesText = group.notes;
                editPage.icon = group.icon;
                editPage.group = group;
            }
        }

        onGroupSaved: change.finish(groupUuid)
    }

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        VerticalScrollDecorator {}

        PullDownMenu {
            visible: !editPage.isNew && editPage.group !== null && !editPage.group.isRoot
                && !editPage.group.inRecycleBin

            MenuItem {
                text: Tr.tr("Move")
                onClicked: pageStack.push(Qt.resolvedUrl("MoveToGroupPage.qml"), {
                    itemUuid: editPage.groupUuid,
                    itemTitle: editPage.group.name,
                    isGroup: true,
                    returnPage: editPage
                })
            }
        }

        Column {
            id: column
            width: parent.width

            DialogHeader {
                title: editPage.isNew ? Tr.tr("New Group") : Tr.tr("Edit Group")
                acceptText: Tr.tr("Save")
                cancelText: Tr.tr("Cancel")
            }

            EditSummaryItem {
                width: parent.width
                visible: editPage.group !== null
                label: Tr.tr("Icon")
                value: Tr.tr("Choose a built-in icon or import an image")
                iconSource: editPage.iconSource(editPage.icon)
                onClicked: pageStack.push(Qt.resolvedUrl("EditIconPage.qml"), { editor: editPage })
            }

            TextField {
                width: parent.width
                visible: editPage.group !== null
                label: Tr.tr("Name")
                placeholderText: Tr.tr("Name")
                text: editPage.nameText
                onTextChanged: editPage.nameText = text
                EnterKey.iconSource: "image://theme/icon-m-enter-close"
                EnterKey.onClicked: focus = false
            }

            NotesSummaryItem {
                width: parent.width
                visible: editPage.group !== null
                notesText: editPage.notesText
                modified: editPage.group !== null && editPage.notesText !== editPage.group.notes
                onClicked: pageStack.push(Qt.resolvedUrl("EditNotesPage.qml"), { editor: editPage })
            }
        }
    }

    SavingOverlay {
        anchors.fill: parent
    }
}

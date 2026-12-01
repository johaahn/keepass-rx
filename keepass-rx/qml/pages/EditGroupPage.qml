import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3
import keepassrx 1.0

import "../components"

Page {
    id: editGroupPage
    property string groupUuid
    property string parentUuid: ""
    readonly property bool isNew: parentUuid !== ""
    property var group: null
    property string nameText: ""
    property string notesText: ""
    readonly property string savedNotes: group ? group.notes : ""
    property var icon: ({ kind: "builtin", id: "48", path: "" })
    property bool iconEdited: false
    property var savingDialog: null

    function openPage(name) {
        pageStack.addPageToNextColumn(editGroupPage, Qt.resolvedUrl(name), { editor: editGroupPage });
    }

    function iconSource(choice) {
        return choice && root.iconSource(choice.path, choice.kind === "builtin")
            || Qt.resolvedUrl("../../assets/placeholder.png");
    }

    function collectValues() {
        const values = { name: nameText, notes: notesText };
        if (isNew) {
            values.newIn = parentUuid;
        }
        if (iconEdited || isNew) {
            values.icon = icon;
        }
        return values;
    }

    function closeSavingDialog() {
        if (savingDialog) {
            PopupUtils.close(savingDialog);
            savingDialog = null;
        }
    }

    Component.onCompleted: {
        if (isNew) {
            keepassrx.getNewGroup(groupUuid, parentUuid);
        } else {
            keepassrx.getGroup(groupUuid);
        }
    }
    Component.onDestruction: closeSavingDialog()

    header: PageHeader {
        title: isNew ? i18n.tr("New Group") : i18n.tr("Edit Group")

        leadingActionBar.actions: [
            Action {
                name: "Back"
                text: i18n.tr("Back")
                iconName: "previous"
                enabled: !keepassrx.saving
                onTriggered: pageStack.removePages(editGroupPage)
            }
        ]

        trailingActionBar.actions: [
            Action {
                name: "Save"
                text: i18n.tr("Save")
                iconName: "ok"
                enabled: group !== null && nameText.trim().length > 0 && !keepassrx.saving
                onTriggered: change.start()
            },
            Action {
                name: "Move"
                text: i18n.tr("Move")
                iconName: "retweet"
                visible: !isNew && group !== null && !group.isRoot && !group.inRecycleBin
                enabled: !keepassrx.saving
                onTriggered: pageStack.addPageToNextColumn(
                    editGroupPage,
                    Qt.resolvedUrl("MoveToGroupPage.qml"),
                    { itemUuid: groupUuid, itemTitle: deletion.entryTitle, isGroup: true }
                )
            },
            Action {
                id: deleteAction
                name: "Delete"
                text: i18n.tr("Delete")
                iconName: "delete"
                visible: !isNew && group !== null && !group.isRoot && !group.holdsRecycleBin
                enabled: !keepassrx.saving
                onTriggered: deletion.ask()
            }
        ]
        trailingActionBar.delegate: HeaderActionButton {
            negative: modelData === deleteAction
        }
    }

    Connections {
        target: keepassrx

        function onGroupReceived(received) {
            if (!group && received.uuid === groupUuid) {
                nameText = received.name;
                notesText = received.notes;
                icon = received.icon;
                group = received;
            }
        }

        function onSavingChanged() {
            if (!keepassrx.saving) {
                closeSavingDialog();
            } else if (change.requested && !savingDialog) {
                savingDialog = PopupUtils.open(savingDialogComponent, editGroupPage);
            }
        }

        function onGroupSaved(savedUuid) {
            change.finish(savedUuid);
        }
    }

    EntryChange {
        id: change
        entryUuid: editGroupPage.groupUuid
        entryTitle: editGroupPage.nameText
        codeTitle: i18n.tr("Unlock to Save")
        prompt: i18n.tr("Enter your passcode to save %1.").arg(entryTitle)
        actionText: i18n.tr("Save")
        failureTitle: i18n.tr("Could Not Save Group")
        onSubmitted: keepassrx.saveGroup(entryUuid, editGroupPage.collectValues(), code)
        onFinished: pageStack.removePages(editGroupPage)
    }

    DeleteEntryAction {
        id: deletion
        isGroup: true
        groupDeletesPermanently: group !== null && group.deletesPermanently
        entryUuid: editGroupPage.groupUuid
        entryTitle: group ? group.name : ""
        onFinished: pageStack.removePages(pageStack.primaryPage)
    }

    KeyboardFlickable {
        anchors.top: editGroupPage.header.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        contentWidth: width
        contentHeight: formColumn.height + units.gu(4)
        boundsMovement: Flickable.StopAtBounds
        clip: true

        Column {
            id: formColumn
            x: units.gu(2)
            y: units.gu(2)
            width: parent.width - units.gu(4)
            spacing: units.gu(1)
            visible: editGroupPage.group !== null

            EditIconRow {
                x: -formColumn.x
                width: formColumn.width + 2 * formColumn.x
                editor: editGroupPage
            }

            Label {
                text: i18n.tr("Name")
            }

            TextField {
                width: parent.width
                text: editGroupPage.nameText
                onTextChanged: editGroupPage.nameText = text
            }

            NotesListItem {
                x: -formColumn.x
                width: formColumn.width + 2 * formColumn.x
                notesText: editGroupPage.notesText
                modified: editGroupPage.notesText !== editGroupPage.savedNotes
                onClicked: editGroupPage.openPage("EditNotesPage.qml")
            }
        }
    }

    ActivityIndicator {
        anchors.centerIn: parent
        running: editGroupPage.group === null
    }

    Component {
        id: savingDialogComponent

        SavingDialog {}
    }
}

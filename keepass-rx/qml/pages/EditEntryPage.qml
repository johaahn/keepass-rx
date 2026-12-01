import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3
import keepassrx 1.0

import "../components"

Page {
    id: editEntryPage
    property string entryUuid
    property string groupUuid
    readonly property bool isNew: groupUuid !== ""
    property var entry: null
    property bool requested: false
    property bool saveRequested: false
    property bool draftSaved: false
    property bool cleared: false
    property string titleText: ""
    property string usernameText: ""
    property string passwordText: ""
    property string notesText: ""
    readonly property string savedNotes: entry && entry.notes || ""
    property int newFieldIndex: -1
    property var removedFields: []
    property var savingDialog: null

    function openSavingDialog() {
        if (!savingDialog) {
            savingDialog = PopupUtils.open(savingDialogComponent, editEntryPage);
        }
    }

    function closeSavingDialog() {
        if (savingDialog) {
            PopupUtils.close(savingDialog);
            savingDialog = null;
        }
    }

    function addField() {
        editableFieldsModel.append({
            originalName: "",
            fieldName: "",
            fieldValue: "",
            fieldProtected: false,
            valueShown: false,
            nameError: ""
        });
        newFieldIndex = editableFieldsModel.count - 1;
    }

    function showNewField() {
        const field = fieldsLoader.item ? fieldsLoader.item.rowAt(newFieldIndex) : null;
        if (!field) {
            return;
        }
        newFieldIndex = -1;
        const bottom = formFlickable.contentHeight - formFlickable.height;
        formFlickable.contentY = Math.max(0, Math.min(field.mapToItem(formColumn, 0, 0).y + formColumn.y, bottom));
        field.focusName();
    }

    function collectValues() {
        const customFields = [];
        for (let i = 0; i < editableFieldsModel.count; i++) {
            const field = editableFieldsModel.get(i);
            customFields.push({
                originalName: field.originalName,
                name: field.fieldName,
                value: field.fieldValue,
                protected: field.fieldProtected
            });
        }

        return extras.collect({
            title: titleText,
            username: usernameText,
            password: passwordText,
            notes: notesText,
            customFields: customFields,
            removedFields: removedFields
        });
    }

    function clearValues() {
        cleared = true;
        for (const loader of [mainLoader, extrasLoader, fieldsLoader]) {
            loader.source = "";
        }
        titleText = "";
        usernameText = "";
        passwordText = "";
        extras.clear();
        notesText = "";
        editableFieldsModel.clear();
        readOnlyFieldsModel.clear();
        removedFields = [];
        if (entry) {
            entry = { uuid: entryUuid };
        }
    }

    function showProblems(problems) {
        for (let i = 0; i < editableFieldsModel.count; i++) {
            editableFieldsModel.setProperty(i, "nameError", "");
        }

        const others = extras.showProblems(problems);
        let first = -1;
        for (const problem of problems.filter(problem => problem.part === "name")) {
            editableFieldsModel.setProperty(problem.index, "nameError", problem.message);
            if (first === -1 || problem.index < first) {
                first = problem.index;
            }
        }

        if (first !== -1) {
            scrollToRow(first);
        } else if (others) {
            formFlickable.contentY = Math.max(0, extrasLoader.y + formColumn.y - units.gu(2));
        }
    }

    function scrollToRow(index) {
        const row = fieldsLoader.item ? fieldsLoader.item.rowAt(index) : null;
        if (!row) {
            return;
        }

        const top = row.mapToItem(formColumn, 0, 0).y + formColumn.y - units.gu(2);
        const maxY = Math.max(0, formFlickable.contentHeight - formFlickable.height);
        formFlickable.contentY = Math.max(0, Math.min(top, maxY));
    }

    function save() {
        const problems = keepassrx.validateEntryEdit(collectValues());
        if (problems.length > 0) {
            showProblems(problems);
            return;
        }

        if (keepassrx.saveAuthMethod === "shortCode") {
            askForCode(false, 0);
        } else {
            submit("");
        }
    }

    function askForCode(rejected, triesLeft) {
        PopupUtils.open(codeDialog, editEntryPage, {
            rejected: rejected,
            triesLeft: triesLeft
        });
    }

    function saveDraft() {
        if (cleared || !entry) {
            return;
        }
        draftSaved = true;
        keepassrx.saveDraft(entryUuid, collectValues());
    }

    function submit(shortCode) {
        if (cleared || !entry) {
            return;
        }
        saveRequested = true;
        keepassrx.saveEntry(entryUuid, collectValues(), shortCode);
    }

    function removeField(index) {
        const original = editableFieldsModel.get(index).originalName;
        if (original !== "") {
            removedFields = removedFields.concat([original]);
        }
        editableFieldsModel.remove(index);
    }

    function load(received) {
        for (const field of received.customFields || []) {
            if (field.editable) {
                editableFieldsModel.append({
                    originalName: field.originalName ?? field.name,
                    fieldName: field.name,
                    fieldValue: field.value ?? "",
                    fieldProtected: field.protected,
                    valueShown: false,
                    nameError: ""
                });
            } else {
                readOnlyFieldsModel.append({
                    fieldName: field.name,
                    fieldValue: field.protected ? "••••••••••••" : field.value
                });
            }
        }
        removedFields = received.removedFields || [];
        titleText = received.title;
        usernameText = received.username;
        passwordText = received.password;
        notesText = received.notes;
        entry = received;
        mainLoader.setSource("../components/EntryEditMain.qml", {
            page: editEntryPage,
            editor: extras,
            sideMargin: formColumn.x
        });
    }

    Component.onCompleted: {
        root.entryEditor = editEntryPage;
    }

    onActiveChanged: {
        if (active && !requested) {
            requested = true;
            if (isNew) {
                keepassrx.getNewEntryForEdit(entryUuid, groupUuid);
            } else {
                keepassrx.getEntryForEdit(entryUuid);
            }
        }
    }

    Component.onDestruction: {
        if (root.entryEditor === editEntryPage) {
            root.entryEditor = null;
        }
        if (!draftSaved && entry) {
            keepassrx.discardDraft(entryUuid);
        }
    }

    header: PageHeader {
        title: isNew ? i18n.tr("New Entry") : i18n.tr("Edit Entry")

        leadingActionBar.actions: [
            Action {
                name: "Back"
                text: i18n.tr("Back")
                iconName: "previous"
                enabled: !keepassrx.saving
                onTriggered: pageStack.removePages(editEntryPage)
            }
        ]

        trailingActionBar.actions: [
            Action {
                name: "Save"
                text: i18n.tr("Save")
                iconName: "ok"
                enabled: entry !== null && !keepassrx.saving
                onTriggered: editEntryPage.save()
            },
            Action {
                name: "AddField"
                text: i18n.tr("Add Field")
                iconName: "add"
                enabled: entry !== null && !keepassrx.saving
                onTriggered: editEntryPage.addField()
            },
            Action {
                name: "Move"
                text: i18n.tr("Move")
                iconName: "retweet"
                visible: !isNew
                enabled: entry !== null && !keepassrx.saving
                onTriggered: pageStack.addPageToNextColumn(
                    editEntryPage,
                    Qt.resolvedUrl("MoveToGroupPage.qml"),
                    { itemUuid: entryUuid, itemTitle: deletion.entryTitle }
                )
            },
            Action {
                id: deleteAction
                name: "Delete"
                text: i18n.tr("Delete")
                iconName: "delete"
                visible: !isNew
                enabled: entry !== null && !keepassrx.saving
                onTriggered: deletion.ask()
            }
        ]
        trailingActionBar.delegate: HeaderActionButton {
            negative: modelData === deleteAction
        }
    }

    Connections {
        target: keepassrx

        function onEntryForEditReceived(received) {
            if (!entry && !cleared && received.uuid === entryUuid) {
                load(received);
            }
        }

        function onErrorReceived(error) {
            if (!entry) {
                pageStack.removePages(editEntryPage);
            }
        }

        function onSavingChanged() {
            if (!keepassrx.saving) {
                closeSavingDialog();
            } else if (saveRequested || deletion.requested) {
                openSavingDialog();
            }
        }

        function onEntrySaved(savedUuid) {
            closeSavingDialog();
            if (saveRequested && savedUuid === entryUuid) {
                saveRequested = false;
                pageStack.removePages(editEntryPage);
            }
        }

        function onEntryEditInvalid(problems) {
            closeSavingDialog();
            if (!saveRequested) {
                return;
            }

            saveRequested = false;
            showProblems(problems);
        }

        function onEntrySaveAuthRejected(left) {
            closeSavingDialog();
            if (!saveRequested) {
                return;
            }

            saveRequested = false;
            if (left > 0) {
                askForCode(true, left);
            }
        }

        function onEntrySaveFailed(message, conflict) {
            closeSavingDialog();
            if (!saveRequested) {
                return;
            }

            saveRequested = false;
            PopupUtils.open(failureDialog, editEntryPage, {
                message: message,
                conflict: conflict
            });
        }
    }

    DeleteEntryAction {
        id: deletion
        entryUuid: editEntryPage.entryUuid
        entryTitle: entry && entry.title || i18n.tr("Untitled Entry")
        onFinished: pageStack.removePages(pageStack.primaryPage)
    }

    EntryEditState {
        id: extras
        entry: editEntryPage.entry
        page: editEntryPage
    }

    ListModel {
        id: editableFieldsModel
    }

    ListModel {
        id: readOnlyFieldsModel
    }

    KeyboardFlickable {
        id: formFlickable
        anchors.top: editEntryPage.header.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        contentWidth: width
        contentHeight: formColumn.height + units.gu(4)
        boundsMovement: Flickable.StopAtBounds
        clip: true
        onContentHeightChanged: {
            if (newFieldIndex >= 0) {
                showNewField();
            }
        }

        Column {
            id: formColumn
            x: units.gu(2)
            y: units.gu(2)
            width: parent.width - units.gu(4)
            spacing: units.gu(1)

            Loader {
                id: mainLoader
                width: parent.width
                asynchronous: true
                onLoaded: extrasLoader.setSource("../components/EntryEditExtras.qml", {
                    editor: extras,
                    sideMargin: formColumn.x
                })
            }

            Loader {
                id: extrasLoader
                width: parent.width
                asynchronous: true
                onLoaded: fieldsLoader.setSource("../components/EntryEditFields.qml", {
                    page: editEntryPage,
                    editableFields: editableFieldsModel,
                    readOnlyFields: readOnlyFieldsModel,
                    sideMargin: formColumn.x
                })
            }

            Loader {
                id: fieldsLoader
                width: parent.width
                asynchronous: true
            }
        }
    }

    ActivityIndicator {
        anchors.centerIn: parent
        running: !cleared && mainLoader.status !== Loader.Ready
    }

    Component {
        id: savingDialogComponent

        SavingDialog {}
    }

    Component {
        id: codeDialog

        SaveCodeDialog {
            entryTitle: titleText || i18n.tr("Untitled Entry")
            onConfirmed: editEntryPage.submit(code)
        }
    }

    Component {
        id: failureDialog

        SaveFailureDialog {}
    }
}

import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

import "../components"

Dialog {
    id: editPage
    allowedOrientations: defaultAllowedOrientations
    acceptDestination: Qt.resolvedUrl("SavingPage.qml")
    acceptDestinationProperties: { "editor": editPage }

    canAccept: entry !== null && !cleared

    property string entryUuid
    property string groupUuid
    readonly property bool isNew: groupUuid.length > 0
    property var entry: null
    property var readOnlyFields: []
    property bool saveRequested: false
    property bool draftSaved: false
    property bool cleared: false
    property string titleText: ""
    property string usernameText: ""
    property string passwordText: ""
    property string notesText: ""
    property int pendingRow: -1
    property var savingPage: null
    property bool codeRejected: false
    property bool codeFallback: false
    readonly property bool notesModified: entry !== null && notesText !== entry.notes

    function load(received) {
        var fields = [];
        var customFields = received.customFields ? received.customFields : [];
        for (var i = 0; i < customFields.length; i++) {
            var f = customFields[i];
            if (f.editable) {
                fieldsModel.append({
                    originalName: f.originalName !== undefined ? f.originalName : f.name,
                    fieldName: f.name,
                    fieldValue: f.value ? f.value : "",
                    isProtected: f.protected === true,
                    nameError: ""
                });
            } else {
                fields.push(f);
            }
        }
        readOnlyFields = fields;
        var removed = received.removedFields ? received.removedFields : [];
        for (var j = 0; j < removed.length; j++) {
            removedModel.append({ fieldName: removed[j] });
        }
        titleText = received.title;
        usernameText = received.username;
        passwordText = received.password;
        notesText = received.notes;
        entry = received;
    }

    function collectValues() {
        var custom = [];
        for (var i = 0; i < fieldsModel.count; i++) {
            var f = fieldsModel.get(i);
            custom.push({
                originalName: f.originalName,
                name: f.fieldName,
                value: f.fieldValue,
                protected: f.isProtected
            });
        }
        var removed = [];
        for (var j = 0; j < removedModel.count; j++) {
            removed.push(removedModel.get(j).fieldName);
        }
        return extras.collect({
            title: titleText,
            username: usernameText,
            password: passwordText,
            notes: notesText,
            customFields: custom,
            removedFields: removed
        });
    }

    function clearValues() {
        cleared = true;
        titleText = "";
        usernameText = "";
        passwordText = "";
        extras.clear();
        notesText = "";
        fieldsModel.clear();
        removedModel.clear();
        readOnlyFields = [];
        if (entry) {
            entry = { uuid: entryUuid };
        }
    }

    function showProblems(problems) {
        for (var i = 0; i < fieldsModel.count; i++) {
            fieldsModel.setProperty(i, "nameError", "");
        }

        var others = extras.showProblems(problems);
        var first = -1;
        for (var j = 0; j < problems.length; j++) {
            if (problems[j].part !== "name") {
                continue;
            }
            fieldsModel.setProperty(problems[j].index, "nameError", problems[j].message);
            if (first === -1 || problems[j].index < first) {
                first = problems[j].index;
            }
        }

        if (first !== -1) {
            scrollToRow(first);
        } else if (others) {
            mainSection.expanded = true;
        }
    }

    function scrollToRow(index) {
        if (!customSection.expanded) {
            customSection.expanded = true;
            pendingRow = index;
            scrollTimer.restart();
            return;
        }
        var fields = customSection.content.item;
        var row = fields ? fields.rowAt(index) : null;
        if (!row) {
            return;
        }

        var top = row.mapToItem(column, 0, 0).y - Theme.paddingLarge;
        var maxY = Math.max(0, flick.contentHeight - flick.height);
        flick.contentY = Math.max(0, Math.min(top, maxY));
    }

    Timer {
        id: codeTimer
        interval: 50
        onTriggered: editPage.askForCode(editPage.codeRejected, editPage.codeFallback)
    }

    Timer {
        id: scrollTimer
        interval: 0
        onTriggered: {
            var index = editPage.pendingRow;
            editPage.pendingRow = -1;
            editPage.scrollToRow(index);
        }
    }

    function beginSave(page) {
        savingPage = page;
        var problems = keepassrx.validateEntryEdit(collectValues());
        if (problems.length > 0) {
            savingPage.finish("back");
            showProblems(problems);
            return;
        }

        if (keepassrx.saveAuthMethod === "system") {
            submit("");
        } else {
            askForCode(false);
        }
    }

    function askForCode(rejected, fallback) {
        if (pageStack.busy) {
            codeRejected = rejected;
            codeFallback = fallback === true;
            codeTimer.restart();
            return;
        }
        var dialog = pageStack.push(Qt.resolvedUrl("SaveCodeDialog.qml"), {
            rejected: rejected,
            fallback: fallback === true,
            entryTitle: titleText.length > 0 ? titleText : Tr.tr("Untitled Entry")
        });
        dialog.accepted.connect(function () {
            submit(dialog.password);
        });
        dialog.rejected.connect(function () {
            if (savingPage) {
                savingPage.finish("back");
            }
        });
    }

    function saveDraft() {
        if (cleared || !entry) {
            return;
        }
        draftSaved = true;
        keepassrx.saveDraft(entryUuid, collectValues());
    }

    function submit(credential) {
        if (cleared || !entry) {
            return;
        }
        saveRequested = true;
        keepassrx.saveEntry(entryUuid, collectValues(), credential);
    }

    Component.onCompleted: {
        applicationWindow.entryEditor = editPage;
        if (isNew) {
            keepassrx.getNewEntryForEdit(entryUuid, groupUuid);
        } else {
            keepassrx.getEntryForEdit(entryUuid);
        }
    }

    Component.onDestruction: {
        if (applicationWindow.entryEditor === editPage) {
            applicationWindow.entryEditor = null;
        }
        if (!draftSaved && entry) {
            keepassrx.discardDraft(entryUuid);
        }
    }

    EntryEditState {
        id: extras
        entry: editPage.entry
    }

    ListModel { id: fieldsModel }
    ListModel { id: removedModel }

    Connections {
        target: keepassrx

        onEntryForEditReceived: {
            if (!editPage.entry && !editPage.cleared && entry.uuid === editPage.entryUuid) {
                editPage.load(entry);
            }
        }

        onErrorReceived: {
            if (!editPage.entry) {
                pageStack.completeAnimation();
                pageStack.pop();
            }
        }

        onEntrySaved: {
            if (entryUuid !== editPage.entryUuid || !editPage.saveRequested) {
                return;
            }
            editPage.saveRequested = false;
            if (editPage.savingPage) {
                editPage.savingPage.finish("saved");
            } else if (editPage.status === PageStatus.Active) {
                pageStack.pop(pageStack.previousPage(editPage));
            }
        }

        onEntryEditInvalid: {
            editPage.saveRequested = false;
            if (editPage.savingPage) {
                editPage.savingPage.finish("back");
            }
            editPage.showProblems(problems);
        }

        onEntrySaveAuthRejected: {
            if (editPage.saveRequested) {
                editPage.saveRequested = false;
                editPage.askForCode(true);
            }
        }

        onEntrySavePasswordRejected: {
            if (editPage.saveRequested) {
                editPage.saveRequested = false;
                editPage.askForCode(true);
            }
        }

        onEntrySaveCodeRequired: {
            if (editPage.saveRequested) {
                editPage.saveRequested = false;
                editPage.askForCode(false, true);
            }
        }

        onEntrySaveFailed: {
            if (!editPage.saveRequested) {
                return;
            }
            editPage.saveRequested = false;
            if (editPage.savingPage) {
                editPage.savingPage.finish("back");
            }
            Notices.show(conflict
                ? Tr.tr("The database file changed on disk. Close and reopen the database, then edit again.")
                : message, Notice.Long);
        }
    }

    SilicaFlickable {
        id: flick
        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        VerticalScrollDecorator {}

        PullDownMenu {
            visible: !editPage.isNew

            MenuItem {
                text: Tr.tr("Move")
                enabled: editPage.entry !== null && !editPage.cleared
                onClicked: pageStack.push(Qt.resolvedUrl("MoveToGroupPage.qml"), {
                    itemUuid: editPage.entryUuid,
                    itemTitle: editPage.entry.title.length > 0 ? editPage.entry.title : Tr.tr("Untitled Entry"),
                    returnPage: editPage
                })
            }
        }

        Column {
            id: column
            width: parent.width

            DialogHeader {
                title: editPage.isNew ? Tr.tr("New Entry") : Tr.tr("Edit Entry")
                acceptText: Tr.tr("Save")
                cancelText: Tr.tr("Cancel")
            }

            ExpandingSection {
                id: mainSection
                title: Tr.tr("Main")
                visible: editPage.entry !== null
                expanded: editPage.entry !== null

                content.asynchronous: true
                content.sourceComponent: Column {
                    width: mainSection.width

                    EditSummaryItem {
                        width: parent.width
                        label: Tr.tr("Icon")
                        value: Tr.tr("Choose a built-in icon or import an image")
                        iconSource: extras.iconSource(extras.icon)
                        onClicked: pageStack.push(Qt.resolvedUrl("EditIconPage.qml"), { editor: extras })
                    }

                    TextField {
                        id: titleField
                        width: parent.width
                        label: Tr.tr("Title")
                        placeholderText: Tr.tr("Title")
                        text: editPage.titleText
                        onTextChanged: editPage.titleText = text
                        EnterKey.iconSource: "image://theme/icon-m-enter-next"
                        EnterKey.onClicked: usernameField.focus = true
                    }

                    TextField {
                        id: usernameField
                        width: parent.width
                        label: Tr.tr("Username")
                        placeholderText: Tr.tr("Username")
                        text: editPage.usernameText
                        onTextChanged: editPage.usernameText = text
                        inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                        EnterKey.iconSource: "image://theme/icon-m-enter-next"
                        EnterKey.onClicked: passwordField.focus = true
                    }

                    PasswordField {
                        id: passwordField
                        width: parent.width
                        label: Tr.tr("Password")
                        placeholderText: Tr.tr("Password")
                        text: editPage.passwordText
                        onTextChanged: editPage.passwordText = text
                        EnterKey.iconSource: "image://theme/icon-m-enter-close"
                        EnterKey.onClicked: focus = false
                    }

                    EntryEditTags {
                        width: parent.width
                        tagList: extras.tagList
                    }

                    EntryEditExpiry {
                        width: parent.width
                        editor: extras
                    }

                    EntryEditRows {
                        width: parent.width
                        editor: extras
                    }

                    NotesSummaryItem {
                        width: parent.width
                        notesText: editPage.notesText
                        modified: editPage.notesModified
                        onClicked: pageStack.push(Qt.resolvedUrl("EditNotesPage.qml"), { editor: editPage })
                    }
                }
            }

            ExpandingSection {
                id: customSection
                title: Tr.tr("Custom Fields")
                visible: mainSection.content.status === Loader.Ready

                content.sourceComponent: Column {
                    width: customSection.width

                    function rowAt(index) {
                        return fieldRepeater.itemAt(index);
                    }

                    Repeater {
                        id: fieldRepeater
                        model: fieldsModel

                        ListItem {
                            id: fieldItem
                            contentHeight: fieldColumn.height

                            function deleteField() {
                                var original = originalName;
                                var position = index;
                                fieldItem.remorseDelete(function () {
                                    if (original.length > 0) {
                                        removedModel.append({ fieldName: original });
                                    }
                                    fieldsModel.remove(position);
                                });
                            }

                            menu: ContextMenu {
                                MenuItem {
                                    text: Tr.tr("Delete Field")
                                    onClicked: fieldItem.deleteField()
                                }
                            }

                            Column {
                                id: fieldColumn
                                width: parent.width

                                SectionHeader {
                                    text: fieldName.length === 0
                                        ? Tr.tr("New Field")
                                        : originalName.length > 0 && originalName !== fieldName
                                            ? Tr.tr("%1 (renamed from %2)").arg(fieldName).arg(originalName)
                                            : fieldName
                                }

                                TextField {
                                    width: parent.width
                                    label: Tr.tr("Field Name")
                                    placeholderText: Tr.tr("Field Name")
                                    errorHighlight: nameError !== ""
                                    description: nameError
                                    Component.onCompleted: text = fieldName
                                    onTextChanged: {
                                        fieldsModel.setProperty(index, "fieldName", text);
                                        fieldsModel.setProperty(index, "nameError", "");
                                    }
                                }

                                Loader {
                                    width: parent.width
                                    sourceComponent: isProtected ? protectedValueField : plainValueField
                                }

                                Component {
                                    id: plainValueField
                                    TextField {
                                        width: parent.width
                                        label: Tr.tr("Field Value")
                                        placeholderText: Tr.tr("Field Value")
                                        inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
                                        Component.onCompleted: text = fieldValue
                                        onTextChanged: fieldsModel.setProperty(index, "fieldValue", text)
                                    }
                                }

                                Component {
                                    id: protectedValueField
                                    PasswordField {
                                        width: parent.width
                                        label: Tr.tr("Field Value")
                                        placeholderText: Tr.tr("Field Value")
                                        inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
                                        Component.onCompleted: text = fieldValue
                                        onTextChanged: fieldsModel.setProperty(index, "fieldValue", text)
                                    }
                                }

                                TextSwitch {
                                    width: parent.width
                                    text: Tr.tr("Protected")
                                    checked: isProtected
                                    onCheckedChanged: fieldsModel.setProperty(index, "isProtected", checked)
                                }
                            }
                        }
                    }

                    Button {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: Tr.tr("Add Field")
                        onClicked: fieldsModel.append({
                            originalName: "",
                            fieldName: "",
                            fieldValue: "",
                            isProtected: false,
                            nameError: ""
                        })
                    }
                }
            }

            SectionHeader {
                text: Tr.tr("Read-Only Fields")
                visible: editPage.readOnlyFields.length > 0
            }

            Repeater {
                model: editPage.readOnlyFields

                DetailItem {
                    label: modelData.name
                    value: modelData.protected ? "••••••" : modelData.value
                }
            }
        }
    }

    PageBusyIndicator {
        running: !editPage.cleared && mainSection.content.status !== Loader.Ready
    }

    SavingOverlay {
        anchors.fill: parent
    }
}

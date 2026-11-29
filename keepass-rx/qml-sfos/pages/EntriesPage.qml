/*
 * Copyright (C) 2025 projectmoon
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation; version 3.
 */
import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

import "../components"

Page {
    id: entriesPage
    allowedOrientations: defaultAllowedOrientations

    property string containerUuid: ""
    property string containerTitle: ""
    property bool isViewRoot: containerUuid.length === 0
    property string searchTerm: ""
    property bool loaded: false
    property string publicDatabaseName: ""

    function currentUuid() {
        return isViewRoot ? containerStack.containerUuid : containerUuid;
    }

    function viewLabel(mode) {
        switch (mode) {
        case "Templates": return Tr.tr("Special categories");
        case "Totp": return Tr.tr("2FA codes");
        case "Tags": return Tr.tr("Tags");
        case "SavedSearches": return Tr.tr("Saved searches");
        default: return Tr.tr("All entries");
        }
    }

    function databaseLabel() {
        return SettingsBridge.showAccents && publicDatabaseName.length > 0
            ? publicDatabaseName
            : "KeePassRX";
    }

    function headerTitle() {
        return isViewRoot ? databaseLabel() : containerTitle;
    }

    function sameEntries(entries) {
        if (entriesModel.count !== entries.length) {
            return false;
        }
        for (var i = 0; i < entries.length; i++) {
            if (entriesModel.get(i).entryUuid !== entries[i]) {
                return false;
            }
        }
        return true;
    }

    function loadEntries() {
        var uuid = currentUuid();
        if (uuid.length > 0) {
            keepassrx.getEntries(uuid, searchTerm);
        }
    }

    // The container stack is the navigation business logic. Only the view
    // root page drives it; child pages resolve their own container by the
    // uuid passed in when the group was tapped.
    RxUiContainerStack {
        id: containerStack
        app: AppState
        viewMode: keepassrx.viewMode
        onContainerChanged: {
            if (entriesPage.isViewRoot) {
                entriesPage.loadEntries();
            }
        }
    }

    Component.onCompleted: keepassrx.getMetadata()

    onStatusChanged: {
        if (status === PageStatus.Active && isViewRoot && !canNavigateForward) {
            pageStack.pushAttached(Qt.resolvedUrl("ViewModePage.qml"));
        }
        if (status === PageStatus.Activating) {
            loadEntries();
        }
        if (status === PageStatus.Active) {
            applicationWindow.coverEntryUuid = "";
            applicationWindow.coverEntryTitle = "";
            applicationWindow.coverEntryIcon = "";
            applicationWindow.coverGroupTitle = headerTitle();
            applicationWindow.coverHasUsername = false;
            applicationWindow.coverHasPassword = false;
            applicationWindow.coverHasTotp = false;
        }
    }

    Connections {
        target: keepassrx

        onMetadataReceived: {
            entriesPage.publicDatabaseName = metadata.publicName ? metadata.publicName : "";
        }

        onEntriesReceived: {
            if (entriesPage.status !== PageStatus.Active
                    && entriesPage.status !== PageStatus.Activating) {
                return;
            }
            if (entriesPage.sameEntries(entries)) {
                entriesPage.loaded = true;
                return;
            }
            entriesModel.clear();
            for (var i = 0; i < entries.length; i++) {
                entriesModel.append({ entryUuid: entries[i] });
            }
            entriesPage.loaded = true;
        }

        onSingleEntryReceived: {
            if (!entry) {
                return;
            }
            var draft = entry.uuid === applicationWindow.draftUuid;
            if (draft) {
                applicationWindow.draftUuid = "";
                pageStack.completeAnimation();
            } else if (entriesPage.status !== PageStatus.Active) {
                return;
            }
            pageStack.push(Qt.resolvedUrl("EntryDetailsPage.qml"), {
                openEditor: draft,
                entryUuid: entry.uuid ? entry.uuid : "",
                entryTitle: entry.title ? entry.title : "",
                entryUsername: entry.username ? entry.username : "",
                entryUrl: entry.url ? entry.url : "",
                entryAdditionalUrls: entry.additionalUrls ? entry.additionalUrls : [],
                entryNotes: entry.notes ? entry.notes : "",
                entryHasUsername: entry.hasUsername === true,
                entryHasPassword: entry.hasPassword === true,
                entryEntropy: entry.entropy !== undefined ? entry.entropy : null,
                entryHasUrl: entry.hasUrl === true,
                entryHasNotes: entry.hasNotes === true,
                entryHasTotp: entry.hasTotp === true,
                entryCustomFields: entry.customFields ? entry.customFields : null,
                entryIconUrl: entry.iconPath ? entry.iconPath : ""
            });
        }
    }

    ListModel {
        id: entriesModel
    }

    // The header rides above the list rather than living in it: as a ListView
    // header the SearchField loses focus every time the model reloads (once per
    // keystroke) and the keyboard closes. It is pinned to the spacer item the
    // list reserves for it, so it tracks the real content position instead of
    // assuming the content starts at contentY == 0 -- that assumption is what
    // let it drift into the middle of the list after a reload.
    Item {
        id: headerBox
        y: (entriesList.headerItem ? entriesList.headerItem.y : 0) - entriesList.contentY
        z: 1
        width: parent.width
        height: pageHeader.height + searchField.height

        PageHeader {
            id: pageHeader
            anchors { top: parent.top; left: parent.left }
            width: parent.width
            title: entriesPage.headerTitle()
            titleColor: Theme.highlightColor
            description: entriesPage.isViewRoot ? entriesPage.viewLabel(keepassrx.viewMode) : ""
        }

        SearchField {
            id: searchField
            anchors { top: pageHeader.bottom; left: parent.left }
            width: parent.width
            placeholderText: keepassrx.viewMode == 'All'
                ? (entriesPage.isViewRoot ? Tr.tr("Search all entries") : Tr.tr("Search all entries under this group"))
                : Tr.tr("Search entries in this group")
            inputMethodHints: Qt.ImhNoPredictiveText
            EnterKey.iconSource: "image://theme/icon-m-enter-close"
            EnterKey.onClicked: entriesList.focus = true
            onTextChanged: {
                entriesPage.searchTerm = text;
                entriesPage.loadEntries();
            }
        }
    }

    SilicaListView {
        id: entriesList
        anchors.fill: parent
        model: entriesModel

        header: Item {
            width: parent.width
            height: headerBox.height
        }

        PullDownMenu {
            MenuItem {
                text: Tr.tr("Lock Database")
                visible: applicationWindow.lockingAvailable
                onClicked: applicationWindow.lockDatabase()
            }
            MenuItem {
                text: Tr.tr("Close Database")
                onClicked: applicationWindow.closeDatabase()
            }
            MenuItem {
                text: Tr.tr("Settings")
                onClicked: pageStack.push(Qt.resolvedUrl("SettingsPage.qml"))
            }
        }

        ViewPlaceholder {
            y: 0 - entriesList.contentY
            enabled: entriesPage.loaded && entriesModel.count === 0
            text: Tr.tr("No entries")
        }

        delegate: EntryListItem {
            uuid: entryUuid
            onGroupActivated: pageStack.push(Qt.resolvedUrl("EntriesPage.qml"), {
                containerUuid: uuid,
                containerTitle: title
            })
            onEntryActivated: keepassrx.getSingleEntry(uuid)
        }

        VerticalScrollDecorator {}
    }
}

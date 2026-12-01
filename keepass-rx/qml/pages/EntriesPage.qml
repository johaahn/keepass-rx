import QtQuick 2.12
import QtQuick.Controls 2.12
import QtQuick.Layouts 1.3
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3
import Lomiri.Content 1.3
import keepassrx 1.0

import "../components"

Page {
    property bool searchMode: false
    property bool resetListView: false
    property bool listRefreshPending: false
    property bool containerInBin: false

    // These are set by metadata fetching
    property string publicDatabaseName

    property var colorWashout

    function lockDatabase() {
        root.saveDraft();
        keepassrx.closeDatabase();
        root.lockUI();
    }

    function closeDatabase() {
        root.saveDraft();
        keepassrx.invalidateMasterPassword();
        uiDatabase.clearKeyFile();
        keepassrx.closeDatabase();
        root.closeUI();
    }

    function headerTitle() {
        if (containerStack.containerName && !containerStack.isAtRoot || keepassrx.viewMode != 'All') {
            return containerStack.containerName;
        } else {
            return SettingsBridge.showAccents && publicDatabaseName ? publicDatabaseName : "KeePassRX";
        }
    }

    function headerBackgroundColor() {
        if (SettingsBridge.showAccents && colorWashout) {
            return colorWashout.backgroundColor;
        } else {
            return "transparent";
        }
    }

    function headerTextColor() {
        if (SettingsBridge.showAccents && colorWashout) {
            // textColorType is the color type for the header text itself.
            return colorWashout.textColorType === 'Light'
                ? LomiriColors.white
                : LomiriColors.jet;
        } else {
            return theme.palette.normal.foregroundText;
        }
    }

    RxUiContainerStack {
        id: containerStack
        app: AppState
        viewMode: keepassrx.viewMode

        onViewModeChanged: (mode) => {
            entriesListModel.clear();
            resetListView = true;
        }

        onContainerChanged: (newContainerId) => {
            containerInBin = false;
            if (keepassrx.viewMode == 'All') {
                keepassrx.getGroup(newContainerId);
            }
            searchMode = false;
	    searchField.text = '';
            entriesListModel.clear();
            getEntries(newContainerId);
        }

        Component.onCompleted: {
            SettingsBridge.showRecycleBinChanged.connect(containerStack.refresh);
        }
    }

    PageHeader {
        id: opsBar
        visible: searchMode
        Layout.fillWidth: true

        StyleHints {
            backgroundColor: headerBackgroundColor()
            foregroundColor: headerTextColor()
        }

        leadingActionBar.actions: [
	    Action {
                name: "Cancel Search"
                //TRANSLATORS: End the search operation.
                text: i18n.tr("Cancel Search")
                iconName: "back"
                onTriggered: {
                    searchMode = false;
                    searchField.text = '';
                }
            }
        ]

        contents: RowLayout {
            id: searchBar
            Layout.fillWidth: true
            width: parent.width
            height: parent.height
            TextField {
                width: parent.width
                Layout.fillWidth: true
                visible: searchMode
                id: searchField
                // TRANSLATORS: Placeholder text of the search box for searching for database entries. Container is a container/folder of password manager entries.
                placeholderText: keepassrx.viewMode == 'All'
                    ? (containerStack.isAtRoot ? i18n.tr("Search all entries") : i18n.tr("Search all entries under this group"))
                    : i18n.tr("Search entries in this group")
                inputMethodHints: Qt.ImhNoPredictiveText
                onTextChanged: {
                    getEntries(containerStack.containerUuid);
                }
            }
        }
    }

    PageHeader {
        id: regularHeader
        visible: !searchMode
        title: headerTitle()
        contents: Item {
            anchors.fill: parent

            HeaderTitle {
                anchors.rightMargin: newActionBar.visible ? newActionBar.width : 0
                title: regularHeader.title
                subtitle: containerStack.containerNotes
                iconSource: containerStack.isAtRoot ? "" : root.iconSource(containerStack.iconPath, containerStack.iconBuiltin)
                textColor: headerTextColor()
            }

            ActionBar {
                id: newActionBar
                anchors.top: parent.top
                anchors.right: parent.right
                height: parent.height
                visible: keepassrx.canEdit && keepassrx.viewMode == 'All' && !containerInBin
                numberOfSlots: 0
                delegate: regularHeader.trailingActionBar.delegate
                actions: [
                    Action {
                        name: "New Entry"
                        text: i18n.tr("New Entry")
                        iconName: "add"
                        enabled: !root.entryEditor && !keepassrx.saving
                        onTriggered: root.openNewEntry(keepassrx.newEntryUuid(), containerStack.containerUuid)
                    },
                    Action {
                        name: "New Group"
                        text: i18n.tr("New Group")
                        iconName: "folder-symbolic"
                        enabled: !keepassrx.saving
                        onTriggered: root.openNewGroup(containerStack.containerUuid)
                    }
                ]

                StyleHints {
                    overflowIconName: "add"
                    backgroundColor: "transparent"
                }
            }
        }

        StyleHints {
            backgroundColor: headerBackgroundColor()
            foregroundColor: headerTextColor()
        }

        leadingActionBar.actions: [
            Action {
                enabled: SettingsBridge.databaseLocking && containerStack.isAtRoot
                visible: SettingsBridge.databaseLocking && containerStack.isAtRoot
                name: "Lock"
                //TRANSLATORS: Securely lock (NOT close) an open database.
                text: i18n.tr("Lock")
                iconName: "lock"
                onTriggered: {
                    lockDatabase();
                }
            },

            Action {
                enabled: !SettingsBridge.databaseLocking && containerStack.isAtRoot
                visible: !SettingsBridge.databaseLocking && containerStack.isAtRoot
                name: "Close"
                //TRANSLATORS: Securely close (NOT lock) an open database.
                text: i18n.tr("Close")
                iconName: "close"
                onTriggered: {
                    closeDatabase();
                }
            },

	    Action {
                enabled: !containerStack.isAtRoot
                visible: !containerStack.isAtRoot
                name: "Go Back"
                //TRANSLATORS: Move back up in the container folder structure.
                text: i18n.tr("Back")
                iconName: "back"
                onTriggered: {
                    containerStack.popContainer();
                }
            }
        ]

        trailingActionBar.numberOfSlots: 2
        trailingActionBar.actions: [
            Action {
                name: "Search"
                // TRANSLATORS: Initiate (or stop) the search action.
                text: i18n.tr("Search")
                iconName: "search"
                onTriggered: {
                    searchField.text = '';
                    searchMode = !searchMode;
                    if (searchMode) {
                        searchField.focus = true;
                    }
                }
            },

            Action {
                name: "Settings"
                text: i18n.tr("Settings")
                iconName: "settings"
                onTriggered: {
                    pageStack.addPageToNextColumn(adaptiveLayout.primaryPage, settingsPage)
                }
            },

            Action {
                name: "Lock or Close"
                text: SettingsBridge.databaseLocking ? i18n.tr("Lock or Close") : i18n.tr("Close Database")
                iconName: SettingsBridge.databaseLocking ? "lock" : "close"
                onTriggered: {
                    if (SettingsBridge.databaseLocking) {
                        PopupUtils.open(lockOrCloseDialog);
                    } else {
                        closeDatabase();
                    }
                }
            }
        ]
    }

    header: searchMode ? opsBar : regularHeader

    Component {
        id: lockOrCloseDialog

        Dialog {
            id: lockOrCloseDialogue
            title: i18n.tr("Lock or Close Database?")

            Button {
                text: i18n.tr("Lock Database")
                color: theme.palette.normal.positive
                onClicked: {
                    PopupUtils.close(lockOrCloseDialogue);
                    lockDatabase();
                }
            }

            Button {
                text: i18n.tr("Close Database")
                onClicked: {
                    PopupUtils.close(lockOrCloseDialogue);
                    closeDatabase();
                }
            }

            Button {
                text: i18n.tr("Cancel")
                onClicked: PopupUtils.close(lockOrCloseDialogue)
            }
        }
    }

    BottomEdge {
        id: viewBottomEdge
        height: parent.height - units.gu(6)
        hint.text: i18n.tr("View")
        hint.visible: !searchMode
        hint.flickable: entriesList

        contentComponent: ViewOptions {
            width: viewBottomEdge.width
            height: viewBottomEdge.height
            outsideHeight: viewBottomEdge.parent.height - viewBottomEdge.height
            onDismissed: viewBottomEdge.collapse()
        }
    }

    Row {
        id: containerInstructionsLabel
        height: containerInstructionsText.height + containerInstructionsBottom.height
        anchors.top: parent.header.bottom
        width: parent.width
        visible: containerStack.instructions != null && containerStack.instructions.length > 0

        Column {
            width: parent.width
            Layout.fillWidth: true

            Text {
                id: containerInstructionsText
                text: containerStack.instructions
                color: theme.palette.normal.backgroundSecondaryText
                padding: units.gu(0.5)
                width: parent.width
                Layout.fillWidth: true
                wrapMode: Text.Wrap
            }

            Rectangle {
                id: containerInstructionsBottom
                Layout.fillWidth: true
                width: parent.width
                height: 1
                color: LomiriColors.orange
            }
        }
    }

    ListView {
	id: entriesList
        clip: true
        z: 1
        anchors.top: containerInstructionsLabel.visible ? containerInstructionsLabel.bottom : parent.header.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        spacing: units.gu(0.1)

        model: ListModel {
            id: entriesListModel
        }

        delegate: EntryItem {
          uuid: entryUuid
        }
    }

    // Welcome to async hell:
    // 1. getContainers
    // 2. onContainersReceived
    // 3. getEntries
    // 4. onEntriesReceived
    function populate() {
	if (containerStack.isAtRoot) {
            keepassrx.getRootContainer();
	} else {
            keepassrx.getContainer(containerUuid);
	}
    }

    function getEntries(containerUuidToGet) {
        keepassrx.getEntries(containerUuidToGet, searchField.text);
    }

    Connections {
        target: keepassrx

        function onScreenLocked() {
            if (SettingsBridge.databaseLocking) {
                lockDatabase();
            } else {
                closeDatabase();
            }
        }

        function onEntrySaved(entryUuid) {
            listRefreshPending = true;
            keepassrx.getSingleEntry(entryUuid);
        }

        function onEntryMoved() {
            Qt.callLater(containerStack.refresh);
        }

        function onEntryRestored() {
            Qt.callLater(containerStack.refresh);
        }

        function onEntryDeleted() {
            Qt.callLater(containerStack.refresh);
        }

        function onGroupReceived(received) {
            if (received.uuid === containerStack.containerUuid) {
                containerInBin = received.inRecycleBin;
            }
        }

        function onGroupSaved() {
            Qt.callLater(containerStack.refresh);
        }

        function onGroupDeleted() {
            Qt.callLater(containerStack.refresh);
        }

        function onSingleEntryReceived(entry) {
            if (listRefreshPending) {
                listRefreshPending = false;
                Qt.callLater(containerStack.refresh);
            }
        }

        function onDatabaseOpened() {
            // This will trigger the cascade of async operations that
            // will fetch entries.
            keepassrx.viewMode = 'All';
            keepassrx.getMetadata();

            const metadata = keepassrx.metadata;

            if (metadata.publicName) {
                publicDatabaseName = metadata.publicName;
            }

            if (metadata.publicColor) {
                colorWashout = keepassrx.washOutColor(metadata.publicColor);
            }
        }

	// List of entries for this container. It's an array of uuids.
	// It includes both immediate subgroupings and immediate child
	// entries in the container.
        function onEntriesReceived(entryUuids) {
            //Entries is a list of UUIDs
	    entriesListModel.clear();

            for (const entryUuid of entryUuids) {
                entriesListModel.append({ entryUuid });
            }

            if (resetListView) {
                entriesList.positionViewAtBeginning();
                resetListView = false;
            }
        }
    }
}

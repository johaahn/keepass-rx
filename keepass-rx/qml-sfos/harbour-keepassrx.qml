/*
 * Copyright (C) 2025 projectmoon
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation; version 3.
 *
 * KeePassRX is distributed in the hope that it will be useful, but
 * WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
 * Affero General Public License for more details.
 */
import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

import "pages"
import "cover"

ApplicationWindow {
    id: applicationWindow

    property alias uiDatabase: uiDatabaseObj
    signal systemUnlockRequested()
    readonly property bool lockingAvailable: SettingsBridge.databaseLocking && keepassrx.saveAuthMethod === "system"

    property var entryEditor: null
    property string draftUuid: ""
    signal sensitiveUiCleared()

    property string coverEntryUuid: ""
    property string coverEntryTitle: ""
    property string coverEntryIcon: ""
    property string coverGroupTitle: ""
    property bool coverHasUsername: false
    property bool coverHasPassword: false
    property bool coverHasTotp: false

    RxUiDatabase {
        id: uiDatabaseObj
        app: AppState

        Component.onCompleted: {
            uiDatabaseObj.onDatabaseNameChanged.connect(uiDatabaseObj.updateLastDbSet);
            uiDatabaseObj.onDatabaseTypeChanged.connect(uiDatabaseObj.updateLastDbSet);
            uiDatabaseObj.onDatabaseNameChanged.connect(uiDatabaseObj.detectKeyFile);
            uiDatabaseObj.onDatabaseTypeChanged.connect(uiDatabaseObj.detectKeyFile);
        }
    }

    initialPage: keepassrx.isMasterPasswordEncrypted
        ? Qt.resolvedUrl("pages/UnlockPage.qml")
        : Qt.resolvedUrl("pages/DatabaseListPage.qml")
    allowedOrientations: defaultAllowedOrientations

    // Cover can't see this window's ids; state is pushed in via the bindings below.
    cover: Component {
        CoverPage {
            guiState: keepassrx.guiState
            dbName: applicationWindow.uiDatabase.databaseName
            entryTitle: applicationWindow.coverEntryTitle
            entryIcon: applicationWindow.coverEntryIcon
            groupTitle: applicationWindow.coverGroupTitle
            hasPassword: applicationWindow.coverHasPassword
            hasTotp: applicationWindow.coverHasTotp
            hasUsername: applicationWindow.coverHasUsername
            onRequestUnlock: {
                applicationWindow.activate();
                if (applicationWindow.lockingAvailable && keepassrx.isMasterPasswordEncrypted) {
                    applicationWindow.systemUnlockRequested();
                }
            }
            onRequestCopy: {
                var uuid = applicationWindow.coverEntryUuid;
                if (kind === "password") {
                    keepassrx.copyFieldValue(uuid, "Password");
                } else if (kind === "totp") {
                    keepassrx.getTotp(uuid);
                } else if (kind === "username") {
                    keepassrx.copyFieldValue(uuid, "Username");
                }
            }
        }
    }

    function notify(message) {
        bannerLabel.text = message;
        banner.opacity = 1;
        bannerTimer.restart();
    }

    Rectangle {
        id: banner
        z: 10000
        opacity: 0
        Behavior on opacity { FadeAnimation {} }
        color: Theme.highlightDimmerColor
        radius: Theme.paddingSmall
        width: Math.min(bannerLabel.implicitWidth + 2 * Theme.paddingLarge,
                        applicationWindow.width - 2 * Theme.paddingLarge)
        height: bannerLabel.implicitHeight + 2 * Theme.paddingMedium
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.paddingLarge

        Label {
            id: bannerLabel
            anchors.centerIn: parent
            width: applicationWindow.width - 4 * Theme.paddingLarge
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            color: Theme.primaryColor
            font.pixelSize: Theme.fontSizeSmall
        }

        Timer {
            id: bannerTimer
            interval: 3000
            onTriggered: banner.opacity = 0
        }
    }

    function clearSensitiveUiState() {
        clearClipboardTimer.stop();
        keepassrx.clearClipboard();
        coverEntryUuid = "";
        coverEntryTitle = "";
        coverEntryIcon = "";
        coverGroupTitle = "";
        coverHasUsername = false;
        coverHasPassword = false;
        coverHasTotp = false;
        draftUuid = "";
        if (entryEditor) {
            entryEditor.clearValues();
        }
        sensitiveUiCleared();
        gc();
    }

    Timer {
        id: clearClipboardTimer
        repeat: false
        interval: 30000
        onTriggered: {
            keepassrx.clearClipboard();
            applicationWindow.notify(Tr.tr("Clipboard cleared."));
        }
    }

    function iconSource(path, builtin) {
        return path && builtin ? Qt.resolvedUrl("../assets/icons/" + path) : path;
    }

    function saveDraft() {
        if (entryEditor) {
            entryEditor.saveDraft();
        }
    }

    function closeDatabase() {
        saveDraft();
        clearSensitiveUiState();
        keepassrx.invalidateMasterPassword();
        keepassrx.guiState = 'NotOpen';
        pageStack.replaceAbove(null, Qt.resolvedUrl("pages/DatabaseListPage.qml"));
    }

    function lockOrCloseDatabase() {
        if (!keepassrx.databaseOpen) {
            return;
        }
        if (lockingAvailable) {
            lockDatabase();
        } else {
            closeDatabase();
        }
    }

    function lockDatabase() {
        saveDraft();
        clearSensitiveUiState();
        keepassrx.closeDatabase();
        keepassrx.guiState = 'Locked';
        pageStack.replaceAbove(null, Qt.resolvedUrl("pages/UnlockPage.qml"));
    }

    // Lock (or close) the database after a spell minimized to the cover.
    onApplicationActiveChanged: {
        if (applicationActive) {
            idleLockTimer.stop();
        } else if (SettingsBridge.lockWhenIdle && keepassrx.databaseOpen) {
            idleLockTimer.restart();
        }
    }

    Timer {
        id: idleLockTimer
        interval: 30000
        repeat: false
        onTriggered: applicationWindow.lockOrCloseDatabase()
    }

    Connections {
        target: keepassrx

        onErrorReceived: {
            console.error("keepassrx error:", error);
            applicationWindow.notify(error);
        }

        onEntrySavedWithConflictCopy: {
            applicationWindow.notify(Tr.tr("Another app changed the database while saving. Its version was kept as %1.").arg(fileName));
        }

        onDatabaseOpened: {
            keepassrx.guiState = 'Open';
            keepassrx.encryptMasterPassword();
            pageStack.completeAnimation();
            pageStack.replaceAbove(null, Qt.resolvedUrl("pages/EntriesPage.qml"));
        }

        onStagedEditFound: {
            pageStack.completeAnimation();
            pageStack.replaceAbove(null, Qt.resolvedUrl("pages/StagedEditPage.qml"), {
                kind: kind,
                entryTitle: title,
                entryChanged: entryChanged,
                error: error
            });
        }

        onStagedDraftFound: {
            applicationWindow.draftUuid = entryUuid;
            keepassrx.getSingleEntry(entryUuid);
        }

        onStagedNewDraftFound: {
            pageStack.completeAnimation();
            pageStack.push(Qt.resolvedUrl("pages/EditEntryPage.qml"), {
                entryUuid: entryUuid,
                groupUuid: groupUuid
            });
        }

        onScreenLocked: {
            idleLockTimer.stop();
            applicationWindow.lockOrCloseDatabase();
        }

        onStagedEditFailed: {
            applicationWindow.notify(Tr.tr("The unsaved edit could not be applied or discarded: %1").arg(message));
        }

        onViewModeChanged: {
            if (keepassrx.databaseOpen && keepassrx.guiState === 'Open') {
                pageStack.replaceAbove(null, Qt.resolvedUrl("pages/EntriesPage.qml"));
            }
        }

        onDatabaseOpenFailed: {
            keepassrx.guiState = 'NotOpen';
            keepassrx.invalidateMasterPassword();
        }

        onDatabaseClosed: applicationWindow.clearSensitiveUiState()
        onMasterPasswordInvalidated: applicationWindow.clearSensitiveUiState()

        onCodeLimitReached: {
            keepassrx.guiState = 'NotOpen';
            pageStack.replaceAbove(null, Qt.resolvedUrl("pages/DatabaseListPage.qml"));
            applicationWindow.notify(Tr.tr("Authentication failed too many times. Enter the full database password to open the database."));
        }

        // Qt 5.6 Connections expose signal args by their declared names.
        onFieldValueReceived: {
            if (field_extra !== "copy" || !field_value) {
                return;
            }

            if (field_name.toLowerCase() === "url") {
                var url = field_value.indexOf('//') === -1
                    ? 'http://' + field_value
                    : field_value;
                Qt.openUrlExternally(url);
            }
        }

        onFieldCopied: {
            applicationWindow.notify(Tr.tr("%1 copied to clipboard (30 secs)").arg(fieldName));
            clearClipboardTimer.restart();
        }

        onTotpReceived: {
            if (!totp.error) {
                Clipboard.text = totp.digits;
                applicationWindow.notify(Tr.tr("Token '%1' copied. Valid for %2").arg(totp.digits).arg(totp.validFor));
                clearClipboardTimer.restart();
            } else {
                applicationWindow.notify(totp.error);
            }
        }
    }
}

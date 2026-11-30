import QtQuick 2.12
import QtQuick.Controls 2.12
import QtQuick.Layouts 1.12
import Lomiri.Components 1.3
import QtGraphicalEffects 1.0
import keepassrx 1.0

ListItem {
    property string uuid
    property bool passwordVisible: false
    height: layout.height + (divider.visible ? divider.height : 0)
    id: entireItem
    contentItem.opacity: theEntry.ready ? 1 : 0

    RxListItem {
        id: theEntry
        entryUuid: uuid
        app: AppState
    }

    function handleEntryClick() {
        if (theEntry.itemType == 'Entry') {
            keepassrx.getSingleEntry(uuid);
        } else if (theEntry.itemType == 'GoBack') {
            containerStack.popContainer();
        } else {
            // We assume anything else is a grouping.
            containerStack.pushContainer(uuid);
        }
    }

    function resolveFolderIconName(itemType) {
        if (theEntry.itemType == 'Group' || theEntry.itemType == 'Template') {
            return 'folder';
        } else if (theEntry.itemType == 'Tag') {
            return 'tag';
        } else if (theEntry.itemType == 'SavedSearch') {
            return 'find';
        } else {
            return 'up';
        }
    }

    function isGroupingItem() {
        return theEntry.itemType == 'Group'
            || theEntry.itemType == 'Template'
            || theEntry.itemType == 'Tag'
            || theEntry.itemType == 'SavedSearch';
    }

    function resolveImagePath() {
        // There is a bug here where it fires twice: once with
        // iconBuiltin = false and once while true. It should not even
        // fire when false.
        return root.iconSource(theEntry.iconPath, theEntry.iconBuiltin)
            || Qt.resolvedUrl('../../assets/placeholder.png');
    }

    StyleHints {
        trailingPanelColor: theme.palette.normal.foreground
        trailingForegroundColor: theme.palette.normal.foregroundText
    }

    trailingActions: ListItemActions {
        actions: [
            Action {
                visible: theEntry.hasUsername
                name: i18n.tr('Copy Username')
                iconName: "account"
                onTriggered: {
                    keepassrx.copyFieldValue(uuid, "Username");
                }
            },
            Action {
                visible: theEntry.hasPassword
                name: i18n.tr('Copy Password')
                iconName: "stock_key"
                onTriggered: {
                    keepassrx.copyFieldValue(uuid, "Password");
                }
            },
            Action {
                visible: theEntry.hasURL
                iconName: "external-link"
                name: i18n.tr('Open URL')
                onTriggered: {
                    keepassrx.getFieldValue(uuid, "URL");
                }
            },
            Action {
                visible: theEntry.hasTOTP && !hasFeature('DisplayTwoFactorAuth')
                name: i18n.tr('Copy 2FA Code')
                iconSource: "../../assets/2fa.svg"
                iconName: "totp-code"
                onTriggered: {
                    // Need to fetch current TOTP because it shifts
                    // with time. Response is handled by the
                    // onTotpReceived event.
                    keepassrx.getTotp(uuid);
                }
            },
            Action {
                visible: theEntry.itemType == 'Group'
                name: i18n.tr('Group Info')
                iconName: "info"
                onTriggered: root.openGroupInfo(uuid)
            },
            Action {
                visible: hasFeature('DisplayTwoFactorAuth')
                name: i18n.tr('View Entry')
                iconName: "next"
                onTriggered: handleEntryClick()
            }
        ]
    }

    Rectangle {
        anchors.fill: parent
        color: theme.palette.normal.background
    }

    ListItemLayout {
        id: layout

        title.text: theEntry.title
        title.color: theme.palette.normal.foregroundText

        subtitle.text: theEntry.subtitle
        subtitle.color: theme.palette.normal.backgroundSecondaryText

        summary.text: hasFeature('DisplayTwoFactorAuth')
            ? i18n.tr("Tap to copy 2FA code")
            : theEntry.description
        summary.color: hasFeature('DisplayTwoFactorAuth')
            ? theme.palette.normal.activity
            : theme.palette.normal.backgroundTertiaryText
        summary.maximumLineCount: 1

        // The Loader will return either a folder + custom image, or
        // just a custom image, depending on if we are a tag/group or
        // an entry.
        Loader {
            id: imgLoader
            SlotsLayout.position: SlotsLayout.Leading
            width: units.gu(5)
            height: units.gu(5)
            sourceComponent: isGroupingItem() ? folderImgComponent : entryImgComponent

            Component {
                id: folderImgComponent

                Item {
                    // The folder icon itself (groups + tags only, not templates)
                    Icon {
                        anchors.fill: parent
                        name: resolveFolderIconName(theEntry.itemType)
                    }

                    // Icon of the group/folder, if it has one.
                    Image {
                        id: groupEntryImg
                        // no tiny images for tags or searches. the != instead of !== is intentional.
                        visible: theEntry.itemType != 'Tag' && theEntry.itemType != 'SavedSearch'
                        fillMode: Image.PreserveAspectFit
                        source: '../../assets/placeholder.png'
                        width: units.gu(2.75)
                        height: units.gu(2.75)
                        sourceSize.width: width
                        sourceSize.height: height
                        y: parent.height - height
                        x: parent.width - width / 1.25
                    }

                    Binding {
                        target: groupEntryImg
                        property: "source"
                        value: resolveImagePath()
                        when: theEntry.ready
                    }
                }
            }

            Component {
                id: entryImgComponent

                Item {
                    Image {
                        id: entryImg
                        anchors.fill: parent
                        fillMode: Image.PreserveAspectFit
                        source: '../../assets/placeholder.png'
                        sourceSize.width: width
                        sourceSize.height: height
                    }

                    Binding {
                        target: entryImg
                        property: "source"
                        value: resolveImagePath()
                        when: theEntry.ready
                    }
                }
            }
        }

        Loader {
            id: featureLoader
            SlotsLayout.position: SlotsLayout.Trailing
            width: hasFeature('DisplayTwoFactorAuth') ? units.gu(10) : units.gu(4)
            height: units.gu(6)
            sourceComponent: hasFeature('DisplayTwoFactorAuth') ? totpFeature : noFeatures

            Component {
                id: totpFeature
                TotpFeature {
                    entryId: uuid
                }
            }

            Component {
                id: noFeatures
                NoFeatures {}
            }
        }
    }

    // Main handler for "Doing The Thing" when tapping an entry.
    onClicked: {
        if (hasFeature('DisplayTwoFactorAuth')) {
            keepassrx.getTotp(uuid);
        } else {
            handleEntryClick();
        }
    }

    Timer {
        id: timer
        repeat: false
        interval: 1500
        onTriggered: passwordVisible = false
    }

    function hasFeature(featureName) {
        return theEntry.feature !== undefined && theEntry.feature == featureName
    }
}

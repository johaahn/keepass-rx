import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3
import keepassrx 1.0

import "../components"

Page {
    id: movePage
    property string itemUuid
    property string itemTitle
    property bool isGroup: false
    property var savingDialog: null

    function closeSavingDialog() {
        if (savingDialog) {
            PopupUtils.close(savingDialog);
            savingDialog = null;
        }
    }

    Component.onCompleted: keepassrx.getMoveTargets(itemUuid)
    Component.onDestruction: closeSavingDialog()

    header: PageHeader {
        title: i18n.tr("Move To")
        subtitle: movePage.itemTitle

        leadingActionBar.actions: [
            Action {
                name: "Back"
                text: i18n.tr("Back")
                iconName: "previous"
                enabled: !keepassrx.saving
                onTriggered: pageStack.removePages(movePage)
            }
        ]
    }

    EntryChange {
        id: change
        property string target
        entryUuid: movePage.itemUuid
        entryTitle: movePage.itemTitle
        codeTitle: i18n.tr("Unlock to Move")
        prompt: i18n.tr("Enter your passcode to move %1.").arg(entryTitle)
        actionText: i18n.tr("Move")
        failureTitle: i18n.tr("Could Not Move")
        onSubmitted: {
            if (movePage.isGroup) {
                keepassrx.moveGroup(entryUuid, target, code);
            } else {
                keepassrx.moveEntry(entryUuid, target, code);
            }
        }
        onFinished: pageStack.removePages(movePage)
    }

    Connections {
        target: keepassrx

        function onMoveTargetsReceived(targets) {
            if (targets.itemUuid !== movePage.itemUuid) {
                return;
            }
            targetsModel.clear();
            for (const row of targets.targets) {
                targetsModel.append({
                    groupUuid: row.uuid,
                    groupName: row.name,
                    depth: parseInt(row.depth, 10),
                    iconSource: root.iconSource(row.iconPath, row.iconBuiltin),
                    current: row.current
                });
            }
        }

        function onSavingChanged() {
            if (!keepassrx.saving) {
                movePage.closeSavingDialog();
            } else if (change.requested && !movePage.savingDialog) {
                movePage.savingDialog = PopupUtils.open(savingDialogComponent, movePage);
            }
        }

        function onEntrySaved(savedUuid) {
            change.finish(savedUuid);
        }

        function onGroupSaved(savedUuid) {
            change.finish(savedUuid);
        }
    }

    ListModel {
        id: targetsModel
    }

    ListView {
        anchors.top: movePage.header.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        clip: true
        model: targetsModel

        delegate: ListItem {
            height: rowLayout.height + (divider.visible ? divider.height : 0)
            enabled: !current && !keepassrx.saving
            onClicked: {
                change.target = groupUuid;
                change.start();
            }

            ListItemLayout {
                id: rowLayout
                padding.leading: units.gu(2) + depth * units.gu(2)
                title.text: groupName
                subtitle.text: current ? i18n.tr("Current group") : ""

                Icon {
                    SlotsLayout.position: SlotsLayout.Leading
                    width: units.gu(3)
                    height: units.gu(3)
                    source: iconSource
                }
            }
        }
    }

    Component {
        id: savingDialogComponent

        SavingDialog {}
    }
}

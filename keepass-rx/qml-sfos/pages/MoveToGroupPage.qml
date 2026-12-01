import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

import "../components"

Page {
    id: movePage
    allowedOrientations: defaultAllowedOrientations

    property alias itemUuid: change.entryUuid
    property alias returnPage: change.returnPage
    property string itemTitle
    property bool isGroup: false

    Component.onCompleted: keepassrx.getMoveTargets(itemUuid)

    EntryChange {
        id: change
        property string target
        page: movePage
        actionText: Tr.tr("Move")
        prompt: Tr.tr("Enter your password to move %1.").arg(movePage.itemTitle)
        onSubmitted: {
            if (movePage.isGroup) {
                keepassrx.moveGroup(entryUuid, target, credential);
            } else {
                keepassrx.moveEntry(entryUuid, target, credential);
            }
        }
    }

    Connections {
        target: keepassrx

        onMoveTargetsReceived: {
            if (targets.itemUuid !== movePage.itemUuid) {
                return;
            }
            targetsModel.clear();
            for (var i = 0; i < targets.targets.length; i++) {
                var found = targets.targets[i];
                targetsModel.append({
                    groupUuid: found.uuid,
                    groupName: found.name,
                    depth: parseInt(found.depth, 10),
                    iconSource: applicationWindow.iconSource(found.iconPath, found.iconBuiltin),
                    current: found.current
                });
            }
        }

        onEntryMoved: change.finish(entryUuid)
        onGroupSaved: change.finish(groupUuid)
    }

    ListModel {
        id: targetsModel
    }

    SilicaListView {
        anchors.fill: parent
        model: targetsModel

        header: PageHeader {
            title: Tr.tr("Move To")
            description: movePage.itemTitle
        }

        delegate: ListItem {
            id: row
            contentHeight: Theme.itemSizeSmall
            enabled: !current
            onClicked: {
                change.target = groupUuid;
                pageStack.push(Qt.resolvedUrl("SavingPage.qml"), { editor: change });
            }

            Image {
                id: rowIcon
                x: Theme.horizontalPageMargin + depth * Theme.paddingLarge
                anchors.verticalCenter: parent.verticalCenter
                width: Theme.iconSizeSmallPlus
                height: width
                fillMode: Image.PreserveAspectFit
                sourceSize.width: width
                sourceSize.height: height
                source: iconSource
                opacity: current ? Theme.opacityLow : 1
            }

            Label {
                anchors {
                    left: rowIcon.right
                    leftMargin: Theme.paddingMedium
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                text: current ? Tr.tr("%1 (current group)").arg(groupName) : groupName
                truncationMode: TruncationMode.Fade
                color: current ? Theme.secondaryColor
                    : row.highlighted ? Theme.highlightColor : Theme.primaryColor
            }
        }

        VerticalScrollDecorator {}
    }
}

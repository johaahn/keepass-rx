import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Content 1.3
import keepassrx 1.0

import "../components"

Page {
    id: iconPage
    property var editor
    property string error: ""
    readonly property real gridWidth: width - units.gu(2)
    readonly property int columns: Math.max(1, Math.floor(gridWidth / units.gu(7)))
    readonly property real cell: Math.floor(gridWidth / columns)

    Component.onCompleted: choices.load()

    RxUiIconChoices {
        id: choices
        app: AppState
    }

    function choose(choice) {
        editor.icon = choice;
        editor.iconEdited = true;
        pageStack.removePages(iconPage);
    }

    function isCurrent(choice) {
        return editor.icon.kind === choice.kind && String(editor.icon.id) === choice.id;
    }

    header: PageHeader {
        id: header
        title: i18n.tr("Icon")

        leadingActionBar.actions: [
            Action {
                name: "Back"
                text: i18n.tr("Back")
                iconName: "previous"
                onTriggered: pageStack.removePages(iconPage)
            }
        ]

        trailingActionBar.actions: [
            Action {
                name: "Import"
                text: i18n.tr("Import Image")
                iconName: "insert-image"
                onTriggered: picker.visible = true
            },
            Action {
                name: "Default"
                text: i18n.tr("Default Icon")
                iconName: "reset"
                onTriggered: iconPage.choose(builtinIcons.itemAt(0).choice)
            }
        ]
    }

    Component {
        id: iconDelegate

        IconCell {
            width: iconPage.cell
            height: iconPage.cell
            choice: ({ kind: model.kind, id: model.iconId, path: model.path })
            source: iconPage.editor.iconSource(choice)
            current: iconPage.isCurrent(choice)
            onClicked: iconPage.choose(choice)
        }
    }

    Flickable {
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        contentHeight: iconColumn.height + units.gu(4)
        clip: true

        Column {
            id: iconColumn
            x: units.gu(1)
            y: units.gu(2)
            width: iconPage.gridWidth
            spacing: units.gu(1)

            Label {
                width: parent.width
                visible: iconPage.error !== ""
                text: iconPage.error
                color: theme.palette.normal.negative
                wrapMode: Text.WordWrap
            }

            Label {
                text: i18n.tr("Icons in This Database")
                visible: customIcons.count > 0
            }

            Flow {
                width: parent.width

                Repeater {
                    id: customIcons
                    model: choices.customIcons
                    delegate: iconDelegate
                }
            }

            Label {
                text: i18n.tr("Built-in Icons")
            }

            Flow {
                width: parent.width

                Repeater {
                    id: builtinIcons
                    model: choices.builtinIcons
                    delegate: iconDelegate
                }
            }
        }
    }

    ContentPeerPicker {
        id: picker
        visible: false
        showTitle: true
        headerText: i18n.tr("Import Image")
        z: 10
        handler: ContentHandler.Source
        contentType: ContentType.Pictures

        onPeerSelected: {
            peer.selectionType = ContentTransfer.Single;
            importTransfer.target = peer.request();
        }

        onCancelPressed: picker.visible = false
    }

    Connections {
        id: importTransfer
        target: null

        function onStateChanged() {
            if (target.state !== ContentTransfer.Charged || target.items.length === 0) {
                return;
            }
            const path = String(target.items[0].url).replace("file://", "");
            const result = keepassrx.importEditFile(path, "icon");
            target.finalize();
            picker.visible = false;
            if (result.ok) {
                iconPage.choose({ kind: "new", id: "", token: result.token, path: result.dataUrl });
            } else {
                iconPage.error = result.error;
            }
        }
    }
}

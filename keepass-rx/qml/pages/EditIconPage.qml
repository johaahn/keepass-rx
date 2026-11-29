import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Content 1.3

Page {
    id: iconPage
    property var editor
    property var builtinIcons: []
    property var customIcons: []
    property string error: ""
    readonly property real gridWidth: width - units.gu(2)
    readonly property int columns: Math.max(1, Math.floor(gridWidth / units.gu(7)))
    readonly property real cell: Math.floor(gridWidth / columns)

    Component.onCompleted: keepassrx.getIconChoices()

    Connections {
        target: keepassrx

        function onIconChoicesReceived(choices) {
            iconPage.builtinIcons = choices.builtinIcons;
            iconPage.customIcons = choices.customIcons;
        }
    }

    function choose(choice) {
        editor.icon = choice;
        editor.iconEdited = true;
        pageStack.removePages(iconPage);
    }

    function isCurrent(kind, id) {
        return editor.icon.kind === kind && String(editor.icon.id) === String(id);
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
                onTriggered: iconPage.choose({ kind: "builtin", id: "0", path: iconPage.builtinIcons[0] || "" })
            }
        ]
    }

    Component {
        id: iconCell

        AbstractButton {
            id: cellItem
            property string source
            property bool current
            width: iconPage.cell
            height: iconPage.cell

            Rectangle {
                anchors.fill: parent
                radius: units.gu(1)
                color: cellItem.current ? theme.palette.highlighted.background : "transparent"
            }

            Icon {
                anchors.centerIn: parent
                width: units.gu(4.5)
                height: width
                source: cellItem.source
            }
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
                visible: iconPage.customIcons.length > 0
            }

            Flow {
                width: parent.width

                Repeater {
                    model: iconPage.customIcons

                    Loader {
                        width: iconPage.cell
                        height: iconPage.cell
                        asynchronous: true
                        sourceComponent: iconCell
                        onLoaded: {
                            item.source = modelData.path;
                            item.current = Qt.binding(() => iconPage.isCurrent("custom", modelData.uuid));
                            item.clicked.connect(() => iconPage.choose({ kind: "custom", id: modelData.uuid, path: modelData.path }));
                        }
                    }
                }
            }

            Label {
                text: i18n.tr("Built-in Icons")
            }

            Flow {
                width: parent.width

                Repeater {
                    model: iconPage.builtinIcons

                    Loader {
                        width: iconPage.cell
                        height: iconPage.cell
                        asynchronous: true
                        sourceComponent: iconCell
                        onLoaded: {
                            item.source = Qt.resolvedUrl("../../assets/icons/" + modelData);
                            item.current = Qt.binding(() => iconPage.isCurrent("builtin", index));
                            item.clicked.connect(() => iconPage.choose({ kind: "builtin", id: String(index), path: modelData }));
                        }
                    }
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

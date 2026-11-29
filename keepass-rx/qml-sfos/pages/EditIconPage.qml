import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import keepassrx 1.0

Page {
    id: iconPage
    allowedOrientations: defaultAllowedOrientations

    property var editor
    property var builtinIcons: []
    property var customIcons: []
    readonly property real gridWidth: width - 2 * Theme.horizontalPageMargin
    readonly property int columns: Math.max(1, Math.floor(gridWidth / Theme.itemSizeLarge))
    readonly property real cell: Math.floor(gridWidth / columns)

    Component.onCompleted: keepassrx.getIconChoices()

    Connections {
        target: keepassrx

        onIconChoicesReceived: {
            iconPage.builtinIcons = choices.builtinIcons;
            iconPage.customIcons = choices.customIcons;
        }
    }

    function choose(choice) {
        editor.icon = choice;
        editor.iconEdited = true;
        pageStack.pop();
    }

    function isCurrent(kind, id) {
        return editor.icon.kind === kind && String(editor.icon.id) === String(id);
    }

    Component {
        id: imagePicker
        ImagePickerPage {
            onSelectedContentPropertiesChanged: {
                var result = keepassrx.importEditFile(selectedContentProperties.filePath, "icon");
                if (result.ok) {
                    iconPage.editor.icon = { kind: "new", id: "", token: result.token, path: result.dataUrl };
                    iconPage.editor.iconEdited = true;
                } else {
                    Notices.show(result.error, Notice.Long);
                }
            }
        }
    }

    Component {
        id: iconCell
        BackgroundItem {
            id: cellItem
            property string source
            property bool current
            width: iconPage.cell
            height: iconPage.cell
            highlighted: down || current

            Image {
                anchors.centerIn: parent
                width: Theme.iconSizeMedium
                height: width
                fillMode: Image.PreserveAspectFit
                sourceSize.width: width
                sourceSize.height: height
                source: cellItem.source
            }
        }
    }

    SilicaFlickable {
        id: flick
        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        PullDownMenu {
            MenuItem {
                text: Tr.tr("Default icon")
                onClicked: iconPage.choose({
                    kind: "builtin",
                    id: "0",
                    path: iconPage.builtinIcons.length > 0 ? iconPage.builtinIcons[0] : ""
                })
            }
            MenuItem {
                text: Tr.tr("Import image")
                onClicked: pageStack.push(imagePicker)
            }
        }

        Column {
            id: column
            width: flick.width

            PageHeader {
                title: Tr.tr("Icon")
            }

            SectionHeader {
                text: Tr.tr("Icons in this database")
                visible: iconPage.customIcons.length > 0
            }

            Flow {
                x: Theme.horizontalPageMargin
                width: iconPage.gridWidth

                Repeater {
                    model: iconPage.customIcons

                    Loader {
                        width: iconPage.cell
                        height: iconPage.cell
                        asynchronous: true
                        sourceComponent: iconCell
                        onLoaded: {
                            var icon = modelData;
                            item.source = icon.path;
                            item.current = Qt.binding(function () { return iconPage.isCurrent("custom", icon.uuid); });
                            item.clicked.connect(function () {
                                iconPage.choose({ kind: "custom", id: icon.uuid, path: icon.path });
                            });
                        }
                    }
                }
            }

            SectionHeader {
                text: Tr.tr("Built-in icons")
            }

            Flow {
                x: Theme.horizontalPageMargin
                width: iconPage.gridWidth

                Repeater {
                    model: iconPage.builtinIcons

                    Loader {
                        width: iconPage.cell
                        height: iconPage.cell
                        asynchronous: true
                        sourceComponent: iconCell
                        onLoaded: {
                            var file = modelData;
                            var position = index;
                            item.source = Qt.resolvedUrl("../../assets/icons/" + file);
                            item.current = Qt.binding(function () { return iconPage.isCurrent("builtin", position); });
                            item.clicked.connect(function () {
                                iconPage.choose({ kind: "builtin", id: String(position), path: file });
                            });
                        }
                    }
                }
            }
        }

        VerticalScrollDecorator {}
    }
}

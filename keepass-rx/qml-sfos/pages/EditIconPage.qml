import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import keepassrx 1.0

import "../components"

Page {
    id: iconPage
    allowedOrientations: defaultAllowedOrientations

    property var editor
    readonly property real gridWidth: width - 2 * Theme.horizontalPageMargin
    readonly property int columns: Math.max(1, Math.floor(gridWidth / Theme.itemSizeLarge))
    readonly property real cell: Math.floor(gridWidth / columns)

    Component.onCompleted: choices.load()

    RxUiIconChoices {
        id: choices
        app: AppState
    }

    function choose(choice) {
        editor.icon = choice;
        editor.iconEdited = true;
        pageStack.pop();
    }

    function isCurrent(choice) {
        return editor.icon.kind === choice.kind && String(editor.icon.id) === choice.id;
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

    SilicaFlickable {
        id: flick
        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        PullDownMenu {
            MenuItem {
                text: Tr.tr("Default Icon")
                onClicked: iconPage.choose(builtinIcons.itemAt(0).choice)
            }
            MenuItem {
                text: Tr.tr("Import Image")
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
                text: Tr.tr("Icons in This Database")
                visible: customIcons.count > 0
            }

            Flow {
                x: Theme.horizontalPageMargin
                width: iconPage.gridWidth

                Repeater {
                    id: customIcons
                    model: choices.customIcons
                    delegate: iconDelegate
                }
            }

            SectionHeader {
                text: Tr.tr("Built-in Icons")
            }

            Flow {
                x: Theme.horizontalPageMargin
                width: iconPage.gridWidth

                Repeater {
                    id: builtinIcons
                    model: choices.builtinIcons
                    delegate: iconDelegate
                }
            }
        }

        VerticalScrollDecorator {}
    }
}

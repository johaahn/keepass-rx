import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Page {
    id: urlsPage
    allowedOrientations: defaultAllowedOrientations

    property var editor

    function openDialog(rowId, url) {
        var dialog = pageStack.push(Qt.resolvedUrl("EditUrlDialog.qml"), { adding: rowId < 0, url: url });
        dialog.accepted.connect(function () {
            urlModel.store(rowId, dialog.url);
        });
    }

    RxUiUrlList {
        id: urlModel
        onEdited: urlsPage.editor.urls = urls()
        Component.onCompleted: load(urlsPage.editor.urls)
    }

    SilicaListView {
        id: urlList
        anchors.fill: parent
        model: urlModel

        header: Column {
            width: urlList.width

            PageHeader {
                title: Tr.tr("URLs")
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                height: implicitHeight + Theme.paddingLarge
                visible: urlModel.count > 0
                wrapMode: Text.Wrap
                color: Theme.secondaryHighlightColor
                text: Tr.tr("The first entry is the primary URL.")
            }
        }

        PullDownMenu {
            MenuItem {
                text: Tr.tr("Add URL")
                onClicked: urlsPage.openDialog(-1, "")
            }
        }

        delegate: ListItem {
            id: urlRow
            contentHeight: Theme.itemSizeMedium
            onClicked: urlsPage.openDialog(model.rowId, model.url)

            menu: ContextMenu {
                MenuItem {
                    text: Tr.tr("Move up")
                    visible: index > 0
                    onClicked: urlModel.moveRow(index, index - 1)
                }
                MenuItem {
                    text: Tr.tr("Move down")
                    visible: index < urlModel.count - 1
                    onClicked: urlModel.moveRow(index, index + 1)
                }
                MenuItem {
                    text: Tr.tr("Delete")
                    onClicked: {
                        var removed = model.rowId;
                        var list = urlModel;
                        urlRow.remorseDelete(function () {
                            list.remove(removed);
                        });
                    }
                }
            }

            Column {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                anchors.verticalCenter: parent.verticalCenter

                Label {
                    width: parent.width
                    text: model.url
                    truncationMode: TruncationMode.Fade
                    color: urlRow.highlighted ? Theme.highlightColor : Theme.primaryColor
                }

                Label {
                    width: parent.width
                    text: model.label
                    font.pixelSize: Theme.fontSizeSmall
                    color: urlRow.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
                }
            }
        }

        ViewPlaceholder {
            enabled: urlModel.count === 0
            text: Tr.tr("No URLs")
            hintText: Tr.tr("Pull down to add one")
        }

        VerticalScrollDecorator {}
    }
}

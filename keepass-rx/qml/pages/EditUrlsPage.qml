import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3
import keepassrx 1.0
import "../components"

Page {
    id: urlsPage
    property var editor

    property bool reordering: false

    function openDialog(rowId, url) {
        const dialog = PopupUtils.open(urlDialogComponent, urlsPage, { adding: rowId < 0, url: url });
        dialog.confirmed.connect(newUrl => urlModel.store(rowId, newUrl));
    }

    Component {
        id: urlDialogComponent
        EditUrlDialog {}
    }

    header: PageHeader {
        id: header
        title: i18n.tr("URLs")

        leadingActionBar.actions: [
            Action {
                name: "Back"
                text: i18n.tr("Back")
                iconName: "previous"
                onTriggered: pageStack.removePages(urlsPage)
            }
        ]

        trailingActionBar.actions: [
            Action {
                name: "AddUrl"
                text: i18n.tr("Add URL")
                iconName: "add"
                onTriggered: urlsPage.openDialog(-1, "")
            },
            Action {
                name: "ReorderUrls"
                text: urlsPage.reordering ? i18n.tr("Done") : i18n.tr("Reorder")
                iconName: urlsPage.reordering ? "ok" : "sort-listitem"
                visible: urlModel.count > 1
                onTriggered: urlsPage.reordering = !urlsPage.reordering
            }
        ]
    }

    RxUiUrlList {
        id: urlModel
        onEdited: urlsPage.editor.urls = urls()
        Component.onCompleted: load(urlsPage.editor.urls)
    }

    ListView {
        id: urlList
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        clip: true
        model: urlModel

        ViewItems.dragMode: urlsPage.reordering && urlModel.count > 1
        ViewItems.onDragUpdated: {
            if (event.status === ListItemDrag.Moving) {
                event.accept = false;
            } else if (event.status === ListItemDrag.Dropped) {
                urlModel.moveRow(event.from, event.to);
            }
        }

        header: Label {
            x: units.gu(2)
            width: urlList.width - units.gu(4)
            height: implicitHeight + units.gu(4)
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.WordWrap
            color: theme.palette.normal.backgroundSecondaryText
            text: urlModel.count > 0 ? i18n.tr("The first entry is the primary URL.") : i18n.tr("No URLs")
        }

        delegate: ListItem {
            id: urlRow
            height: urlLayout.height
            onClicked: urlsPage.openDialog(model.rowId, model.url)

            leadingActions: ListItemActions {
                actions: [
                    Action {
                        iconName: "delete"
                        text: i18n.tr("Delete")
                        onTriggered: urlModel.remove(model.rowId)
                    }
                ]
            }

            ListItemLayout {
                id: urlLayout
                title.text: model.url
                subtitle.text: model.label
            }
        }
    }
}

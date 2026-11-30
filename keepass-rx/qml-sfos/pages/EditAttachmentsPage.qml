import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import keepassrx 1.0

Page {
    id: attachmentsPage
    allowedOrientations: defaultAllowedOrientations

    property var editor

    function formatSize(bytes) {
        var size = Number(bytes);
        if (size < 1024) {
            return Tr.tr("%1 bytes").arg(size);
        }
        if (size < 1024 * 1024) {
            return Tr.tr("%1 KiB").arg((size / 1024).toFixed(1));
        }
        return Tr.tr("%1 MiB").arg((size / 1024 / 1024).toFixed(1));
    }

    function toggle(position) {
        var rows = editor.attachments.slice();
        var row = editor.copy(rows[position]);
        if (row.state === "added") {
            rows.splice(position, 1);
        } else {
            row.state = row.state === "removed" ? "kept" : "removed";
            rows[position] = row;
        }
        editor.attachments = rows;
        editor.attachmentErrors = ({});
    }

    function add(result) {
        editor.attachments = editor.attachments.concat([{
            name: result.name,
            size: result.size,
            mimeType: result.mimeType,
            state: "added",
            token: result.token
        }]);
    }

    Component {
        id: filePicker
        FilePickerPage {
            title: Tr.tr("Add Attachment")
            onSelectedContentPropertiesChanged: {
                var result = keepassrx.importEditFile(selectedContentProperties.filePath, "attachment");
                if (result.ok) {
                    attachmentsPage.add(result);
                } else {
                    Notices.show(result.error, Notice.Long);
                }
            }
        }
    }

    SilicaListView {
        id: attachmentList
        anchors.fill: parent
        model: attachmentsPage.editor.attachments

        header: PageHeader {
            title: Tr.tr("Attachments")
            description: Tr.tr("Nothing changes until the entry is saved")
        }

        PullDownMenu {
            MenuItem {
                text: Tr.tr("Add Attachment")
                onClicked: pageStack.push(filePicker)
            }
        }

        delegate: ListItem {
            id: attachmentRow
            readonly property bool removed: modelData.state === "removed"
            readonly property string problem: attachmentsPage.editor.attachmentErrors[index]
                ? attachmentsPage.editor.attachmentErrors[index] : ""
            contentHeight: Theme.itemSizeMedium

            menu: ContextMenu {
                MenuItem {
                    text: attachmentRow.removed ? Tr.tr("Restore") : Tr.tr("Delete")
                    onClicked: attachmentsPage.toggle(index)
                }
            }

            Icon {
                id: attachIcon
                x: Theme.horizontalPageMargin
                anchors.verticalCenter: parent.verticalCenter
                source: "image://theme/icon-m-attach"
                highlighted: attachmentRow.highlighted
            }

            Column {
                anchors {
                    left: attachIcon.right
                    leftMargin: Theme.paddingMedium
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }

                Label {
                    width: parent.width
                    text: modelData.name
                    font.strikeout: attachmentRow.removed
                    truncationMode: TruncationMode.Fade
                    color: attachmentRow.problem !== "" ? Theme.errorColor
                        : attachmentRow.highlighted ? Theme.highlightColor : Theme.primaryColor
                }

                Label {
                    width: parent.width
                    font.pixelSize: Theme.fontSizeExtraSmall
                    truncationMode: TruncationMode.Fade
                    color: attachmentRow.problem !== "" ? Theme.errorColor : Theme.secondaryColor
                    text: attachmentRow.problem !== "" ? attachmentRow.problem
                        : attachmentRow.removed ? Tr.tr("Deleted when you save")
                        : modelData.state === "added"
                            ? Tr.tr("New, %1").arg(attachmentsPage.formatSize(modelData.size))
                            : attachmentsPage.formatSize(modelData.size) + " · " + modelData.mimeType
                }
            }
        }

        ViewPlaceholder {
            enabled: attachmentList.count === 0
            text: Tr.tr("No attachments")
            hintText: Tr.tr("Pull down to add one")
        }

        VerticalScrollDecorator {}
    }
}

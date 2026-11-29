import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Content 1.3

Page {
    id: attachmentsPage
    property var editor
    property string error: ""

    function formatSize(bytes) {
        const size = Number(bytes);
        if (size < 1024) {
            return i18n.tr("%1 bytes").arg(size);
        }
        if (size < 1024 * 1024) {
            return i18n.tr("%1 KiB").arg((size / 1024).toFixed(1));
        }
        return i18n.tr("%1 MiB").arg((size / 1024 / 1024).toFixed(1));
    }

    function toggle(index) {
        const rows = editor.attachments.slice();
        const row = Object.assign({}, rows[index]);
        if (row.state === "added") {
            rows.splice(index, 1);
        } else {
            row.state = row.state === "removed" ? "kept" : "removed";
            rows[index] = row;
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

    header: PageHeader {
        id: header
        title: i18n.tr("Attachments")

        leadingActionBar.actions: [
            Action {
                name: "Back"
                text: i18n.tr("Back")
                iconName: "previous"
                onTriggered: pageStack.removePages(attachmentsPage)
            }
        ]

        trailingActionBar.actions: [
            Action {
                name: "Add"
                text: i18n.tr("Add Attachment")
                iconName: "add"
                onTriggered: picker.visible = true
            }
        ]
    }

    ListView {
        id: attachmentList
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        clip: true
        model: attachmentsPage.editor.attachments

        header: Label {
            x: units.gu(2)
            width: attachmentList.width - units.gu(4)
            visible: attachmentsPage.error !== ""
            height: visible ? implicitHeight + units.gu(2) : 0
            text: attachmentsPage.error
            color: theme.palette.normal.negative
            wrapMode: Text.WordWrap
        }

        footer: Label {
            x: units.gu(2)
            width: attachmentList.width - units.gu(4)
            height: implicitHeight + units.gu(4)
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.WordWrap
            color: theme.palette.normal.backgroundSecondaryText
            text: attachmentList.count === 0
                ? i18n.tr("No attachments. Add a file with the + button.")
                : i18n.tr("Swipe an attachment to delete it. Nothing changes until the entry is saved.")
        }

        delegate: ListItem {
            id: attachmentRow
            readonly property bool removed: modelData.state === "removed"
            readonly property string problem: attachmentsPage.editor.attachmentErrors[index] || ""
            height: rowLayout.height
            leadingActions: ListItemActions {
                actions: [
                    Action {
                        iconName: attachmentRow.removed ? "undo" : "delete"
                        text: attachmentRow.removed ? i18n.tr("Restore") : i18n.tr("Delete")
                        onTriggered: attachmentsPage.toggle(index)
                    }
                ]
            }

            ListItemLayout {
                id: rowLayout
                title.text: modelData.name
                title.font.strikeout: attachmentRow.removed
                title.color: attachmentRow.problem !== "" ? theme.palette.normal.negative : theme.palette.normal.backgroundText
                subtitle.text: {
                    if (attachmentRow.problem !== "") {
                        return attachmentRow.problem;
                    }
                    if (attachmentRow.removed) {
                        return i18n.tr("Deleted when you save");
                    }
                    const facts = attachmentsPage.formatSize(modelData.size) + " · " + modelData.mimeType;
                    return modelData.state === "added" ? i18n.tr("New · %1").arg(facts) : facts;
                }

                Icon {
                    SlotsLayout.position: SlotsLayout.Leading
                    width: units.gu(3)
                    height: units.gu(3)
                    name: "attachment"
                }
            }
        }
    }

    ContentPeerPicker {
        id: picker
        visible: false
        showTitle: true
        headerText: i18n.tr("Add Attachment")
        z: 10
        handler: ContentHandler.Source
        contentType: ContentType.All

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
            const result = keepassrx.importEditFile(path, "attachment");
            target.finalize();
            picker.visible = false;
            if (result.ok) {
                attachmentsPage.error = "";
                attachmentsPage.add(result);
            } else {
                attachmentsPage.error = result.error;
            }
        }
    }
}

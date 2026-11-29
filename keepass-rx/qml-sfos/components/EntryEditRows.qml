import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Column {
    id: rows
    property var editor

    function urlSummary() {
        var filled = [];
        for (var i = 0; i < editor.urls.length; i++) {
            if (editor.urls[i].trim() !== "") {
                filled.push(editor.urls[i]);
            }
        }
        if (filled.length === 0) {
            return Tr.tr("No URLs");
        }
        if (filled.length === 1) {
            return filled[0];
        }
        return Tr.tr("%1 and %2 more").arg(filled[0]).arg(filled.length - 1);
    }

    function otpSummary() {
        if (!editor.otp.present) {
            return Tr.tr("Not set up");
        }
        if (editor.otp.unreadable) {
            return Tr.tr("The saved code settings cannot be read");
        }
        return editor.otpCode;
    }

    EditSummaryItem {
        width: parent.width
        label: Tr.tr("URLs")
        value: rows.urlSummary()
        onClicked: pageStack.push(Qt.resolvedUrl("../pages/EditUrlsPage.qml"), { editor: rows.editor })
    }

    EditSummaryItem {
        width: parent.width
        label: Tr.tr("Two-factor code")
        value: rows.otpSummary()
        error: rows.editor.otpProblem
        onClicked: pageStack.push(Qt.resolvedUrl("../pages/EditOtpPage.qml"), { editor: rows.editor })
    }

    EditSummaryItem {
        width: parent.width
        label: Tr.tr("Attachments")
        value: rows.editor.liveAttachments() === 0
            ? Tr.tr("No attachments")
            : Tr.tr("Attachments: %1").arg(rows.editor.liveAttachments())
        error: Object.keys(rows.editor.attachmentErrors).length > 0 ? Tr.tr("An attachment needs attention") : ""
        onClicked: pageStack.push(Qt.resolvedUrl("../pages/EditAttachmentsPage.qml"), { editor: rows.editor })
    }
}

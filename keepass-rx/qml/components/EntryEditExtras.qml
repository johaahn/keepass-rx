import QtQuick 2.12
import Lomiri.Components 1.3

Column {
    id: rows
    property var editor
    property real sideMargin

    spacing: units.gu(1)

    ListItem {
        x: -rows.sideMargin
        width: rows.width + 2 * rows.sideMargin
        height: urlsLayout.height
        onClicked: rows.editor.openPage("EditUrlsPage.qml")

        ListItemLayout {
            id: urlsLayout
            title.text: i18n.tr("URLs")
            subtitle.text: {
                const filled = rows.editor.urls.filter(url => url.trim() !== "");
                if (filled.length === 0) {
                    return i18n.tr("No URLs");
                }
                if (filled.length === 1) {
                    return filled[0];
                }
                return i18n.tr("%1 and %2 more").arg(filled[0]).arg(filled.length - 1);
            }

            Icon {
                name: "next"
                SlotsLayout.position: SlotsLayout.Trailing
                width: units.gu(3)
                height: units.gu(3)
            }
        }
    }

    ListItem {
        x: -rows.sideMargin
        width: rows.width + 2 * rows.sideMargin
        height: otpLayout.height
        onClicked: rows.editor.openPage("EditOtpPage.qml")

        ListItemLayout {
            id: otpLayout
            title.text: i18n.tr("Two-Factor Code")
            title.color: rows.editor.otpProblem !== "" ? theme.palette.normal.negative : theme.palette.normal.backgroundText
            subtitle.text: {
                if (rows.editor.otpProblem !== "") {
                    return rows.editor.otpProblem;
                }
                if (!rows.editor.otp.present) {
                    return i18n.tr("Not set up");
                }
                if (rows.editor.otp.unreadable) {
                    return i18n.tr("The saved code settings cannot be read");
                }
                return rows.editor.otpCode;
            }

            Icon {
                name: "next"
                SlotsLayout.position: SlotsLayout.Trailing
                width: units.gu(3)
                height: units.gu(3)
            }
        }
    }

    ListItem {
        x: -rows.sideMargin
        width: rows.width + 2 * rows.sideMargin
        height: attachmentsLayout.height
        onClicked: rows.editor.openPage("EditAttachmentsPage.qml")

        ListItemLayout {
            id: attachmentsLayout
            readonly property int count: rows.editor.attachments.filter(row => row.state !== "removed").length
            title.text: i18n.tr("Attachments")
            title.color: Object.keys(rows.editor.attachmentErrors).length > 0 ? theme.palette.normal.negative : theme.palette.normal.backgroundText
            subtitle.text: count === 0 ? i18n.tr("No attachments") : i18n.tr("%1 attachment", "%1 attachments", count).arg(count)

            Icon {
                name: "next"
                SlotsLayout.position: SlotsLayout.Trailing
                width: units.gu(3)
                height: units.gu(3)
            }
        }
    }
}

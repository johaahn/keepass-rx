import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Popups 1.3

Dialog {
    id: urlDialog
    property bool adding: false
    property string url

    signal confirmed(string url)

    title: adding ? i18n.tr("Add URL") : i18n.tr("Edit URL")

    function confirm() {
        const value = urlField.text.trim();
        if (value === "") {
            return;
        }
        PopupUtils.close(urlDialog);
        urlDialog.confirmed(value);
    }

    TextField {
        id: urlField
        text: urlDialog.url
        placeholderText: "https://"
        inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
        Keys.onReturnPressed: urlDialog.confirm()
        Component.onCompleted: forceActiveFocus()
    }

    Button {
        text: i18n.tr("Done")
        color: theme.palette.normal.positive
        enabled: urlField.text.trim() !== ""
        onClicked: urlDialog.confirm()
    }

    Button {
        text: i18n.tr("Cancel")
        onClicked: PopupUtils.close(urlDialog)
    }
}

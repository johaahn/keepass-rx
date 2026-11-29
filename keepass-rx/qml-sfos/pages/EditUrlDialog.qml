import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Dialog {
    id: urlDialog
    allowedOrientations: defaultAllowedOrientations

    property string url
    property bool adding: false
    canAccept: urlField.text.trim() !== ""

    onAccepted: url = urlField.text.trim()

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: parent.width

            DialogHeader {
                title: urlDialog.adding ? Tr.tr("Add URL") : Tr.tr("Edit URL")
                acceptText: Tr.tr("Done")
            }

            TextField {
                id: urlField
                width: parent.width
                focus: true
                label: Tr.tr("URL")
                placeholderText: "https://"
                text: urlDialog.url
                inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                EnterKey.enabled: urlDialog.canAccept
                EnterKey.iconSource: "image://theme/icon-m-enter-accept"
                EnterKey.onClicked: urlDialog.accept()
            }
        }
    }
}

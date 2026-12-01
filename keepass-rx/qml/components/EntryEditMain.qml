import QtQuick 2.12
import QtQuick.Layouts 1.3
import Lomiri.Components 1.3
import Lomiri.Components.Pickers 1.3

Column {
    id: mainFields
    property var page
    property var editor
    property real sideMargin
    property bool passwordShown: false

    spacing: units.gu(1)

    EditIconRow {
        x: -mainFields.sideMargin
        width: mainFields.width + 2 * mainFields.sideMargin
        editor: mainFields.editor
    }

    Label {
        text: i18n.tr("Title")
    }

    TextField {
        id: titleField
        width: parent.width
        text: mainFields.page.titleText
        onTextChanged: mainFields.page.titleText = text
    }

    Label {
        text: i18n.tr("Username")
    }

    TextField {
        id: usernameField
        width: parent.width
        text: mainFields.page.usernameText
        onTextChanged: mainFields.page.usernameText = text
        inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
    }

    Label {
        text: i18n.tr("Password")
    }

    TextField {
        id: passwordField
        width: parent.width
        text: mainFields.page.passwordText
        onTextChanged: mainFields.page.passwordText = text
        echoMode: mainFields.passwordShown ? TextInput.Normal : TextInput.Password
        inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData

        secondaryItem: AbstractButton {
            height: passwordField.height
            width: height
            onClicked: mainFields.passwordShown = !mainFields.passwordShown

            Icon {
                anchors.centerIn: parent
                width: units.gu(2.5)
                height: width
                name: mainFields.passwordShown ? "view-off" : "view-on"
            }
        }
    }

    EntryEditTags {
        width: parent.width
        sideMargin: mainFields.sideMargin
        tagList: mainFields.editor.tagList
    }

    RowLayout {
        width: parent.width

        Label {
            Layout.fillWidth: true
            text: i18n.tr("Expires")
        }

        Switch {
            checked: mainFields.editor.expires
            onCheckedChanged: mainFields.editor.expires = checked
        }
    }

    RowLayout {
        width: parent.width
        visible: mainFields.editor.expires
        spacing: units.gu(1)

        Button {
            Layout.fillWidth: true
            text: Qt.formatDate(mainFields.editor.expiryTime, Qt.locale().dateFormat(Locale.ShortFormat))
            onClicked: PickerPanel.openDatePicker(mainFields.editor, "expiryTime", "Years|Months|Days")
        }

        Button {
            Layout.fillWidth: true
            text: Qt.formatTime(mainFields.editor.expiryTime, Qt.locale().timeFormat(Locale.ShortFormat))
            onClicked: PickerPanel.openDatePicker(mainFields.editor, "expiryTime", "Hours|Minutes")
        }
    }
}

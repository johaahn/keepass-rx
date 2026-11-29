import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Column {
    id: rows
    property var editor

    function pickDate() {
        var dialog = pageStack.push("Sailfish.Silica.DatePickerDialog", { date: editor.expiryTime });
        dialog.accepted.connect(function () {
            var time = new Date(editor.expiryTime.getTime());
            time.setFullYear(dialog.date.getFullYear(), dialog.date.getMonth(), dialog.date.getDate());
            editor.expiryTime = time;
        });
    }

    function pickTime() {
        var dialog = pageStack.push("Sailfish.Silica.TimePickerDialog", {
            hour: editor.expiryTime.getHours(),
            minute: editor.expiryTime.getMinutes()
        });
        dialog.accepted.connect(function () {
            var time = new Date(editor.expiryTime.getTime());
            time.setHours(dialog.hour, dialog.minute, 0, 0);
            editor.expiryTime = time;
        });
    }

    TextSwitch {
        width: parent.width
        text: Tr.tr("Expires")
        checked: rows.editor.expires
        onCheckedChanged: rows.editor.expires = checked
    }

    ValueButton {
        width: parent.width
        visible: rows.editor.expires
        label: Tr.tr("Expiry date")
        value: Qt.formatDate(rows.editor.expiryTime, Qt.DefaultLocaleShortDate)
        onClicked: rows.pickDate()
    }

    ValueButton {
        width: parent.width
        visible: rows.editor.expires
        label: Tr.tr("Expiry time")
        value: Qt.formatTime(rows.editor.expiryTime, Qt.DefaultLocaleShortDate)
        onClicked: rows.pickTime()
    }
}

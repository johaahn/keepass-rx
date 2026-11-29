import QtQuick 2.12
import Lomiri.Components 1.3

ListItem {
    id: iconRow
    property var editor

    height: iconLayout.height
    onClicked: editor.openPage("EditIconPage.qml")

    ListItemLayout {
        id: iconLayout
        title.text: i18n.tr("Icon")
        subtitle.text: i18n.tr("Choose a built-in icon or import an image")

        Icon {
            SlotsLayout.position: SlotsLayout.Leading
            width: units.gu(4)
            height: units.gu(4)
            source: iconRow.editor.iconSource(iconRow.editor.icon)
        }

        Icon {
            name: "next"
            SlotsLayout.position: SlotsLayout.Trailing
            width: units.gu(3)
            height: units.gu(3)
        }
    }
}

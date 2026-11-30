import QtQuick 2.12
import Lomiri.Components 1.3

AbstractButton {
    id: headerButton
    property bool negative: false
    width: units.gu(4)
    height: parent ? parent.height : units.gu(6)
    action: modelData

    Rectangle {
        anchors.fill: parent
        color: headerButton.pressed ? theme.palette.highlighted.background : "transparent"
    }

    Icon {
        anchors.centerIn: parent
        width: units.gu(2)
        height: width
        name: headerButton.iconName
        color: !headerButton.enabled
            ? theme.palette.disabled.backgroundText
            : headerButton.negative
                ? theme.palette.normal.negative
                : theme.palette.normal.backgroundText
    }
}

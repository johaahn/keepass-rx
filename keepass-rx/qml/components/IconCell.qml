import QtQuick 2.12
import Lomiri.Components 1.3

AbstractButton {
    id: cell
    property alias source: icon.source
    property var choice
    property bool current

    Rectangle {
        anchors.fill: parent
        radius: units.gu(1)
        color: cell.current ? theme.palette.highlighted.background : "transparent"
    }

    Icon {
        id: icon
        anchors.centerIn: parent
        width: units.gu(4.5)
        height: width
        asynchronous: true
    }
}

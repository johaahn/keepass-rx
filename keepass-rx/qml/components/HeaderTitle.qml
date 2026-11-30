import QtQuick 2.12
import Lomiri.Components 1.3

Item {
    id: headerTitle
    property string title
    property string subtitle
    property string iconSource
    property color textColor
    anchors.fill: parent

    Icon {
        id: icon
        anchors.left: parent.left
        anchors.verticalCenter: parent.verticalCenter
        width: visible ? units.gu(3.5) : 0
        height: units.gu(3.5)
        visible: headerTitle.iconSource !== ""
        source: headerTitle.iconSource
        asynchronous: true
    }

    Column {
        anchors.left: icon.right
        anchors.leftMargin: icon.visible ? units.gu(1) : 0
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter

        Label {
            width: parent.width
            text: headerTitle.title
            color: headerTitle.textColor
            textSize: Label.Large
            font.weight: Font.Light
            elide: Text.ElideRight
        }

        Label {
            width: parent.width
            visible: text !== ""
            text: headerTitle.subtitle
            color: theme.palette.normal.backgroundTertiaryText
            textSize: Label.Small
            font.weight: Font.Light
            elide: Text.ElideRight
        }
    }
}

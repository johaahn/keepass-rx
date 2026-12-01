import QtQuick 2.12
import Lomiri.Components 1.3

Rectangle {
    id: viewOptions
    property real outsideHeight

    signal dismissed()

    color: theme.palette.normal.background

    MouseArea {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.top
        height: viewOptions.outsideHeight
        onClicked: viewOptions.dismissed()
    }

    PageHeader {
        id: optionsHeader
        title: i18n.tr("View")

        SwipeArea {
            anchors.fill: parent
            direction: SwipeArea.Downwards
            onDraggingChanged: {
                if (dragging) {
                    viewOptions.dismissed();
                }
            }
        }
    }

    Flickable {
        anchors.top: optionsHeader.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        contentWidth: width
        contentHeight: optionsColumn.height + units.gu(4)
        clip: true

        Column {
            id: optionsColumn
            x: units.gu(2)
            y: units.gu(2)
            width: parent.width - units.gu(4)
            spacing: units.gu(2)

            ViewModeSelector {
                width: parent.width
                onChosen: viewOptions.dismissed()
            }

            RecycleBinSetting {}
        }
    }
}

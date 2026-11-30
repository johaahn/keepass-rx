import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: cell
    property alias source: image.source
    property var choice
    property bool current
    highlighted: down || current

    Image {
        id: image
        anchors.centerIn: parent
        width: Theme.iconSizeMedium
        height: width
        fillMode: Image.PreserveAspectFit
        sourceSize.width: width
        sourceSize.height: height
        asynchronous: true
    }
}

import QtQuick 2.6
import Sailfish.Silica 1.0

Image {
    id: headerIcon
    property var header
    readonly property real titleMargin: Theme.horizontalPageMargin
        + (visible ? width + Theme.paddingMedium : 0)
    x: Theme.horizontalPageMargin
    y: header.topMargin + (header.titleHeight - height) / 2
    width: Theme.iconSizeMedium
    height: width
    sourceSize.width: width
    sourceSize.height: height
    fillMode: Image.PreserveAspectFit
    asynchronous: true
    visible: String(source).length > 0
}

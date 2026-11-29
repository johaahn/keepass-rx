import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: summaryItem
    property string label
    property string value
    property string error
    property string iconSource
    height: Math.max(summaryColumn.height + 2 * Theme.paddingMedium, Theme.itemSizeMedium)

    Image {
        id: summaryIcon
        visible: summaryItem.iconSource !== ""
        x: Theme.horizontalPageMargin
        anchors.verticalCenter: parent.verticalCenter
        width: visible ? Theme.iconSizeMedium : 0
        height: Theme.iconSizeMedium
        fillMode: Image.PreserveAspectFit
        sourceSize.width: width
        sourceSize.height: height
        source: summaryItem.iconSource
    }

    Icon {
        id: summaryChevron
        anchors {
            right: parent.right
            rightMargin: Theme.horizontalPageMargin
            verticalCenter: parent.verticalCenter
        }
        source: "image://theme/icon-m-right"
        highlighted: summaryItem.highlighted
    }

    Column {
        id: summaryColumn
        x: summaryIcon.visible ? summaryIcon.x + summaryIcon.width + Theme.paddingMedium : Theme.horizontalPageMargin
        y: Theme.paddingMedium
        width: summaryChevron.x - Theme.paddingMedium - x

        Label {
            width: parent.width
            text: summaryItem.label
            font.pixelSize: Theme.fontSizeSmall
            color: summaryItem.error !== "" ? Theme.errorColor
                : summaryItem.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
        }

        Label {
            width: parent.width
            text: summaryItem.error !== "" ? summaryItem.error : summaryItem.value
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            color: summaryItem.error !== "" ? Theme.errorColor
                : summaryItem.highlighted ? Theme.highlightColor : Theme.primaryColor
        }
    }
}

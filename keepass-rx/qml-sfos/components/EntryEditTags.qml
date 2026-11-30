import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Column {
    id: tagsField
    spacing: Theme.paddingMedium
    bottomPadding: Theme.paddingMedium
    property var tagList
    readonly property real contentWidth: width - 2 * Theme.horizontalPageMargin

    function choose(tag) {
        tagList.choose(tag);
        tagInput.text = "";
    }

    TextField {
        id: tagInput
        width: parent.width
        label: Tr.tr("Tags")
        placeholderText: Tr.tr("Add Tag")
        inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
        onTextChanged: {
            var rest = tagsField.tagList.typed(text);
            if (rest !== text) {
                text = rest;
            }
        }
        focusOutBehavior: tagsField.tagList.suggestions.length > 0 ? FocusBehavior.KeepFocus : FocusBehavior.ClearItemFocus
        EnterKey.iconSource: text.length > 0 ? "image://theme/icon-m-enter-accept" : "image://theme/icon-m-enter-close"
        EnterKey.onClicked: {
            if (text.length === 0) {
                focus = false;
                return;
            }
            tagsField.tagList.commit();
            text = "";
        }
    }

    Flow {
        x: Theme.horizontalPageMargin
        width: tagsField.contentWidth
        spacing: Theme.paddingMedium
        visible: tagInput.activeFocus && tagsField.tagList.suggestions.length > 0

        Repeater {
            model: tagsField.tagList.suggestions

            BackgroundItem {
                id: suggestion
                width: Math.min(suggestionLabel.implicitWidth + 2 * Theme.paddingMedium, tagsField.contentWidth)
                height: Theme.itemSizeExtraSmall
                highlightedColor: "transparent"
                onClicked: tagsField.choose(modelData)

                Rectangle {
                    anchors.fill: parent
                    radius: height / 2
                    color: Theme.rgba(Theme.highlightBackgroundColor, suggestion.highlighted ? Theme.opacityFaint : 0)
                    border.width: 1
                    border.color: suggestion.highlighted ? Theme.highlightColor : Theme.secondaryColor
                }

                Label {
                    id: suggestionLabel
                    anchors {
                        left: parent.left
                        right: parent.right
                        margins: Theme.paddingMedium
                        verticalCenter: parent.verticalCenter
                    }
                    text: modelData
                    font.pixelSize: Theme.fontSizeSmall
                    truncationMode: TruncationMode.Fade
                    color: suggestion.highlighted ? Theme.highlightColor : Theme.secondaryColor
                }
            }
        }
    }

    Flow {
        x: Theme.horizontalPageMargin
        width: tagsField.contentWidth
        spacing: Theme.paddingMedium
        visible: tagsField.tagList.tags.length > 0

        Repeater {
            model: tagsField.tagList.tags

            BackgroundItem {
                id: chip
                width: Math.min(chipLabel.implicitWidth + chipIcon.width + 3 * Theme.paddingMedium, tagsField.contentWidth)
                height: Theme.itemSizeExtraSmall
                highlightedColor: "transparent"
                onClicked: tagsField.tagList.remove(modelData)

                Rectangle {
                    anchors.fill: parent
                    radius: height / 2
                    color: Theme.rgba(Theme.highlightBackgroundColor, chip.highlighted ? Theme.opacityLow : Theme.opacityFaint)
                }

                Label {
                    id: chipLabel
                    anchors {
                        left: parent.left
                        leftMargin: Theme.paddingMedium
                        right: chipIcon.left
                        rightMargin: Theme.paddingMedium
                        verticalCenter: parent.verticalCenter
                    }
                    text: modelData
                    font.pixelSize: Theme.fontSizeSmall
                    truncationMode: TruncationMode.Fade
                    color: chip.highlighted ? Theme.highlightColor : Theme.primaryColor
                }

                Icon {
                    id: chipIcon
                    anchors {
                        right: parent.right
                        rightMargin: Theme.paddingMedium
                        verticalCenter: parent.verticalCenter
                    }
                    width: Theme.iconSizeSmall
                    height: Theme.iconSizeSmall
                    source: "image://theme/icon-m-clear"
                    highlighted: chip.highlighted
                }
            }
        }
    }
}

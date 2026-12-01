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

    Rectangle {
        width: parent.width
        height: suggestionColumn.height
        color: Theme.rgba(Theme.highlightBackgroundColor, Theme.highlightBackgroundOpacity)
        visible: tagInput.activeFocus && tagsField.tagList.suggestions.length > 0

        Column {
            id: suggestionColumn
            width: parent.width

            Repeater {
                model: tagsField.tagList.suggestions

                BackgroundItem {
                    id: suggestion
                    width: suggestionColumn.width
                    height: Theme.itemSizeSmall
                    onClicked: tagsField.choose(modelData)

                    Label {
                        anchors {
                            left: parent.left
                            right: parent.right
                            margins: Theme.horizontalPageMargin
                            verticalCenter: parent.verticalCenter
                        }
                        text: Theme.highlightText(modelData, tagInput.text.trim(), Theme.highlightColor)
                        textFormat: Text.StyledText
                        truncationMode: TruncationMode.Fade
                        color: suggestion.highlighted ? Theme.highlightColor : Theme.primaryColor
                    }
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

            Button {
                preferredWidth: 0
                width: Math.min(implicitWidth, tagsField.contentWidth)
                text: modelData
                layoutDirection: Qt.RightToLeft
                icon.source: "image://theme/icon-m-clear"
                icon.sourceSize: Qt.size(Theme.iconSizeSmall, Theme.iconSizeSmall)
                onClicked: tagsField.tagList.remove(modelData)
            }
        }
    }
}

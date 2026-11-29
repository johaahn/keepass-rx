import QtQuick 2.12
import Lomiri.Components 1.3

Column {
    id: tagsField
    property var tagList

    spacing: units.gu(1)

    function commit() {
        Qt.inputMethod.commit();
        tagList.commit();
        tagInput.text = "";
    }

    function choose(tag) {
        tagList.choose(tag);
        tagInput.text = "";
    }

    Label {
        text: i18n.tr("Tags")
    }

    TextField {
        id: tagInput
        width: parent.width
        placeholderText: i18n.tr("Add Tag")
        inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
        onTextChanged: {
            const rest = tagsField.tagList.typed(text);
            if (rest !== text) {
                text = rest;
            }
        }
        Keys.onReturnPressed: tagsField.commit()
        Keys.onEnterPressed: tagsField.commit()
    }

    Flow {
        width: parent.width
        spacing: units.gu(1)
        visible: tagInput.activeFocus && tagsField.tagList.suggestions.length > 0

        Repeater {
            model: tagsField.tagList.suggestions

            AbstractButton {
                id: suggestion
                width: Math.min(suggestionLabel.implicitWidth + units.gu(3), tagsField.width)
                height: units.gu(4)
                activeFocusOnPress: false
                onClicked: tagsField.choose(modelData)

                LomiriShape {
                    anchors.fill: parent
                    radius: "medium"
                    aspect: LomiriShape.Flat
                    backgroundColor: suggestion.pressed ? theme.palette.highlighted.foreground : theme.palette.normal.foreground
                }

                Label {
                    id: suggestionLabel
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.margins: units.gu(1.5)
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData
                    elide: Text.ElideRight
                    color: theme.palette.normal.foregroundText
                }
            }
        }
    }

    Flow {
        width: parent.width
        spacing: units.gu(1)
        visible: tagsField.tagList.tags.length > 0

        Repeater {
            model: tagsField.tagList.tags

            AbstractButton {
                id: chip
                width: Math.min(chipLabel.implicitWidth + chipIcon.width + units.gu(3.5), tagsField.width)
                height: units.gu(4)
                onClicked: tagsField.tagList.remove(modelData)

                LomiriShape {
                    anchors.fill: parent
                    radius: "medium"
                    aspect: LomiriShape.Flat
                    backgroundColor: chip.pressed ? theme.palette.highlighted.base : theme.palette.normal.base
                }

                Label {
                    id: chipLabel
                    anchors.left: parent.left
                    anchors.leftMargin: units.gu(1.5)
                    anchors.right: chipIcon.left
                    anchors.rightMargin: units.gu(0.5)
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData
                    elide: Text.ElideRight
                    color: theme.palette.normal.backgroundText
                }

                Icon {
                    id: chipIcon
                    anchors.right: parent.right
                    anchors.rightMargin: units.gu(1.5)
                    anchors.verticalCenter: parent.verticalCenter
                    width: units.gu(1.5)
                    height: width
                    name: "close"
                    color: theme.palette.normal.backgroundText
                }
            }
        }
    }
}

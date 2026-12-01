import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.ListItems 1.3 as ListItems

Column {
    id: tagsField
    property var tagList
    property real sideMargin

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

    function escaped(text) {
        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;");
    }

    function highlightMatch(tag) {
        const typed = tagInput.text.trim();
        const start = tag.toLowerCase().indexOf(typed.toLowerCase());
        if (typed === "" || start === -1) {
            return escaped(tag);
        }
        const end = start + typed.length;
        return escaped(tag.slice(0, start))
            + "<font color=\"" + theme.palette.normal.activity + "\">" + escaped(tag.slice(start, end)) + "</font>"
            + escaped(tag.slice(end));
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

    Column {
        x: -tagsField.sideMargin
        width: tagsField.width + 2 * tagsField.sideMargin
        visible: tagInput.activeFocus && tagsField.tagList.suggestions.length > 0

        Repeater {
            model: tagsField.tagList.suggestions

            AbstractButton {
                id: suggestion
                width: parent.width
                height: suggestionLayout.height
                activeFocusOnPress: false
                onClicked: tagsField.choose(modelData)

                Rectangle {
                    anchors.fill: parent
                    color: suggestion.pressed ? theme.palette.highlighted.foreground : theme.palette.normal.foreground
                }

                ListItemLayout {
                    id: suggestionLayout
                    padding.top: units.gu(1)
                    padding.bottom: units.gu(1)
                    title.text: tagsField.highlightMatch(modelData)
                    title.textFormat: Text.StyledText
                    title.color: theme.palette.normal.foregroundText
                }

                ListItems.ThinDivider {
                    anchors.bottom: parent.bottom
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
                    color: theme.palette.normal.baseText
                }

                Icon {
                    id: chipIcon
                    anchors.right: parent.right
                    anchors.rightMargin: units.gu(1.5)
                    anchors.verticalCenter: parent.verticalCenter
                    width: units.gu(1.5)
                    height: width
                    name: "close"
                    color: theme.palette.normal.baseText
                }
            }
        }
    }
}

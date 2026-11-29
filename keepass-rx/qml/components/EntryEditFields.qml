import QtQuick 2.12
import QtQuick.Layouts 1.3
import Lomiri.Components 1.3
import Lomiri.Components.ListItems 1.3 as ListItems

Column {
    id: fieldsForm
    property var page
    property var editableFields
    property var readOnlyFields
    property real sideMargin

    spacing: units.gu(1)

    function rowAt(index) {
        return fieldRepeater.itemAt(index);
    }

    NotesListItem {
        x: -fieldsForm.sideMargin
        width: fieldsForm.width + 2 * fieldsForm.sideMargin
        notesText: fieldsForm.page.notesText
        modified: fieldsForm.page.notesText !== fieldsForm.page.savedNotes
        onClicked: pageStack.addPageToNextColumn(
            fieldsForm.page,
            Qt.resolvedUrl("../pages/EditNotesPage.qml"),
            { editor: fieldsForm.page }
        )
    }

    Label {
        text: i18n.tr("Other Fields")
        textSize: Label.Large
        visible: fieldsForm.editableFields.count > 0 || fieldsForm.readOnlyFields.count > 0
    }

    StyledItem {
        width: parent.width
        height: fieldsColumn.height
        visible: fieldsForm.editableFields.count > 0
        activeFocusOnPress: false

        Column {
            id: fieldsColumn
            width: parent.width
            spacing: units.gu(1)

            Repeater {
                id: fieldRepeater
                model: fieldsForm.editableFields

                ListItem {
                    id: fieldRow
                    readonly property int fieldIndex: index
                    width: parent.width
                    height: fieldColumn.height
                    divider.visible: false
                    highlightColor: "transparent"
                    leadingActions: ListItemActions {
                        actions: [
                            Action {
                                iconName: "delete"
                                text: i18n.tr("Delete")
                                onTriggered: fieldsForm.page.removeField(fieldRow.fieldIndex)
                            }
                        ]
                    }

                    function focusName() {
                        nameInput.forceActiveFocus();
                    }

                    Column {
                        id: fieldColumn
                        width: parent.width
                        spacing: units.gu(1)

                        Column {
                            width: parent.width

                            RowLayout {
                                width: parent.width
                                height: units.gu(4)

                                Label {
                                    Layout.fillWidth: true
                                    text: i18n.tr("Custom Field %1").arg(index + 1)
                                    elide: Text.ElideRight
                                }

                                AbstractButton {
                                    implicitWidth: protectedLabel.implicitWidth
                                    Layout.fillHeight: true
                                    onClicked: protectedBox.trigger()

                                    Label {
                                        id: protectedLabel
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: i18n.tr("Protected")
                                    }
                                }

                                CheckBox {
                                    id: protectedBox
                                    checked: fieldProtected
                                    onCheckedChanged: fieldProtected = checked
                                }
                            }

                            ListItems.ThinDivider {}
                        }

                        TextField {
                            id: nameInput
                            width: parent.width
                            placeholderText: i18n.tr("Field Name")
                            text: fieldName
                            errorHighlight: nameError !== ""
                            onTextChanged: {
                                fieldName = text;
                                nameError = "";
                            }
                        }

                        Label {
                            width: parent.width
                            visible: nameError !== ""
                            text: nameError
                            color: theme.palette.normal.negative
                            wrapMode: Text.WordWrap
                        }

                        TextField {
                            id: valueInput
                            width: parent.width
                            placeholderText: i18n.tr("Field Value")
                            text: fieldValue
                            echoMode: fieldProtected && !valueShown ? TextInput.Password : TextInput.Normal
                            inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
                            onTextChanged: fieldValue = text

                            secondaryItem: AbstractButton {
                                visible: fieldProtected
                                height: valueInput.height
                                width: fieldProtected ? height : 0
                                onClicked: valueShown = !valueShown

                                Icon {
                                    anchors.centerIn: parent
                                    width: units.gu(2.5)
                                    height: width
                                    name: valueShown ? "view-off" : "view-on"
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Repeater {
        model: fieldsForm.readOnlyFields

        Column {
            width: parent.width

            Label {
                text: fieldName
                color: theme.palette.normal.backgroundSecondaryText
            }

            Label {
                width: parent.width
                text: fieldValue
                wrapMode: Text.WordWrap
            }
        }
    }
}

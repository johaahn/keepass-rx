/*
 * Copyright (C) 2025 projectmoon
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation; version 3.
 */
import QtQuick 2.6
import Sailfish.Silica 1.0
import keepassrx 1.0

Page {
    id: page
    allowedOrientations: defaultAllowedOrientations

    readonly property string viewMode: keepassrx.viewMode
    property var views: [
        { mode: "All",           label: Tr.tr("All Entries"),        description: Tr.tr("All groups and entries.") },
        { mode: "Templates",     label: Tr.tr("Special Categories"), description: Tr.tr("Entries grouped by template.") },
        { mode: "Totp",          label: Tr.tr("2FA Codes"),          description: Tr.tr("Entries with 2FA codes.") },
        { mode: "Tags",          label: Tr.tr("Tags"),               description: Tr.tr("Entries grouped by tag.") },
        { mode: "SavedSearches", label: Tr.tr("Saved Searches"),     description: Tr.tr("Entries matching search queries.") }
    ]

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: content.height

        VerticalScrollDecorator {}

        Column {
            id: content
            width: parent.width

            PageHeader {
                title: Tr.tr("Current View")
            }

            Repeater {
                model: page.views

                ListItem {
                    id: item
                    contentHeight: Theme.itemSizeMedium

                    property bool current: modelData.mode === page.viewMode

                    onClicked: {
                        keepassrx.viewMode = modelData.mode;
                        pageStack.navigateBack();
                    }

                    Column {
                        anchors {
                            left: parent.left
                            leftMargin: Theme.horizontalPageMargin
                            right: check.left
                            rightMargin: Theme.paddingMedium
                            verticalCenter: parent.verticalCenter
                        }

                        Label {
                            width: parent.width
                            text: modelData.label
                            color: (item.highlighted || item.current) ? Theme.highlightColor : Theme.primaryColor
                        }
                        Label {
                            width: parent.width
                            text: modelData.description
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: (item.highlighted || item.current) ? Theme.secondaryHighlightColor : Theme.secondaryColor
                        }
                    }

                    GlassItem {
                        id: check
                        visible: item.current
                        width: Theme.itemSizeExtraSmall
                        height: width
                        anchors {
                            right: parent.right
                            rightMargin: Theme.horizontalPageMargin
                            verticalCenter: parent.verticalCenter
                        }
                        color: Theme.highlightColor
                    }
                }
            }
        }
    }
}

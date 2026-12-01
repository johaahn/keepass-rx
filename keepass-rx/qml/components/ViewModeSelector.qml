import QtQuick 2.12
import Lomiri.Components 1.3

OptionSelector {
    id: viewModeSelector

    signal chosen()

    readonly property var viewModes: [
        { name: "All", label: i18n.tr("All Entries"), description: i18n.tr("All groups and entries.") },
        { name: "Templates", label: i18n.tr("Special Categories"), description: i18n.tr("Entries grouped by template.") },
        { name: "Totp", label: i18n.tr("2FA Codes"), description: i18n.tr("Entries with 2FA codes.") },
        { name: "Tags", label: i18n.tr("Tags"), description: i18n.tr("Entries grouped by tag.") },
        { name: "SavedSearches", label: i18n.tr("Saved Searches"), description: i18n.tr("Entries matching search queries.") }
    ]

    text: i18n.tr("Select View")
    expanded: true
    model: viewModes
    selectedIndex: Math.max(0, viewModes.findIndex(mode => mode.name == keepassrx.viewMode))
    delegate: OptionSelectorDelegate {
        text: modelData.label
        subText: modelData.description
    }
    onDelegateClicked: {
        keepassrx.viewMode = viewModes[index].name;
        chosen();
    }
}

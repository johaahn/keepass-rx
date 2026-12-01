import QtQuick 2.12
import Lomiri.Components 1.3

SettingsItem {
    title: i18n.tr('Show the "Recycle Bin" Group')
    description: i18n.tr('This group contains all the deleted entries')
    control: Switch {
        checked: SettingsBridge.showRecycleBin
        onCheckedChanged: {
            if (checked != SettingsBridge.showRecycleBin) {
                SettingsBridge.showRecycleBin = checked;
            }
        }
    }
}

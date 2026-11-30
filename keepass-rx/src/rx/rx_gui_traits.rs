use gettextrs::{gettext, pgettext};
use qmetaobject::{QMetaType, QString, QVariant, QVariantList, QVariantMap};
use std::collections::HashMap;

use crate::rx::{
    EditValue, EditValues, RxCustomFields, RxEntry, RxFieldName, entropy::PasswordQuality,
};

use super::{RxMetadata, RxValueKeyRef, virtual_hierarchy::RxViewFeature};

fn ui_feature_from_string(qval: &QString) -> RxViewFeature {
    match qval.to_string().as_str() {
        "None" => RxViewFeature::None,
        "DisplayTwoFactorAuth" => RxViewFeature::DisplayTwoFactorAuth,
        _ => panic!("Not a UI feature: {}", qval),
    }
}

fn ui_feature_to_string(ui_feature: &RxViewFeature) -> QString {
    match ui_feature {
        RxViewFeature::None => "None",
        RxViewFeature::DisplayTwoFactorAuth => "DisplayTwoFactorAuth",
    }
    .into()
}

impl QMetaType for RxViewFeature {
    const CONVERSION_FROM_STRING: Option<fn(&QString) -> Self> = Some(ui_feature_from_string);
    const CONVERSION_TO_STRING: Option<fn(&Self) -> QString> = Some(ui_feature_to_string);

    fn to_qvariant(&self) -> QVariant {
        QVariant::from(ui_feature_to_string(self))
    }

    fn from_qvariant(variant: QVariant) -> Option<Self> {
        let qstr = variant.to_qstring();

        if !qstr.is_null() && !qstr.is_empty() {
            Some(ui_feature_from_string(&qstr))
        } else {
            None
        }
    }
}

impl From<QString> for RxFieldName {
    fn from(value: QString) -> Self {
        RxFieldName::from(value.to_string())
    }
}

impl From<&RxEntry> for QVariantMap {
    fn from(value: &RxEntry) -> Self {
        let maybe_insert = |map: &mut HashMap<String, QVariant>,
                            field_name: &str,
                            value: Option<RxValueKeyRef<'_>>| {
            if let Some(rx_val) = value
                && !rx_val.is_hidden_by_default()
            {
                if let Some(rx_val_str) = rx_val.value() {
                    let qval = QString::from(rx_val_str.as_str());
                    map.insert(field_name.into(), qval.into());
                }
            }
        };

        let icon_path = match value.icon_data_url() {
            Some(url) => QString::from(url),
            None => value
                .icon
                .icon_path()
                .map(QString::from)
                .unwrap_or_default(),
        };

        let totp = value.totp();
        let mut map: HashMap<String, QVariant> = HashMap::new();

        map.insert("uuid".into(), QString::from(value.uuid.to_string()).into());

        if let Some(title) = value.title().and_then(|title| title.value()) {
            map.insert("title".into(), QString::from(title.as_str()).into());
        }

        map.insert("hasUsername".into(), value.username().is_some().into());
        map.insert("hasPassword".into(), value.password().is_some().into());
        map.insert("hasUrl".into(), value.url().is_some().into());
        map.insert("hasNotes".into(), value.notes().is_some().into());
        maybe_insert(&mut map, "username", value.username());
        maybe_insert(&mut map, "password", value.password());
        maybe_insert(&mut map, "url", value.url());
        maybe_insert(&mut map, "notes", value.notes());
        if value.password().is_some() {
            let entropy = value.entropy();
            map.insert("entropy".to_string(), QVariant::from(entropy));
            map.insert(
                "entropyQuality".to_string(),
                QString::from(PasswordQuality::from(entropy).to_string()).into(),
            );
        }

        let additional_urls: QVariantList = value
            .additional_urls()
            .map(|(key, url)| {
                let mut item = QVariantMap::default();
                let shown = (!url.is_hidden_by_default()).then(|| url.value()).flatten();
                item.insert("key".into(), QString::from(key).into());
                item.insert("value".into(), QString::from(shown.as_deref().map_or("", |v| v.as_str())).into());
                QVariant::from(item)
            })
            .collect();
        map.insert("additionalUrls".to_string(), additional_urls.into());
        map.insert("iconPath".to_string(), icon_path.into());
        map.insert("iconBuiltin".to_string(), value.icon.is_builtin().into());
        map.insert(
            "customFields".to_string(),
            QVariantMap::from(&value.custom_fields).into(),
        );

        if let Ok(_) = totp {
            map.insert("hasTotp".to_string(), true.into());
        } else {
            map.insert("hasTotp".to_string(), false.into());
        }

        map.into()
    }
}

impl std::fmt::Display for PasswordQuality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // KeePassXC's password widget groups Bad and Poor as "Poor".
            PasswordQuality::Bad | PasswordQuality::Poor => {
                write!(f, "{}", pgettext("Password strength", "Poor"))
            }
            PasswordQuality::Weak => write!(f, "{}", pgettext("Password strength", "Weak")),
            PasswordQuality::Good => write!(f, "{}", pgettext("Password strength", "Good")),
            PasswordQuality::Excellent => {
                write!(f, "{}", pgettext("Password strength", "Excellent"))
            }
        }
    }
}

impl From<RxEntry> for QVariantMap {
    fn from(value: RxEntry) -> QVariantMap {
        QVariantMap::from(&value)
    }
}

impl From<RxEntry> for QVariant {
    fn from(value: RxEntry) -> Self {
        Into::<QVariantMap>::into(value).into()
    }
}

impl From<RxValueKeyRef<'_>> for QVariantMap {
    fn from(value: RxValueKeyRef<'_>) -> Self {
        let mut map = QVariantMap::default();
        map.insert(
            "value".into(),
            value
                .value()
                .map(|v| QString::from(v.as_str()))
                .unwrap_or_default()
                .into(),
        );

        map.insert(
            "isHiddenByDefault".into(),
            value.is_hidden_by_default().into(),
        );

        map
    }
}

impl From<&RxCustomFields> for QVariantMap {
    fn from(value: &RxCustomFields) -> QVariantMap {
        let mut map: HashMap<String, QVariant> = HashMap::new();

        for (key, value) in value.iter() {
            let mut q_val = QVariantMap::default();
            if !value.is_hidden_by_default()
                && let Some(plaintext) = value.value()
            {
                q_val.insert("value".into(), QString::from(plaintext.as_str()).into());
            }
            q_val.insert(
                "isHiddenByDefault".into(),
                value.is_hidden_by_default().into(),
            );
            map.insert(key.to_string(), q_val.into());
        }

        map.into()
    }
}

impl From<RxCustomFields> for QVariantMap {
    fn from(value: RxCustomFields) -> QVariantMap {
        QVariantMap::from(&value)
    }
}

impl From<RxCustomFields> for QVariant {
    fn from(value: RxCustomFields) -> QVariant {
        QVariantMap::from(&value).into()
    }
}

impl From<&RxMetadata> for QVariantMap {
    fn from(value: &RxMetadata) -> Self {
        let mut map = QVariantMap::default();

        // Standard KeePass Settings
        map.insert(
            "recycleBinUuid".into(),
            value
                .recycle_bin_uuid
                .map(|uuid| QString::from(uuid.to_string()))
                .unwrap_or_default()
                .into(),
        );

        // KeePassXC Settings
        map.insert(
            "publicName".into(),
            value
                .name
                .as_ref()
                .map(|val| QString::from(val.as_str()))
                .unwrap_or_default()
                .into(),
        );

        map.insert("publicIcon".into(), value.icon.unwrap_or_default().into());

        map.insert(
            "publicColor".into(),
            value
                .color
                .as_ref()
                .map(|val| QString::from(val.as_str()))
                .unwrap_or_default()
                .into(),
        );

        map
    }
}

impl From<&RxMetadata> for QVariant {
    fn from(value: &RxMetadata) -> Self {
        QVariantMap::from(value).into()
    }
}

const QT_BOOL: i32 = 1;
const QT_VARIANT_MAP: i32 = 8;
const QT_VARIANT_LIST: i32 = 9;

impl From<QVariant> for EditValue {
    fn from(variant: QVariant) -> Self {
        match variant.user_type() {
            QT_BOOL => EditValue::Flag(variant.to_bool()),
            QT_VARIANT_MAP => EditValue::Map(edit_values_from_map(variant.to_qvariantmap())),
            QT_VARIANT_LIST => QVariantList::from_qvariant(variant)
                .map(|items| {
                    EditValue::List(
                        (&items)
                            .into_iter()
                            .map(|item| EditValue::from(item.clone()))
                            .collect(),
                    )
                })
                .unwrap_or(EditValue::List(vec![])),
            _ => EditValue::text(variant.to_qstring().to_string()),
        }
    }
}

impl From<&EditValue> for QVariant {
    fn from(value: &EditValue) -> Self {
        match value {
            EditValue::Text(text) => QString::from(text.as_str()).into(),
            EditValue::Flag(flag) => (*flag).into(),
            EditValue::List(items) => items
                .iter()
                .map(QVariant::from)
                .collect::<QVariantList>()
                .to_qvariant(),
            EditValue::Map(map) => edit_values_to_map(map).to_qvariant(),
        }
    }
}

pub fn edit_values_from_map(map: QVariantMap) -> EditValues {
    (&map)
        .into_iter()
        .map(|(key, value)| (key.to_string(), EditValue::from(value.clone())))
        .collect()
}

pub fn edit_values_to_map(values: &EditValues) -> QVariantMap {
    values
        .iter()
        .map(|(key, value)| (QString::from(key.as_str()), QVariant::from(value)))
        .collect()
}

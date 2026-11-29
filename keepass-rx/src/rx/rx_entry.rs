use crate::crypto::{EncryptedValue, MasterKey};

use super::entropy::calculate_entropy;
use super::icons::{RxIcon, image_data_url};
use super::rx_edit_urls::ordered_url_keys;
use super::rx_otp::is_steam_link;
use chrono::NaiveDateTime;
use anyhow::{Result, anyhow};
use base64::{Engine, prelude::BASE64_STANDARD};
use humanize_duration::Truncate;
use humanize_duration::prelude::DurationExt;
use infer;
use itertools::Itertools;
use keepass::db::{
    Attachment, AttachmentMut, AttachmentRef, CustomDataItem, CustomDataValue, Entry,
    EntryMut, Icon, TOTP as KeePassTOTP, Value,
};
use libsodium_rs::utils::{SecureVec, vec_utils};
use log::warn;
use querystring::querify;
use secrecy::{ExposeSecretMut, SecretBox};
use secstr::SecStr;
use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::atomic::Ordering;
use std::{mem, sync::atomic::AtomicU64};
use totp_rs::{Secret, TOTP};
use uriparse::URI;
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

macro_rules! expose {
    ($masterkey:expr, $secret:expr) => {{
        $secret
            .as_ref()
            .and_then(|secret| secret.value($masterkey))
            .unwrap_or_default()
    }};
}

macro_rules! expose_str {
    ($masterkey:expr, $secret:expr) => {{
        $secret
            .as_ref()
            .and_then(|secret| secret.value($masterkey))
            .unwrap_or_default()
    }};
}

pub(crate) use {expose, expose_str};

// Special field that indicates the entry is a templated entry (e.g.
// credit card, wifi password, etc).
pub(crate) const TEMPLATE_FIELD_NAME: &str = "_etm_template_uuid";

// Fields inserted by other KeePass programs that we do not want to
// show as custom fields. They might be used for other things in the
// app, though.
const FIELDS_TO_HIDE: [&str; 3] = [
    // KeePassXC browser integration (list of URLs)
    "KeePassXC-Browser Settings",
    // Last modified date
    "_LAST_MODIFIED",
    // UUID of a template (e.g. credit card entry), created by
    // KeePassDX.
    TEMPLATE_FIELD_NAME,
];

// Like FIELDS_TO_HIDE, but does a starts_with check to see if the
// value should be hidden.
const WILDCARD_FIELDS_TO_HIDE: [&str; 3] = ["AndroidApp", "KP2A_URL", "KPEX_PASSKEY_"];

pub(crate) fn should_hide_field(field_name: &str) -> bool {
    FIELDS_TO_HIDE.contains(&field_name)
        || WILDCARD_FIELDS_TO_HIDE
            .iter()
            .any(|wildcard| field_name.starts_with(wildcard))
}

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
#[allow(dead_code)]
pub struct RxEntry {
    #[zeroize(skip)]
    pub uuid: Uuid,

    #[zeroize(skip)]
    pub(super) master_key: Rc<MasterKey>,

    /// An entry always has a parent group.
    #[zeroize(skip)]
    pub parent_group: Uuid,

    #[zeroize(skip)]
    pub template_uuid: Option<Uuid>,

    pub(super) title: Option<RxValue>,
    pub(super) username: Option<RxValue>,
    pub(super) password: Option<RxValue>,
    pub(super) notes: Option<RxValue>,
    pub(super) tags: Vec<String>,

    pub custom_fields: RxCustomFields,
    pub attachments: RxAttachments,

    pub(super) url: Option<RxValue>,
    pub(super) raw_otp_value: Option<RxValue>,
    pub(super) is_expired: bool,
    pub(super) additional_urls: Vec<(String, RxValue)>,
    #[zeroize(skip)]
    pub(super) expiry: (bool, NaiveDateTime),

    #[zeroize(skip)]
    pub icon: RxIcon,

    #[zeroize(skip)]
    icon_data_url: OnceCell<Option<String>>,

    #[zeroize(skip)]
    pub(super) entropy: OnceCell<f64>,
}

fn extract_remaining_fields(
    master_key: &MasterKey,
    entry: &mut Entry,
) -> Vec<(String, RxValue)> {
    entry
        .fields
        .drain()
        .flat_map(|(key, value)| match value {
            Value::Protected(mut val) => RxValue::encrypted(master_key, &mut val)
                .ok()
                .map(|rx_val| (key, rx_val)),
            Value::Unprotected(val) => RxValue::try_from(val).ok().map(|rx_val| (key, rx_val)),
        })
        .collect()
}

fn extract_value(
    master_key: &MasterKey,
    entry: &mut Entry,
    field_name: &str,
) -> Option<RxValue> {
    entry
        .fields
        .remove(field_name)
        .and_then(|value| match value {
            Value::Protected(mut val) => RxValue::encrypted(master_key, &mut val).ok(),
            Value::Unprotected(val) => RxValue::try_from(val).ok(),
        })
}

#[allow(dead_code)]
impl RxEntry {
    pub fn new<'db>(
        master_key: &Rc<MasterKey>,
        mut entry: EntryMut<'db>,
        parent_uuid: Uuid,
    ) -> Self {
        let entry_uuid = entry.id().uuid();
        let master_key = master_key.clone();
        let custom_data = mem::take(&mut entry.custom_data);
        entry.fields.retain(|_, value| !value.get().is_empty());

        let title = extract_value(&master_key, &mut entry, "Title");
        let username = extract_value(&master_key, &mut entry, "UserName");
        let password = extract_value(&master_key, &mut entry, "Password");
        let notes = extract_value(&master_key, &mut entry, "Notes");
        let url = extract_value(&master_key, &mut entry, "URL");
        let raw_otp_value = extract_value(&master_key, &mut entry, "otp");
        let additional_urls = ordered_url_keys(entry.fields.keys())
            .into_iter()
            .filter_map(|key| Some((key.clone(), extract_value(&master_key, &mut entry, &key)?)))
            .collect();

        // Template: Extract the _etm_template_uuid field, which
        // points to a template DB entry.
        let template_uuid = extract_value(&master_key, &mut entry, TEMPLATE_FIELD_NAME)
            .and_then(|val| {
                val.value(&master_key)
                    .and_then(|uuid_str| Uuid::from_str(&uuid_str).ok())
            });

        // Icon: Can either be the custom one (provided), or the
        // built-in one, or nothing.
        let rx_icon = match entry.icon().cloned() {
            Some(Icon::BuiltIn(id)) => RxIcon::Builtin(id),
            Some(Icon::Custom(id)) => entry
                .custom_icon_mut()
                .as_ref()
                .map(|icon| RxIcon::Image {
                    uuid: id.uuid(),
                    data: icon.data.clone(),
                })
                .unwrap_or(RxIcon::None),
            _ => RxIcon::None,
        };

        // Expiration: self-explanatory.
        let is_expired = entry.times.expires == Some(true)
            && entry.times.expiry <= keepass::db::Times::now();

        // Has to come after the above, otherwise those fields end up
        // in the custom fields.
        let remaining_fields = extract_remaining_fields(&master_key, &mut entry);
        let mut remaining_fields = RxCustomFields::from_vec(&master_key, remaining_fields);
        let mut custom_fields = RxCustomFields::from_custom_data(&master_key, custom_data);
        custom_fields.append(&mut remaining_fields);

        let attachments =
            RxAttachments::from_entry(&master_key, &mut entry).unwrap_or_else(|err| {
                warn!("Unable to parse attachments: {}", err);
                RxAttachments::empty(&master_key)
            });

        Self {
            uuid: entry_uuid,
            master_key: master_key,
            parent_group: parent_uuid,
            template_uuid: template_uuid,
            title: title,
            username: username,
            password: password,
            notes: notes,
            custom_fields: custom_fields,
            attachments: attachments,
            url: url,
            raw_otp_value: raw_otp_value,
            is_expired,
            additional_urls,
            expiry: (entry.times.expires == Some(true), entry.times.expiry),
            icon: rx_icon,
            icon_data_url: OnceCell::new(),
            tags: mem::take(&mut entry.tags),
            entropy: OnceCell::new(),
        }
    }

    pub fn username(&self) -> Option<RxValueKeyRef<'_>> {
        self.username
            .as_ref()
            .map(|v| RxValueKeyRef::new(v, &self.master_key))
    }

    pub fn password(&self) -> Option<RxValueKeyRef<'_>> {
        self.password
            .as_ref()
            .map(|p| RxValueKeyRef::new(p, &self.master_key))
    }

    pub fn title(&self) -> Option<RxValueKeyRef<'_>> {
        self.title
            .as_ref()
            .map(|t| RxValueKeyRef::new(t, &self.master_key))
    }

    pub fn url(&self) -> Option<RxValueKeyRef<'_>> {
        self.url
            .as_ref()
            .map(|u| RxValueKeyRef::new(u, &self.master_key))
    }

    pub fn notes(&self) -> Option<RxValueKeyRef<'_>> {
        self.notes
            .as_ref()
            .map(|n| RxValueKeyRef::new(n, &self.master_key))
    }

    pub fn additional_urls(&self) -> impl Iterator<Item = (&str, RxValueKeyRef<'_>)> {
        self.additional_urls
            .iter()
            .map(|(key, value)| (key.as_str(), RxValueKeyRef::new(value, &self.master_key)))
    }

    fn additional_url(&self, name: &str) -> Option<RxValueKeyRef<'_>> {
        self.additional_urls().find(|(key, _)| *key == name).map(|(_, value)| value)
    }

    pub fn tags(&self) -> &[String] {
        self.tags.as_slice()
    }

    pub fn raw_otp_value(&self) -> Option<RxValueKeyRef<'_>> {
        self.raw_otp_value
            .as_ref()
            .map(|t| RxValueKeyRef::new(t, &self.master_key))
    }

    pub(super) fn master_key(&self) -> &MasterKey {
        &self.master_key
    }

    pub fn get_field_value(&self, field_name: &RxFieldName) -> Option<RxValueKeyRef<'_>> {
        match field_name {
            RxFieldName::Username => self
                .username
                .as_ref()
                .map(|val| RxValueKeyRef::new(val, &self.master_key)),
            RxFieldName::Password => self
                .password
                .as_ref()
                .map(|val| RxValueKeyRef::new(val, &self.master_key)),
            RxFieldName::Url => self
                .url
                .as_ref()
                .map(|val| RxValueKeyRef::new(val, &self.master_key)),
            RxFieldName::Title => self
                .title
                .as_ref()
                .map(|val| RxValueKeyRef::new(val, &self.master_key)),
            RxFieldName::CustomField(name) => {
                self.custom_fields
                    .data
                    .iter()
                    .find_map(|(key, value, _)| match key == name {
                        true => Some(RxValueKeyRef::new(value, &self.master_key)),
                        false => None,
                    })
                    .or_else(|| self.additional_url(name))
            }
        }
    }

    pub fn has_tags(&self) -> bool {
        self.tags.len() > 0
    }

    pub fn is_expired(&self) -> bool {
        self.is_expired
    }

    pub fn entropy(&self) -> f64 {
        *self.entropy.get_or_init(|| {
            let mut maybe_pw = self.password().and_then(|val| val.value_secure());

            let entropy = maybe_pw
                .as_ref()
                .map(|pw| calculate_entropy(pw))
                .transpose()
                .map(|res| res.unwrap_or(0.0));

            if let Some(pw) = maybe_pw.as_mut() {
                pw.zeroize();
            }

            match entropy {
                Ok(ent) => ent,
                Err(err) => {
                    warn!("Could not calculate entropy: {}", err);
                    warn!("Defaulting to 0.0 bits");
                    0.0
                }
            }
        })
    }

    pub fn is_password_weak(&self) -> bool {
        self.password().is_some() && self.entropy() < 75.0
    }

    pub fn has_otp(&self) -> bool {
        self.raw_otp_value.is_some()
    }

    pub fn has_steam_otp(&self) -> bool {
        is_steam_link(&expose!(&self.master_key, self.raw_otp_value))
    }

    pub fn steam_otp_digits(&self) -> Result<String> {
        if !self.has_steam_otp() {
            return Err(anyhow!("Not a Steam OTP entry"));
        }

        let raw_otp = expose_str!(&self.master_key, self.raw_otp_value);
        let uri = URI::try_from(raw_otp.as_str())?;

        let query = uri
            .query()
            .ok_or(anyhow!("No querystring for Steam OTP entry"))?;

        let query_values = querify(query);

        let secret = query_values
            .into_iter()
            .find_map(|(key, value)| match key {
                "secret" => Some(value.to_string()),
                _ => None,
            })
            .ok_or(anyhow!("No Steam secret in OTP"))?;

        let steam_otp_code =
            TOTP::new_steam(Secret::Encoded(secret).to_bytes()?).generate_current()?;

        Ok(steam_otp_code)
    }

    pub fn totp(&self) -> Result<RxTotp> {
        let otp =
            KeePassTOTP::from_str(expose_str!(&self.master_key, self.raw_otp_value).as_str())?;

        let otp_code = otp.value_now()?;

        let otp_digits = match self.has_steam_otp() {
            true => self.steam_otp_digits()?,
            false => otp_code.code,
        };

        let otp_valid_for = format!("{}", otp_code.valid_for.human(Truncate::Second));

        Ok(RxTotp {
            code: otp_digits,
            valid_for: otp_valid_for,
        })
    }

    pub fn icon_data_url(&self) -> Option<&str> {
        if let RxIcon::Image { ref data, .. } = self.icon {
            self.icon_data_url
                .get_or_init(|| image_data_url(data))
                .as_deref()
        } else {
            None
        }
    }
}

#[derive(Clone)]
pub struct RxValueKeyRef<'a>(Cow<'a, RxValue>, &'a MasterKey);

impl<'a> RxValueKeyRef<'a> {
    pub fn new<V>(value: V, key: &'a MasterKey) -> Self
    where
        V: Into<Cow<'a, RxValue>>,
    {
        Self(value.into(), key)
    }

    #[inline]
    fn inner_ref(&self) -> &RxValue {
        self.0.as_ref()
    }

    #[inline]
    fn key_ref(&self) -> &'a MasterKey {
        self.1
    }

    pub fn value(&self) -> Option<Zeroizing<String>> {
        self.inner_ref().value(self.key_ref()).map(Zeroizing::new)
    }

    pub fn value_secure(&self) -> Option<SecureVec<u8>> {
        self.inner_ref().value_secure(self.key_ref())
    }

    pub fn is_hidden_by_default(&self) -> bool {
        self.inner_ref().is_hidden_by_default()
    }

    pub fn totp_value(&self) -> Option<&RxTotp> {
        self.inner_ref().totp_value()
    }
}

impl<'a> From<RxValue> for Cow<'a, RxValue> {
    fn from(value: RxValue) -> Self {
        Cow::Owned(value)
    }
}

impl<'a> From<&'a RxValue> for Cow<'a, RxValue> {
    fn from(value: &'a RxValue) -> Self {
        Cow::Borrowed(value)
    }
}

/// Not Sync or Send, because of SecureVec using *mut u8.
#[derive(Default, ZeroizeOnDrop, Clone)]
pub enum RxValue {
    /// Fully hidden by default. Used for passwords etc.
    Protected(EncryptedValue),

    /// Not hidden by default, but we don't want to leak the metadata
    /// in memory if possible.
    Sensitive(SecureVec<u8>),

    /// Regular value not hidden or treated specially by memory
    /// protection.
    Unprotected(String),

    /// Unprotected, used when generating a TOTP value for the given moment.
    CurrentTotp(RxTotp),

    #[default]
    Unsupported,
}

impl Zeroize for RxValue {
    fn zeroize(&mut self) {
        match self {
            RxValue::Protected(encrypted_value) => encrypted_value.zeroize(),
            RxValue::Sensitive(val) => val.zeroize(),
            RxValue::Unprotected(val) => val.zeroize(),
            _ => (),
        }
    }
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub trait SecretBytes {
    fn secret_bytes(&self) -> &[u8];
}

impl SecretBytes for String {
    fn secret_bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl SecretBytes for Vec<u8> {
    fn secret_bytes(&self) -> &[u8] {
        self.as_slice()
    }
}

impl RxValue {
    pub fn from_attachment(
        master_key: &MasterKey,
        attachment: &mut AttachmentMut<'_>,
    ) -> Result<Self> {
        match attachment.data {
            Value::Protected(ref mut val) => Self::encrypted(master_key, val),
            Value::Unprotected(ref mut val) => {
                let mut secure_vec = vec_utils::secure_vec::<u8>(val.len())?;
                secure_vec.copy_from_slice(&val);
                val.zeroize();
                Ok(Self::Sensitive(secure_vec))
            }
        }
    }

    pub fn encrypted<V>(master_key: &MasterKey, value: &mut SecretBox<V>) -> Result<Self>
    where
        V: SecretBytes + Zeroize,
    {
        let value_unsecure = value.expose_secret_mut();
        let bytes = value_unsecure.secret_bytes();

        let mut secure_vec = vec_utils::secure_vec::<u8>(bytes.len())?;
        secure_vec.copy_from_slice(bytes);

        value_unsecure.zeroize();
        value.zeroize();

        let encrypted_value = EncryptedValue::new(
            master_key,
            ID_COUNTER.fetch_add(1, Ordering::SeqCst),
            secure_vec,
        )?;

        Ok(Self::Protected(encrypted_value))
    }

    pub fn is_hidden_by_default(&self) -> bool {
        match self {
            RxValue::Protected(_) | RxValue::Sensitive(_) => true,
            _ => false,
        }
    }

    pub fn value(&self, master_key: &MasterKey) -> Option<String> {
        use RxValue::*;
        match self {
            Protected(val) => val
                .expose(master_key)
                .map(|val| std::str::from_utf8(&val).ok().map(|v| v.to_string()))
                .ok()
                .flatten(),
            Sensitive(val) => std::str::from_utf8(&val).ok().map(|v| v.to_string()),
            Unprotected(value) => Some(value.clone()),
            _ => None,
        }
    }

    pub fn value_secure(&self, master_key: &MasterKey) -> Option<SecureVec<u8>> {
        use RxValue::*;
        match self {
            Protected(val) => val.expose(master_key).ok(),
            Sensitive(val) => Some(val.clone()),
            Unprotected(value) => match vec_utils::secure_vec::<u8>(value.len()).ok() {
                Some(mut buf) => {
                    buf.copy_from_slice(value.as_bytes());
                    Some(buf)
                }
                None => None,
            },
            _ => None,
        }
    }

    pub fn totp_value(&self) -> Option<&RxTotp> {
        match self {
            RxValue::CurrentTotp(totp) => Some(totp),
            _ => None,
        }
    }
}

impl std::fmt::Display for RxValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RxValue::Protected(_) | RxValue::Sensitive(_) => write!(f, "**SECRET**"),
            RxValue::Unprotected(value) => write!(f, "{}", value),
            _ => write!(f, "<unsupported value>"),
        }
    }
}

impl std::fmt::Debug for RxValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RxValue::Protected(_) | RxValue::Sensitive(_) => write!(f, "**SECRET**"),
            RxValue::Unprotected(value) => write!(f, "{}", value),
            _ => write!(f, "<unsupported value>"),
        }
    }
}

// impl TryFrom<SecStr> for RxValue {
//     type Error = anyhow::Error;
//     fn try_from(mut value: SecStr) -> std::result::Result<Self, Self::Error> {
//         let value_unsecure = value.unsecure();
//         let mut secure_vec = vec_utils::secure_vec::<u8>(value_unsecure.len())?;
//         secure_vec.copy_from_slice(&value_unsecure);
//         value.zero_out();
//         Ok(RxValue::Protected(secure_vec))
//     }
// }

impl TryFrom<String> for RxValue {
    type Error = anyhow::Error;
    fn try_from(value: String) -> std::result::Result<Self, Self::Error> {
        Ok(RxValue::Unprotected(value))
    }
}

#[derive(Zeroize, Default, Clone)]
pub struct RxTotp {
    pub code: String,
    pub valid_for: String,
}

#[derive(Clone, PartialEq)]
pub enum RxFieldName {
    Title,
    Username,
    Password,
    Url,
    CustomField(String),
}

impl ToString for RxFieldName {
    fn to_string(&self) -> String {
        match self {
            RxFieldName::Username => "Username".to_string(),
            RxFieldName::Password => "Password".to_string(),
            RxFieldName::Title => "Title".to_string(),
            RxFieldName::Url => "URL".to_string(),
            RxFieldName::CustomField(name) => name.to_owned(),
        }
    }
}

impl From<String> for RxFieldName {
    fn from(value: String) -> Self {
        match value.to_lowercase().as_ref() {
            "username" => RxFieldName::Username,
            "password" => RxFieldName::Password,
            "title" => RxFieldName::Title,
            "url" => RxFieldName::Url,
            _ => RxFieldName::CustomField(value),
        }
    }
}

#[derive(Clone)]
pub struct RxAttachments {
    master_key: Rc<MasterKey>,
    attachments: HashMap<String, RxValue>,
}

impl Zeroize for RxAttachments {
    fn zeroize(&mut self) {
        let mut keys: Vec<_> = self.attachments.keys().cloned().collect();

        for name in &keys {
            if let Some((mut key, mut value)) = self.attachments.remove_entry(name) {
                key.zeroize();
                value.zeroize();
            }
        }

        keys.zeroize();
    }
}

impl RxAttachments {
    pub fn empty(master_key: &Rc<MasterKey>) -> Self {
        Self {
            master_key: master_key.clone(),
            attachments: HashMap::new(),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &RxValue)> {
        self.attachments.iter()
    }

    pub fn get(&self, name: &str) -> Option<&RxValue> {
        self.attachments.get(name)
    }

    pub fn from_entry<'db>(
        master_key: &Rc<MasterKey>,
        entry: &mut EntryMut<'db>,
    ) -> Result<Self> {
        let named_attachments: Vec<_> = entry
            .as_ref()
            .attachments_named()
            .map(|(name, att)| (name.to_owned(), att.id()))
            .collect();

        let mapped: HashMap<String, RxValue> = named_attachments
            .into_iter()
            .map(|(name, att_id)| {
                let mut att = entry
                    .attachment_mut(att_id)
                    .expect("No mutable attachment found!");
                RxValue::from_attachment(master_key, &mut att).map(|value| (name, value))
            })
            .try_collect()?;

        Ok(Self {
            master_key: master_key.clone(),
            attachments: mapped,
        })
    }
}

#[derive(Zeroize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RxFieldSource {
    Field,
    CustomData,
}

#[derive(Zeroize, ZeroizeOnDrop, Clone)]
pub struct RxCustomFields {
    #[zeroize(skip)]
    master_key: Rc<MasterKey>,
    data: Vec<(String, RxValue, RxFieldSource)>,
}

impl RxCustomFields {
    fn from_vec(master_key: &Rc<MasterKey>, value: Vec<(String, RxValue)>) -> Self {
        let custom_fields: Vec<_> = value
            .into_iter()
            .flat_map(|(key, item)| {
                if !should_hide_field(&key.as_ref()) {
                    Some((key, item, RxFieldSource::Field))
                } else {
                    None
                }
            })
            .collect();

        Self {
            master_key: master_key.clone(),
            data: custom_fields,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, RxValueKeyRef<'_>)> {
        self.data
            .iter()
            .map(|(key, value, _)| (key, RxValueKeyRef::new(value, &self.master_key)))
    }

    pub fn iter_sourced(
        &self,
    ) -> impl Iterator<Item = (&String, RxValueKeyRef<'_>, RxFieldSource)> {
        self.data.iter().map(|(key, value, source)| {
            (key, RxValueKeyRef::new(value, &self.master_key), *source)
        })
    }

    fn from_custom_data(
        master_key: &Rc<MasterKey>,
        value: HashMap<String, CustomDataItem>,
    ) -> Self {
        let custom_fields: Vec<_> = value
            .into_iter()
            .flat_map(|(key, item)| {
                if !should_hide_field(&key.as_ref()) {
                    item.value.and_then(|value| match value {
                        CustomDataValue::String(val) => RxValue::try_from(val)
                            .ok()
                            .map(|secret| (key, secret, RxFieldSource::CustomData)),
                        _ => None,
                    })
                } else {
                    None
                }
            })
            .collect();

        Self {
            master_key: master_key.clone(),
            data: custom_fields,
        }
    }

    pub fn append(&mut self, other: &mut RxCustomFields) {
        self.data.append(&mut other.data);
    }
}

//! The value map keys for URLs, tags, expiry, two-factor settings, icon and
//! attachments, in both directions.

use std::collections::HashMap;

use chrono::{Duration, NaiveDateTime, Utc};
use gettextrs::gettext;
use uuid::Uuid;

use crate::crypto::MasterKey;
use crate::crypto::locking::SecretText;

use super::icons::{RxIcon, image_data_url, to_builtin_icon};
use super::rx_db::RxDatabase;
use super::rx_edit::{EditError, EditProblem, RxEntryEdit};
use super::rx_edit_extras::{RxExpiryEdit, expiry_text, parse_tags};
use super::rx_edit_files::{EditFiles, RxAttachmentAdd, RxIconEdit};
use super::rx_edit_values::{EditValue, EditValues};
use super::rx_entry::{RxEntry, RxValue};
use super::rx_otp::{RxOtpAlgorithm, RxOtpEdit, RxOtpKind, otp_code};

fn invalid(reason: impl Into<String>) -> EditError {
    EditError::Invalid(reason.into())
}

pub(super) fn text_of<'a>(map: &'a EditValues, key: &str) -> Option<&'a str> {
    match map.get(key) {
        Some(EditValue::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

fn flag_of(map: &EditValues, key: &str) -> Option<bool> {
    match map.get(key) {
        Some(EditValue::Flag(flag)) => Some(*flag),
        _ => None,
    }
}

pub(super) fn map_of<'a>(value: &'a EditValue, what: &str) -> Result<&'a EditValues, EditError> {
    match value {
        EditValue::Map(map) => Ok(map),
        _ => Err(invalid(format!("{what} is not a map"))),
    }
}

fn t(text: impl Into<String>) -> EditValue {
    EditValue::text(text)
}

/// The size in bytes and the media type of a file.
pub fn file_facts(bytes: &[u8]) -> (usize, String) {
    let mime = infer::get(bytes)
        .map(|kind| kind.mime_type().to_string())
        .or_else(|| std::str::from_utf8(bytes).ok().map(|_| "text/plain".into()))
        .unwrap_or_else(|| "application/octet-stream".into());
    (bytes.len(), mime)
}

fn attachment_facts(value: &RxValue, master_key: &MasterKey) -> (usize, String) {
    match value {
        RxValue::Sensitive(bytes) => file_facts(bytes),
        RxValue::Unprotected(text) => file_facts(text.as_bytes()),
        _ => value
            .value_secure(master_key)
            .as_deref()
            .map(file_facts)
            .unwrap_or_default(),
    }
}

/// The picked file for a token. Without files the token is not looked up,
/// which is how the page's problem check runs.
fn picked(
    files: Option<&EditFiles>,
    row: &EditValues,
) -> Result<Option<secstr::SecStr>, EditError> {
    let (Some(files), Some(token)) = (files, text_of(row, "token")) else {
        return Ok(None);
    };
    files
        .get(token)
        .cloned()
        .map(Some)
        .ok_or_else(|| invalid(gettext("A picked file is no longer available, pick it again")))
}

fn otp_edit(map: &EditValues) -> Result<RxOtpEdit, EditError> {
    if flag_of(map, "present") == Some(false) {
        return Ok(RxOtpEdit::removal());
    }
    let text = |key: &str| text_of(map, key).unwrap_or_default();
    let mut otp = RxOtpEdit::new(text("issuer"), text("account"));
    otp.secret = SecretText::from(text("secret"));
    otp.kind = RxOtpKind::parse(text("kind")).unwrap_or_default();
    otp.algorithm = RxOtpAlgorithm::parse(text("algorithm")).unwrap_or_default();
    otp.digits = text("digits").parse().map_err(|_| invalid("bad OTP digits"))?;
    otp.period = text("period").parse().map_err(|_| invalid("bad OTP period"))?;
    Ok(otp)
}

pub(super) fn icon_edit(map: &EditValues, files: Option<&EditFiles>) -> Result<RxIconEdit, EditError> {
    let id = text_of(map, "id").unwrap_or_default();
    match text_of(map, "kind").unwrap_or_default() {
        "builtin" => id.parse().map(RxIconEdit::Builtin).map_err(|_| invalid("bad icon")),
        "custom" => Uuid::parse_str(id).map(RxIconEdit::Existing).map_err(|_| invalid("bad icon")),
        "new" => picked(files, map).map(RxIconEdit::New),
        kind => Err(invalid(format!("unknown icon kind {kind:?}"))),
    }
}

impl RxEntryEdit {
    /// Reads the keys this module owns into the edit.
    pub(super) fn read_extra_values(
        &mut self,
        values: &EditValues,
        files: Option<&EditFiles>,
    ) -> Result<(), EditError> {
        if let Some(EditValue::List(urls)) = values.get("urls") {
            let mut urls = urls.iter().map(|url| match url {
                EditValue::Text(url) => Ok(url.clone()),
                _ => Err(invalid("URL is not text")),
            });
            self.url = urls.next().transpose()?.unwrap_or_default();
            self.additional_urls = Some(urls.collect::<Result<_, _>>()?);
        }
        self.tags = text_of(values, "tags").map(parse_tags);
        if let Some(expires) = flag_of(values, "expires") {
            let time = text_of(values, "expiryTime").unwrap_or_default();
            let expiry = RxExpiryEdit::parse(expires, time);
            self.expiry = Some(expiry.ok_or_else(|| invalid("bad expiry time"))?);
        }
        if let Some(otp) = values.get("otp") {
            self.otp = Some(otp_edit(map_of(otp, "otp")?)?);
        }
        if let Some(icon) = values.get("icon") {
            self.icon = Some(icon_edit(map_of(icon, "icon")?, files)?);
        }
        let rows = match values.get("attachments") {
            Some(EditValue::List(rows)) => rows.as_slice(),
            _ => &[],
        };
        for row in rows {
            let row = map_of(row, "attachment")?;
            let name = text_of(row, "name").unwrap_or_default().to_string();
            match text_of(row, "state").unwrap_or_default() {
                "removed" => self.removed_attachments.push(name),
                "added" => self.added_attachments.push(RxAttachmentAdd {
                    name,
                    data: picked(files, row)?,
                }),
                _ => {}
            }
        }
        Ok(())
    }

    /// Writes the keys this module owns over the entry's values, so a
    /// restored draft shows its changes.
    pub(super) fn extra_values_over(&self, values: &mut EditValues) {
        if let Some(urls) = &self.additional_urls {
            let all = std::iter::once(&self.url).chain(urls);
            values.insert("urls".into(), EditValue::List(all.map(|u| t(u.as_str())).collect()));
        }
        if let Some(tags) = &self.tags {
            values.insert("tags".into(), t(tags.join(", ")));
        }
        if let Some(expiry) = &self.expiry {
            values.insert("expires".into(), EditValue::Flag(expiry.expires));
            if let Some(time) = chrono::DateTime::from_timestamp(expiry.time, 0) {
                values.insert("expiryTime".into(), t(expiry_text(time.naive_utc())));
            }
        }
        if let Some(otp) = &self.otp {
            values.insert("otp".into(), marked_edited(otp_values(Some(otp), false)));
        }
        if let Some(icon) = &self.icon {
            let icon = edited_icon_values(icon, values.get("customIcons"));
            values.insert("icon".into(), marked_edited(icon));
        }
        self.attachments_over(values);
    }

    fn attachments_over(&self, values: &mut EditValues) {
        let mut rows = match values.remove("attachments") {
            Some(EditValue::List(rows)) => rows,
            _ => Vec::new(),
        };
        for row in &mut rows {
            if let EditValue::Map(map) = row
                && text_of(map, "name").is_some_and(|name| self.removed_attachments.iter().any(|r| r == name))
            {
                map.insert("state".into(), t("removed"));
            }
        }
        rows.extend(self.added_attachments.iter().map(|added| {
            let (size, mime) = added
                .data
                .as_ref()
                .map(|data| file_facts(data.unsecure()))
                .unwrap_or((0, String::new()));
            EditValue::Map(HashMap::from([
                ("name".into(), t(added.name.as_str())),
                ("size".into(), t(size.to_string())),
                ("mimeType".into(), t(mime)),
                ("state".into(), t("added")),
            ]))
        }));
        values.insert("attachments".into(), EditValue::List(rows));
    }
}

/// Marks a value a restored draft changed, so the page sends it again.
fn marked_edited(mut value: EditValue) -> EditValue {
    if let EditValue::Map(map) = &mut value {
        map.insert("edited".into(), EditValue::Flag(true));
    }
    value
}

fn otp_values(otp: Option<&RxOtpEdit>, unreadable: bool) -> EditValue {
    let present = otp.is_some_and(|otp| !otp.remove) || unreadable;
    let defaults = RxOtpEdit::new("", "");
    let otp = otp.unwrap_or(&defaults);
    EditValue::Map(HashMap::from([
        ("present".into(), EditValue::Flag(present)),
        ("unreadable".into(), EditValue::Flag(unreadable)),
        ("secret".into(), EditValue::Text(otp.secret.clone())),
        ("kind".into(), t(otp.kind.as_str())),
        ("digits".into(), t(otp.digits.to_string())),
        ("period".into(), t(otp.period.to_string())),
        ("algorithm".into(), t(otp.algorithm.as_str())),
        ("issuer".into(), t(otp.issuer.as_str())),
        ("account".into(), t(otp.account.as_str())),
    ]))
}

pub(super) fn icon_values(kind: &str, id: String, path: Option<String>) -> EditValue {
    EditValue::Map(HashMap::from([
        ("kind".into(), t(kind)),
        ("id".into(), t(id)),
        ("path".into(), t(path.unwrap_or_default())),
    ]))
}

fn edited_icon_values(icon: &RxIconEdit, custom: Option<&EditValue>) -> EditValue {
    match icon {
        RxIconEdit::Builtin(id) => icon_values("builtin", id.to_string(), to_builtin_icon(*id)),
        RxIconEdit::Existing(uuid) => {
            let path = match custom {
                Some(EditValue::List(icons)) => icons.iter().find_map(|icon| match icon {
                    EditValue::Map(map) if text_of(map, "uuid") == Some(&uuid.to_string()) => {
                        text_of(map, "path").map(str::to_string)
                    }
                    _ => None,
                }),
                _ => None,
            };
            icon_values("custom", uuid.to_string(), path)
        }
        RxIconEdit::New(data) => icon_values(
            "new",
            String::new(),
            data.as_ref().and_then(|data| image_data_url(data.unsecure())),
        ),
    }
}

/// The problems of the attachment rows: a blank name, or a name another
/// row has.
pub fn attachment_problems(values: &EditValues) -> Vec<EditProblem> {
    let Some(EditValue::List(rows)) = values.get("attachments") else {
        return Vec::new();
    };
    let mut names: Vec<&str> = Vec::new();
    let mut problems = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let EditValue::Map(row) = row else { continue };
        let name = text_of(row, "name").unwrap_or_default();
        let state = text_of(row, "state").unwrap_or_default();
        if state == "removed" {
            continue;
        }
        let message = if name.trim().is_empty() {
            gettext("The attachment needs a name")
        } else if names.contains(&name) {
            gettext("Attachment {} already exists").replace("{}", name)
        } else {
            names.push(name);
            continue;
        };
        problems.push(EditProblem {
            part: "attachment",
            index: Some(index),
            message,
        });
    }
    problems
}

fn default_expiry() -> NaiveDateTime {
    (Utc::now() + Duration::days(365)).naive_utc()
}

/// The values this module owns for an entry that does not exist yet.
pub(super) fn blank_extra_values(values: &mut EditValues) {
    let icon = icon_values("builtin", "0".into(), to_builtin_icon(0));
    values.extend([
        ("urls".into(), EditValue::List(vec![t("")])),
        ("tags".into(), t("")),
        ("expires".into(), EditValue::Flag(false)),
        ("expiryTime".into(), t(expiry_text(default_expiry()))),
        ("otp".into(), otp_values(None, false)),
        ("icon".into(), icon),
        ("attachments".into(), EditValue::List(Vec::new())),
    ]);
}

impl RxEntry {
    pub(super) fn extra_edit_values(&self, values: &mut EditValues) {
        let value = |v: Option<super::rx_entry::RxValueKeyRef<'_>>| {
            v.and_then(|v| v.value()).map(|v| v.to_string()).unwrap_or_default()
        };
        let urls = std::iter::once(value(self.url()))
            .chain(self.additional_urls().map(|(_, url)| value(Some(url))))
            .map(t)
            .collect();
        values.insert("urls".into(), EditValue::List(urls));
        values.insert("tags".into(), t(self.tags().join(", ")));

        let (expires, time) = self.expiry;
        let time = match expires {
            true => time,
            false => default_expiry(),
        };
        values.insert("expires".into(), EditValue::Flag(expires));
        values.insert("expiryTime".into(), t(expiry_text(time)));

        let link = self.raw_otp_value().and_then(|v| v.value());
        let mut otp = link.as_deref().and_then(|link| RxOtpEdit::split(link));
        let unreadable = link.is_some() && otp.is_none();
        if let Some(otp) = &mut otp
            && otp.issuer.is_empty()
        {
            otp.issuer = value(self.title());
        }
        let mut otp_map = otp_values(otp.as_ref(), unreadable);
        if otp.is_none()
            && let EditValue::Map(map) = &mut otp_map
        {
            map.insert("issuer".into(), t(value(self.title())));
            map.insert("account".into(), t(value(self.username())));
        }
        values.insert("otp".into(), otp_map);

        let icon = match &self.icon {
            RxIcon::Builtin(id) => icon_values("builtin", id.to_string(), to_builtin_icon(*id)),
            RxIcon::Image { uuid, .. } => icon_values(
                "custom",
                uuid.to_string(),
                self.icon_data_url().map(str::to_string),
            ),
            RxIcon::None => icon_values("builtin", "0".into(), to_builtin_icon(0)),
        };
        values.insert("icon".into(), icon);

        let attachments = self
            .attachments
            .iter()
            .map(|(name, data)| {
                let (size, mime) = attachment_facts(data, self.master_key());
                EditValue::Map(HashMap::from([
                    ("name".into(), t(name.as_str())),
                    ("size".into(), t(size.to_string())),
                    ("mimeType".into(), t(mime)),
                    ("state".into(), t("kept")),
                ]))
            })
            .collect();
        values.insert("attachments".into(), EditValue::List(attachments));
    }
}

/// The custom icons of the database, for the icon of a restored draft.
pub fn custom_icon_values(db: &RxDatabase) -> EditValue {
    let icons = db.custom_icons().map(|(uuid, path)| {
        EditValue::Map(HashMap::from([
            ("uuid".into(), t(uuid.to_string())),
            ("path".into(), t(path)),
        ]))
    });
    EditValue::List(icons.collect())
}

/// The current code for two-factor settings, or for a pasted
/// `otpauth://` link together with the settings it holds.
pub fn otp_preview(values: &EditValues) -> EditValues {
    let otp = match text_of(values, "link") {
        Some(link) => RxOtpEdit::split(link.trim())
            .ok_or_else(|| gettext("This is not a two-factor link the app can read")),
        None => otp_edit(values).map_err(|err| err.to_string()),
    };
    let code = otp.and_then(|otp| {
        let link = otp.link()?;
        let (code, valid_for) = otp_code(&link).map_err(|err| err.to_string())?;
        Ok((otp, code, valid_for))
    });
    match code {
        Ok((otp, code, valid_for)) => HashMap::from([
            ("ok".into(), EditValue::Flag(true)),
            ("code".into(), t(code)),
            ("validFor".into(), t(valid_for.to_string())),
            ("settings".into(), otp_values(Some(&otp), false)),
        ]),
        Err(error) => HashMap::from([
            ("ok".into(), EditValue::Flag(false)),
            ("error".into(), t(error)),
        ]),
    }
}

use std::collections::HashSet;
use std::fmt;

use gettextrs::gettext;
use keepass::db::{
    Database, Entry, EntryId, EntryMut, EntryTrack, GroupId, History, Times, Value,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::crypto::constant_time_eq;
use crate::crypto::locking::SecretText;

use super::rx_delete::{RxEntryDelete, RxEntryRestore};
use super::rx_edit_extras::{RxExpiryEdit, apply_expiry, apply_tags, expiry_matches};
use super::rx_edit_files::{
    RxAttachmentAdd, RxIconEdit, apply_attachments, apply_icon, attachments_match,
    check_attachments, icon_matches, resolve_icon,
};
use super::rx_edit_urls::{apply_urls, split_urls, urls_match};
use super::rx_entry::should_hide_field;
use super::rx_otp::RxOtpEdit;
use super::save::SaveError;

const TITLE: &str = "Title";
const USERNAME: &str = "UserName";
const PASSWORD: &str = "Password";
const URL: &str = "URL";
const NOTES: &str = "Notes";
const OTP: &str = "otp";

const STANDARD_KEYS: [&str; 6] = [TITLE, USERNAME, PASSWORD, URL, NOTES, OTP];

#[derive(Clone, Serialize, Deserialize)]
pub enum RxEdit {
    UpdateEntry(Box<RxEntryEdit>),
    DeleteEntry(RxEntryDelete),
    RestoreEntry(RxEntryRestore),
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct RxEntryEdit {
    pub uuid: Uuid,
    /// The group to create the entry in. None edits an existing entry.
    #[serde(default)]
    pub new_in: Option<Uuid>,
    pub title: SecretText,
    pub username: SecretText,
    #[serde(default)]
    pub password: Option<SecretText>,
    pub url: SecretText,
    pub notes: SecretText,
    pub custom_fields: Vec<RxFieldEdit>,
    pub removed_fields: Vec<String>,
    /// The URLs after the first one. None leaves them as they are.
    #[serde(default)]
    pub additional_urls: Option<Vec<SecretText>>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub expiry: Option<RxExpiryEdit>,
    #[serde(default)]
    pub otp: Option<RxOtpEdit>,
    #[serde(default)]
    pub icon: Option<RxIconEdit>,
    #[serde(default)]
    pub added_attachments: Vec<RxAttachmentAdd>,
    #[serde(default)]
    pub removed_attachments: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct RxFieldEdit {
    pub original_name: Option<String>,
    pub name: String,
    #[serde(default)]
    pub value: Option<SecretText>,
    pub protected: bool,
}

impl RxFieldEdit {
    fn stored_name(&self) -> &str {
        self.original_name.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditProblem {
    /// The edit page row the problem belongs to: "field" for a custom
    /// field, "otp" or "attachment".
    pub part: &'static str,
    pub index: Option<usize>,
    pub message: String,
}

#[derive(Debug)]
pub enum EditError {
    EntryNotFound(Uuid),
    GroupNotFound(Uuid),
    Invalid(String),
    Mismatch(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::EntryNotFound(uuid) => write!(f, "Entry {uuid} not found"),
            EditError::GroupNotFound(uuid) => write!(f, "Group {uuid} not found"),
            EditError::Invalid(reason) => write!(f, "Invalid edit: {reason}"),
            EditError::Mismatch(reason) => write!(f, "Edit verification failed: {reason}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<EditError> for SaveError {
    fn from(err: EditError) -> Self {
        SaveError::Edit(err.to_string())
    }
}

impl RxEdit {
    pub fn uuid(&self) -> Uuid {
        match self {
            RxEdit::UpdateEntry(edit) => edit.uuid,
            RxEdit::DeleteEntry(delete) => delete.uuid,
            RxEdit::RestoreEntry(restore) => restore.uuid,
        }
    }

    pub fn entry_edit(&self) -> Option<&RxEntryEdit> {
        match self {
            RxEdit::UpdateEntry(edit) => Some(edit),
            RxEdit::DeleteEntry(_) | RxEdit::RestoreEntry(_) => None,
        }
    }

    pub fn apply(&self, db: &mut Database) -> Result<(), EditError> {
        match self {
            RxEdit::UpdateEntry(edit) => edit.apply(db),
            RxEdit::DeleteEntry(delete) => delete.apply(db),
            RxEdit::RestoreEntry(restore) => restore.apply(db),
        }
    }

    pub fn verify(&self, db: &Database) -> Result<(), EditError> {
        match self {
            RxEdit::UpdateEntry(edit) => edit.verify(db),
            RxEdit::DeleteEntry(delete) => delete.verify(db),
            RxEdit::RestoreEntry(restore) => restore.verify(db),
        }
    }
}

fn is_reserved(name: &str) -> bool {
    STANDARD_KEYS.contains(&name) || should_hide_field(name)
}

fn value_of(text: &str, protected: bool) -> Value<String> {
    if protected {
        Value::protected(text.to_string())
    } else {
        Value::unprotected(text.to_string())
    }
}

fn holds(current: Option<&Value<String>>, text: &str) -> bool {
    match current {
        Some(value) => constant_time_eq(value.get(), text),
        None => text.is_empty(),
    }
}

impl RxEntryEdit {
    fn id(&self) -> EntryId {
        EntryId::from_uuid(self.uuid)
    }

    pub fn fill_unchanged(&mut self, draft: &RxEntryEdit) {
        if self.uuid != draft.uuid {
            return;
        }
        if self.password.is_none() {
            self.password = draft.password.clone();
        }
        if let (Some(RxIconEdit::New(data @ None)), Some(RxIconEdit::New(Some(saved)))) =
            (&mut self.icon, &draft.icon)
        {
            *data = Some(saved.clone());
        }
        for added in self
            .added_attachments
            .iter_mut()
            .filter(|a| a.data.is_none())
        {
            added.data = draft
                .added_attachments
                .iter()
                .find(|saved| saved.name == added.name)
                .and_then(|saved| saved.data.clone());
        }
        for field in self.custom_fields.iter_mut().filter(|f| f.value.is_none()) {
            field.value = draft
                .custom_fields
                .iter()
                .find(|d| d.original_name.is_some() && d.original_name == field.original_name)
                .and_then(|d| d.value.clone());
        }
    }

    fn validate(&self) -> Result<(), EditError> {
        match self.problems().into_iter().next() {
            Some(problem) => Err(EditError::Invalid(problem.message)),
            None => Ok(()),
        }
    }

    pub fn problems(&self) -> Vec<EditProblem> {
        let mut problems = Vec::new();
        let mut seen = HashSet::new();
        for (index, field) in self.custom_fields.iter().enumerate() {
            let mut problem = |message: String| {
                problems.push(EditProblem {
                    part: "field",
                    index: Some(index),
                    message,
                })
            };
            if field.name.is_empty() {
                problem(gettext("Field name is empty"));
            } else if is_reserved(&field.name) {
                problem(gettext("Field name {} is reserved").replace("{}", &field.name));
            } else if !seen.insert(field.name.as_str()) {
                problem(gettext("Duplicate field name {}").replace("{}", &field.name));
            }
            if let Some(original) = &field.original_name
                && is_reserved(original)
            {
                problem(gettext("Field {} cannot be edited").replace("{}", original));
            }
        }

        let mut removed = HashSet::new();
        for name in &self.removed_fields {
            let message = if is_reserved(name) {
                gettext("Field {} cannot be removed")
            } else if !removed.insert(name.as_str()) {
                gettext("Field {} is removed twice")
            } else if seen.contains(name.as_str()) {
                gettext("Field {} is both removed and set")
            } else {
                continue;
            };
            problems.push(EditProblem {
                part: "field",
                index: None,
                message: message.replace("{}", name),
            });
        }
        if let Some(message) = self.otp.as_ref().and_then(RxOtpEdit::problem) {
            problems.push(EditProblem {
                part: "otp",
                index: None,
                message,
            });
        }
        problems
    }

    fn apply(&self, db: &mut Database) -> Result<(), EditError> {
        self.validate()?;
        let created = self.create(db)?;

        let history_max = db
            .meta
            .history_max_items
            .and_then(|max| usize::try_from(max).ok());
        self.check_fields(db)?;
        check_attachments(
            db,
            self.id(),
            &self.removed_attachments,
            &self.added_attachments,
        )?;
        let icon = self
            .icon
            .as_ref()
            .map(|icon| resolve_icon(db, icon))
            .transpose()?;
        let otp = self.otp_link()?;
        let (primary, urls) = split_urls(&self.url, self.additional_urls.as_deref());

        let mut entry = db
            .entry_mut(self.id())
            .ok_or(EditError::EntryNotFound(self.uuid))?;
        entry.edit_tracking(|tracked| {
            self.write_fields(tracked, &primary);
            if let Some(urls) = &urls {
                apply_urls(tracked, urls);
            }
            if let Some(tags) = &self.tags {
                apply_tags(tracked, tags);
            }
            if let Some(expiry) = &self.expiry {
                apply_expiry(tracked, expiry);
            }
            match &otp {
                Some(None) => {
                    tracked.fields.remove(OTP);
                }
                Some(Some(link)) if !holds(tracked.fields.get(OTP), link) => {
                    tracked.fields.insert(OTP.into(), value_of(link, true));
                }
                _ => {}
            }
            if let Some(icon) = icon {
                apply_icon(tracked, icon);
            }
            tracked.times.last_modification = Some(Times::now());
        });
        if created {
            entry.history = Some(History::default());
        } else {
            trim_history(&mut entry, history_max);
        }

        db.remove_unused_attachments();
        apply_attachments(
            db,
            self.id(),
            &self.removed_attachments,
            &self.added_attachments,
        );
        Ok(())
    }

    /// Creates the entry of a new-entry edit. An earlier save of the same
    /// edit may have created it already.
    fn create(&self, db: &mut Database) -> Result<bool, EditError> {
        let Some(group) = self.new_in else {
            return Ok(false);
        };
        if db.entry(self.id()).is_some() {
            return Ok(false);
        }
        db.group_mut(GroupId::from_uuid(group))
            .ok_or(EditError::GroupNotFound(group))?
            .add_entry_with_id(self.id())
            .map_err(|err| EditError::Invalid(err.to_string()))?;
        Ok(true)
    }

    /// The `otp` link to write: None leaves the field, Some(None) removes it.
    fn otp_link(&self) -> Result<Option<Option<SecretText>>, EditError> {
        match &self.otp {
            None => Ok(None),
            Some(otp) if otp.remove => Ok(Some(None)),
            Some(otp) => otp.link().map(Some).map(Some).map_err(EditError::Invalid),
        }
    }

    fn check_fields(&self, db: &Database) -> Result<(), EditError> {
        let existing: HashSet<String> = db
            .entry(self.id())
            .ok_or(EditError::EntryNotFound(self.uuid))?
            .fields
            .keys()
            .cloned()
            .collect();

        let mut vacated: HashSet<&str> =
            self.removed_fields.iter().map(String::as_str).collect();
        vacated.extend(
            self.custom_fields
                .iter()
                .filter_map(|f| f.original_name.as_deref()),
        );
        for field in &self.custom_fields {
            if field.value.is_none() && !existing.contains(field.stored_name()) {
                return Err(EditError::Invalid(format!(
                    "field {:?} has no value",
                    field.name
                )));
            }
            let same = field.original_name.as_deref() == Some(field.name.as_str());
            if !same
                && existing.contains(&field.name)
                && !vacated.contains(field.name.as_str())
            {
                return Err(EditError::Invalid(format!(
                    "field {:?} already exists",
                    field.name
                )));
            }
        }
        Ok(())
    }

    fn write_fields(&self, tracked: &mut EntryTrack<'_>, primary: &SecretText) {
        for (key, text) in [
            (TITLE, &self.title),
            (USERNAME, &self.username),
            (URL, primary),
            (NOTES, &self.notes),
        ] {
            if !holds(tracked.fields.get(key), text) {
                let protected = tracked.fields.get(key).is_some_and(Value::is_protected);
                tracked.fields.insert(key.into(), value_of(text, protected));
            }
        }
        let password = tracked.fields.get(PASSWORD);
        let protected = password.is_some_and(Value::is_protected);
        let replacement = match (&self.password, password) {
            (Some(text), current) if !holds(current, text) || !protected => {
                Some(value_of(text, true))
            }
            (None, Some(current)) if !protected => Some(value_of(current.get(), true)),
            _ => None,
        };
        if let Some(value) = replacement {
            tracked.fields.insert(PASSWORD.into(), value);
        }

        for name in &self.removed_fields {
            tracked.fields.remove(name);
        }
        let changed: Vec<(&RxFieldEdit, Value<String>)> = self
            .custom_fields
            .iter()
            .filter(|field| {
                let current = tracked.fields.get(&field.name);
                field.original_name.as_deref() != Some(field.name.as_str())
                    || field
                        .value
                        .as_ref()
                        .is_some_and(|text| !holds(current, text))
                    || current.is_some_and(Value::is_protected) != field.protected
            })
            .filter_map(|field| {
                let text = match &field.value {
                    Some(text) => text.as_str(),
                    None => tracked.fields.get(field.stored_name())?.get().as_str(),
                };
                Some((field, value_of(text, field.protected)))
            })
            .collect();
        for (field, _) in &changed {
            if let Some(original) = &field.original_name {
                tracked.fields.remove(original);
            }
        }
        for (field, value) in changed {
            tracked.fields.insert(field.name.clone(), value);
        }
    }

    fn verify(&self, db: &Database) -> Result<(), EditError> {
        let entry = db
            .entry(self.id())
            .ok_or(EditError::EntryNotFound(self.uuid))?;

        let check = |key: &str, expected: &str| -> Result<(), EditError> {
            if holds(entry.fields.get(key), expected) {
                Ok(())
            } else {
                Err(EditError::Mismatch(format!("field {key:?} differs")))
            }
        };
        check(TITLE, &self.title)?;
        check(USERNAME, &self.username)?;
        let (primary, urls) = split_urls(&self.url, self.additional_urls.as_deref());
        check(URL, &primary)?;
        check(NOTES, &self.notes)?;
        if let Some(password) = &self.password {
            check(PASSWORD, password)?;
        }
        let password = entry.fields.get(PASSWORD);
        if (self.password.is_some() || password.is_some())
            && !password.is_some_and(Value::is_protected)
        {
            return Err(EditError::Mismatch("password is not protected".into()));
        }

        for field in &self.custom_fields {
            match &field.value {
                Some(value) => check(&field.name, value)?,
                None if !entry.fields.contains_key(&field.name) => {
                    return Err(EditError::Mismatch(format!(
                        "field {:?} is missing",
                        field.name
                    )));
                }
                None => {}
            }
            let protected = entry
                .fields
                .get(&field.name)
                .is_some_and(Value::is_protected);
            if protected != field.protected {
                return Err(EditError::Mismatch(format!(
                    "field {:?} has the wrong protection",
                    field.name
                )));
            }
            if let Some(original) = &field.original_name
                && original != &field.name
                && entry.fields.contains_key(original)
            {
                return Err(EditError::Mismatch(format!(
                    "field {original:?} was not renamed"
                )));
            }
        }
        for name in &self.removed_fields {
            if entry.fields.contains_key(name) {
                return Err(EditError::Mismatch(format!(
                    "field {name:?} was not removed"
                )));
            }
        }
        self.verify_extras(db, &entry, urls.as_deref())
    }

    fn verify_extras(
        &self,
        db: &Database,
        entry: &Entry,
        urls: Option<&[SecretText]>,
    ) -> Result<(), EditError> {
        let mismatch = |what: &str| Err(EditError::Mismatch(format!("{what} differs")));
        if urls.is_some_and(|urls| !urls_match(entry, urls)) {
            return mismatch("URL list");
        }
        if self.tags.as_ref().is_some_and(|tags| entry.tags != *tags) {
            return mismatch("tags");
        }
        if self
            .expiry
            .is_some_and(|expiry| !expiry_matches(entry, &expiry))
        {
            return mismatch("expiry");
        }
        let otp_ok = match self.otp_link()? {
            None => true,
            Some(None) => !entry.fields.contains_key(OTP),
            Some(Some(link)) => {
                holds(entry.fields.get(OTP), &link)
                    && entry.fields.get(OTP).is_some_and(Value::is_protected)
            }
        };
        if !otp_ok {
            return mismatch("OTP");
        }
        if self
            .icon
            .as_ref()
            .is_some_and(|icon| !icon_matches(db, entry, icon))
        {
            return mismatch("icon");
        }
        attachments_match(
            db,
            self.id(),
            &self.removed_attachments,
            &self.added_attachments,
        )
        .map_err(EditError::Mismatch)
    }
}

fn trim_history(entry: &mut EntryMut<'_>, history_max: Option<usize>) {
    let history = entry.history.take().unwrap_or_default();
    let mut items = history.get_entries().clone();
    if !items.is_empty() {
        items.rotate_left(1);
    }
    if let Some(max) = history_max
        && items.len() > max
    {
        items.drain(..items.len() - max);
    }
    let mut rebuilt = History::default();
    for item in items.into_iter().rev() {
        rebuilt.add_entry(item);
    }
    entry.history = Some(rebuilt);
}

#[cfg(test)]
#[path = "rx_edit_tests.rs"]
mod tests;

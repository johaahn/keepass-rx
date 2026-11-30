use std::collections::HashMap;

use uuid::Uuid;

use crate::crypto::locking::SecretText;

use super::rx_edit::{EditError, EditProblem, RxEntryEdit, RxFieldEdit};
use super::rx_edit_files::EditFiles;
use super::rx_edit_values_extra::{attachment_problems, blank_extra_values};
use super::rx_entry::{RxEntry, RxFieldSource};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditValue {
    Text(SecretText),
    Flag(bool),
    List(Vec<EditValue>),
    Map(HashMap<String, EditValue>),
}

impl EditValue {
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(SecretText::new(value.into()))
    }
}

pub type EditValues = HashMap<String, EditValue>;

fn invalid(reason: String) -> EditError {
    EditError::Invalid(reason)
}

fn text(values: &EditValues, key: &str) -> Result<SecretText, EditError> {
    match values.get(key) {
        Some(EditValue::Text(value)) => Ok(value.clone()),
        _ => Err(invalid(format!("missing text value {key:?}"))),
    }
}

fn optional_text(values: &EditValues, key: &str) -> Result<Option<SecretText>, EditError> {
    match values.get(key) {
        Some(EditValue::Text(value)) => Ok(Some(value.clone())),
        None => Ok(None),
        _ => Err(invalid(format!("value {key:?} is not text"))),
    }
}

fn list<'a>(values: &'a EditValues, key: &str) -> Result<&'a [EditValue], EditError> {
    match values.get(key) {
        Some(EditValue::List(items)) => Ok(items),
        None => Ok(&[]),
        _ => Err(invalid(format!("value {key:?} is not a list"))),
    }
}

fn field_edit(item: &EditValue) -> Result<RxFieldEdit, EditError> {
    let EditValue::Map(map) = item else {
        return Err(invalid("custom field is not a map".into()));
    };
    let original = text(map, "originalName")?;
    let protected = match map.get("protected") {
        Some(EditValue::Flag(flag)) => *flag,
        _ => return Err(invalid("missing flag \"protected\"".into())),
    };
    Ok(RxFieldEdit {
        original_name: Some(original.to_string()).filter(|name| !name.is_empty()),
        name: text(map, "name")?.to_string(),
        value: optional_text(map, "value")?,
        protected,
    })
}

fn is_blank_new_row(field: &RxFieldEdit) -> bool {
    field.original_name.is_none()
        && field.name.trim().is_empty()
        && field.value.as_ref().is_none_or(|value| value.is_empty())
}

impl RxEntryEdit {
    fn from_values_with_rows(
        uuid: Uuid,
        values: &EditValues,
        files: Option<&EditFiles>,
    ) -> Result<(Self, Vec<usize>), EditError> {
        let rows = list(values, "customFields")?
            .iter()
            .map(field_edit)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .enumerate()
            .filter(|(_, field)| !is_blank_new_row(field))
            .collect::<Vec<_>>();
        let removed_fields = list(values, "removedFields")?
            .iter()
            .map(|item| match item {
                EditValue::Text(name) => Ok(name.to_string()),
                _ => Err(invalid("removed field is not text".into())),
            })
            .collect::<Result<Vec<_>, _>>()?;

        let indexes = rows.iter().map(|(index, _)| *index).collect();
        let custom_fields = rows.into_iter().map(|(_, field)| field).collect();
        let url = match values.get("urls") {
            Some(_) => SecretText::default(),
            None => text(values, "url")?,
        };
        let new_in = optional_text(values, "newIn")?
            .map(|group| Uuid::parse_str(&group).map_err(|_| invalid("bad group".into())))
            .transpose()?;
        let mut edit = Self {
            uuid,
            new_in,
            title: text(values, "title")?,
            username: text(values, "username")?,
            password: optional_text(values, "password")?,
            url,
            notes: text(values, "notes")?,
            custom_fields,
            removed_fields,
            ..Self::default()
        };
        edit.read_extra_values(values, files)?;
        Ok((edit, indexes))
    }

    /// Reads an edit without picked files: new files have no bytes yet.
    pub fn from_values(uuid: Uuid, values: &EditValues) -> Result<Self, EditError> {
        Self::from_values_with_rows(uuid, values, None).map(|(edit, _)| edit)
    }

    /// Reads an edit and takes the bytes of new files from the picked files.
    pub fn from_values_with_files(
        uuid: Uuid,
        values: &EditValues,
        files: &EditFiles,
    ) -> Result<Self, EditError> {
        Self::from_values_with_rows(uuid, values, Some(files)).map(|(edit, _)| edit)
    }

    pub fn values_over(&self, mut values: EditValues) -> EditValues {
        let text = |value: &str| EditValue::text(value);
        for (key, value) in [
            ("title", Some(&self.title)),
            ("username", Some(&self.username)),
            ("password", self.password.as_ref()),
            ("url", Some(&self.url)),
            ("notes", Some(&self.notes)),
        ] {
            if let Some(value) = value {
                values.insert(key.to_string(), text(value));
            }
        }
        let read_only = match values.remove("customFields") {
            Some(EditValue::List(fields)) => fields
                .into_iter()
                .filter(|field| {
                    matches!(field, EditValue::Map(map)
                        if map.get("editable") == Some(&EditValue::Flag(false)))
                })
                .collect(),
            _ => Vec::new(),
        };
        let edited = self.custom_fields.iter().map(|field| {
            let mut map = HashMap::from([
                (
                    "originalName".to_string(),
                    text(field.original_name.as_deref().unwrap_or_default()),
                ),
                ("name".to_string(), text(&field.name)),
                ("protected".to_string(), EditValue::Flag(field.protected)),
                ("editable".to_string(), EditValue::Flag(true)),
            ]);
            if let Some(value) = &field.value {
                map.insert("value".to_string(), text(value));
            }
            EditValue::Map(map)
        });
        values.insert(
            "customFields".to_string(),
            EditValue::List(edited.chain(read_only).collect()),
        );
        values.insert(
            "removedFields".to_string(),
            EditValue::List(self.removed_fields.iter().map(|name| text(name)).collect()),
        );
        self.extra_values_over(&mut values);
        values
    }
}

pub fn validate_edit_values(values: &EditValues) -> Vec<EditProblem> {
    let Ok((edit, indexes)) = RxEntryEdit::from_values_with_rows(Uuid::nil(), values, None)
    else {
        return Vec::new();
    };
    edit.problems()
        .into_iter()
        .filter_map(|problem| match problem.part {
            "field" => Some(EditProblem {
                index: Some(*indexes.get(problem.index?)?),
                ..problem
            }),
            _ => Some(problem),
        })
        .chain(attachment_problems(values))
        .collect()
}

fn value_text(value: Option<super::rx_entry::RxValueKeyRef<'_>>) -> EditValue {
    let text = value.and_then(|v| v.value()).unwrap_or_default();
    EditValue::Text(SecretText::new(text.to_string()))
}

/// The values of the edit page for an entry that does not exist yet.
pub fn new_entry_values(uuid: Uuid, group: Uuid) -> EditValues {
    let mut values = HashMap::from([
        ("uuid".to_string(), EditValue::text(uuid.to_string())),
        ("newIn".to_string(), EditValue::text(group.to_string())),
        ("customFields".to_string(), EditValue::List(Vec::new())),
    ]);
    for key in ["title", "username", "password", "url", "notes"] {
        values.insert(key.to_string(), EditValue::text(""));
    }
    blank_extra_values(&mut values);
    values
}

impl RxEntry {
    pub fn edit_values(&self) -> EditValues {
        let custom_fields = self
            .custom_fields
            .iter_sourced()
            .map(|(name, value, source)| {
                let protected = value.is_hidden_by_default();
                EditValue::Map(HashMap::from([
                    ("name".to_string(), EditValue::text(name.as_str())),
                    ("value".to_string(), value_text(Some(value))),
                    ("protected".to_string(), EditValue::Flag(protected)),
                    (
                        "editable".to_string(),
                        EditValue::Flag(source == RxFieldSource::Field),
                    ),
                ]))
            })
            .collect();

        let mut values = HashMap::from([
            ("uuid".to_string(), EditValue::text(self.uuid.to_string())),
            ("title".to_string(), value_text(self.title())),
            ("username".to_string(), value_text(self.username())),
            ("password".to_string(), value_text(self.password())),
            ("url".to_string(), value_text(self.url())),
            ("notes".to_string(), value_text(self.notes())),
            ("customFields".to_string(), EditValue::List(custom_fields)),
        ]);
        self.extra_edit_values(&mut values);
        values
    }
}

#[cfg(test)]
#[path = "rx_edit_values_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rx_new_entry_tests.rs"]
mod new_entry_tests;

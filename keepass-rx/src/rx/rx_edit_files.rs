//! Icon and attachment changes of an entry edit. Picked file bytes stay in
//! locked, zeroized `SecStr` memory until the save.

use std::collections::{HashMap, HashSet};

use keepass::db::{CustomIconId, Database, Entry, EntryId, EntryTrack, Icon, Value};
use secstr::SecStr;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::icons::builtin_icon_count;
use super::rx_edit::EditError;

/// Picked files by token.
pub type EditFiles = HashMap<String, SecStr>;

mod secret_base64 {
    use base64::{Engine, prelude::BASE64_STANDARD};
    use secstr::SecStr;
    use serde::{Deserialize, Deserializer, Serializer};
    use zeroize::Zeroizing;

    pub fn serialize<S: Serializer>(data: &Option<SecStr>, s: S) -> Result<S::Ok, S::Error> {
        match data {
            Some(data) => {
                let text = Zeroizing::new(BASE64_STANDARD.encode(data.unsecure()));
                s.serialize_some(text.as_str())
            }
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<SecStr>, D::Error> {
        let Some(text) = Option::<String>::deserialize(d)?.map(Zeroizing::new) else {
            return Ok(None);
        };
        BASE64_STANDARD
            .decode(text.as_bytes())
            .map(|bytes| Some(SecStr::new(bytes)))
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RxIconEdit {
    Builtin(usize),
    /// A custom icon the database has, by UUID.
    Existing(Uuid),
    /// A new image. No bytes means the bytes come from the saved draft.
    New(#[serde(with = "secret_base64")] Option<SecStr>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RxAttachmentAdd {
    pub name: String,
    /// No bytes means the bytes come from the saved draft.
    #[serde(with = "secret_base64")]
    pub data: Option<SecStr>,
}

pub(crate) enum IconChoice {
    Builtin(usize),
    Custom(CustomIconId),
    New(Vec<u8>),
}

fn custom_icon_id(db: &Database, wanted: impl Fn(Uuid, &[u8]) -> bool) -> Option<CustomIconId> {
    db.iter_all_custom_icons()
        .find(|icon| wanted(icon.id().uuid(), &icon.data))
        .map(|icon| icon.id())
}

pub(crate) fn resolve_icon(db: &Database, icon: &RxIconEdit) -> Result<IconChoice, EditError> {
    match icon {
        RxIconEdit::Builtin(id) if *id < builtin_icon_count() => Ok(IconChoice::Builtin(*id)),
        RxIconEdit::Builtin(id) => Err(EditError::Invalid(format!("no built-in icon {id}"))),
        RxIconEdit::Existing(uuid) => custom_icon_id(db, |id, _| id == *uuid)
            .map(IconChoice::Custom)
            .ok_or_else(|| EditError::Invalid(format!("custom icon {uuid} not found"))),
        RxIconEdit::New(Some(data)) => Ok(
            match custom_icon_id(db, |_, bytes| bytes == data.unsecure()) {
                Some(id) => IconChoice::Custom(id),
                None => IconChoice::New(data.unsecure().to_vec()),
            },
        ),
        RxIconEdit::New(None) => Err(EditError::Invalid("new icon has no image".into())),
    }
}

pub(crate) fn apply_icon(tracked: &mut EntryTrack<'_>, choice: IconChoice) {
    match choice {
        IconChoice::Builtin(id) if tracked.icon() != Some(&Icon::BuiltIn(id)) => {
            tracked.set_icon_builtin(id);
        }
        IconChoice::Custom(id) if tracked.icon() != Some(&Icon::Custom(id)) => {
            let _ = tracked.set_icon_custom(id);
        }
        IconChoice::New(data) => {
            tracked.set_icon_custom_new(data);
        }
        _ => {}
    }
}

pub(crate) fn icon_matches(db: &Database, entry: &Entry, icon: &RxIconEdit) -> bool {
    match (icon, entry.icon()) {
        (RxIconEdit::Builtin(id), Some(Icon::BuiltIn(current))) => id == current,
        (RxIconEdit::Existing(uuid), Some(Icon::Custom(current))) => current.uuid() == *uuid,
        (RxIconEdit::New(Some(data)), Some(Icon::Custom(current))) => db
            .iter_all_custom_icons()
            .any(|icon| icon.id() == *current && icon.data == data.unsecure()),
        _ => false,
    }
}

/// Checks the attachment changes against the entry before anything is
/// written.
pub(crate) fn check_attachments(
    db: &Database,
    id: EntryId,
    removed: &[String],
    added: &[RxAttachmentAdd],
) -> Result<(), EditError> {
    let entry = db.entry(id).ok_or(EditError::EntryNotFound(id.uuid()))?;
    let removed: HashSet<&str> = removed.iter().map(String::as_str).collect();
    for name in &removed {
        if entry.attachment_by_name(name).is_none() {
            return Err(EditError::Invalid(format!("attachment {name:?} not found")));
        }
    }
    let mut seen = HashSet::new();
    for attachment in added {
        let taken = entry.attachment_by_name(&attachment.name).is_some()
            && !removed.contains(attachment.name.as_str());
        if attachment.name.is_empty() || taken || !seen.insert(attachment.name.as_str()) {
            return Err(EditError::Invalid(format!(
                "attachment {:?} already exists",
                attachment.name
            )));
        }
        if attachment.data.is_none() {
            return Err(EditError::Invalid(format!(
                "attachment {:?} has no data",
                attachment.name
            )));
        }
    }
    Ok(())
}

/// Removes an attachment from the entry.
///
/// keepass 0.17 drops every reference of the entry when one version drops
/// an attachment, and leaves history versions pointing at the deleted
/// attachment. So an attachment only this entry uses is removed from every
/// version, and one that other entries use keeps its history references.
fn remove_attachment(db: &mut Database, id: EntryId, name: &str) {
    let Some((attachment_id, shared)) = db.entry(id).and_then(|entry| {
        let attachment = entry.attachment_by_name(name)?;
        let shared = attachment.entries(true).any(|other| other.id() != id);
        Some((attachment.id(), shared))
    }) else {
        return;
    };
    if shared {
        if let Some(mut entry) = db.entry_mut(id) {
            entry.remove_attachment_by_name(name);
        }
    } else if let Some(attachment) = db.attachment_mut(attachment_id) {
        attachment.remove();
    }
}

/// Removes and adds attachments. This runs after the history version is
/// written and the attachment references are rebuilt.
pub(crate) fn apply_attachments(
    db: &mut Database,
    id: EntryId,
    removed: &[String],
    added: &[RxAttachmentAdd],
) {
    for name in removed {
        remove_attachment(db, id, name);
    }
    let Some(mut entry) = db.entry_mut(id) else {
        return;
    };
    for attachment in added {
        if let Some(data) = &attachment.data {
            entry.add_attachment(
                attachment.name.clone(),
                Value::unprotected(data.unsecure().to_vec()),
            );
        }
    }
}

pub(crate) fn attachments_match(
    db: &Database,
    id: EntryId,
    removed: &[String],
    added: &[RxAttachmentAdd],
) -> Result<(), String> {
    let entry = db.entry(id).ok_or("entry is missing")?;
    for attachment in added {
        let stored = entry.attachment_by_name(&attachment.name);
        let same = match (&stored, &attachment.data) {
            (Some(stored), Some(data)) => stored.data.get().as_slice() == data.unsecure(),
            _ => false,
        };
        if !same {
            return Err(format!("attachment {:?} differs", attachment.name));
        }
    }
    let added: HashSet<&str> = added.iter().map(|a| a.name.as_str()).collect();
    for name in removed {
        if !added.contains(name.as_str()) && entry.attachment_by_name(name).is_some() {
            return Err(format!("attachment {name:?} was not removed"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_bytes_round_trip_as_base64() {
        let add = RxAttachmentAdd {
            name: "a.bin".into(),
            data: Some(SecStr::new(vec![0, 1, 254, 255])),
        };
        let json = serde_json::to_string(&add).unwrap();
        assert!(json.contains("\"AAH+/w==\""), "{json}");
        let back: RxAttachmentAdd = serde_json::from_str(&json).unwrap();
        assert_eq!(back, add);

        let icon: RxIconEdit = serde_json::from_str(r#"{"New":null}"#).unwrap();
        assert_eq!(icon, RxIconEdit::New(None));
    }
}

//! Deleting and restoring an entry, with the recycle bin rules of KeePassXC:
//! an entry goes to the bin, unless the bin is turned off or holds the entry,
//! and a restore moves it back to the group it was in before.

use keepass::db::{Database, EntryId, GroupId, Times};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::rx_edit::EditError;

const BIN_NAME: &str = "Recycle Bin";
const BIN_ICON: usize = 43;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RxEntryDelete {
    pub uuid: Uuid,
    pub permanent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RxEntryRestore {
    pub uuid: Uuid,
}

fn bin_id(db: &Database) -> Option<GroupId> {
    db.recycle_bin().map(|bin| bin.id())
}

fn in_bin(db: &Database, id: EntryId) -> bool {
    db.entry(id)
        .is_some_and(|entry| group_in_bin(db, entry.parent().id()))
}

fn group_in_bin(db: &Database, id: GroupId) -> bool {
    let Some(bin) = bin_id(db) else {
        return false;
    };
    let mut group = Some(id);
    while let Some(current) = group {
        if current == bin {
            return true;
        }
        group = db
            .group(current)
            .and_then(|group| group.parent().map(|parent| parent.id()));
    }
    false
}

/// The bin, created under the root group when the database has none.
fn ensure_bin(db: &mut Database) -> GroupId {
    if let Some(bin) = bin_id(db) {
        return bin;
    }
    let mut root = db.root_mut();
    let mut bin = root.add_group();
    bin.name = BIN_NAME.into();
    bin.set_icon_builtin(BIN_ICON);
    bin.enable_searching = Some(false);
    bin.enable_autotype = Some(false);
    let id = bin.id();
    db.meta.recyclebin_uuid = Some(id.uuid());
    db.meta.recyclebin_changed = Some(Times::now());
    id
}

fn move_entry(db: &mut Database, id: EntryId, group: GroupId) -> Result<(), EditError> {
    let mut entry = db
        .entry_mut(id)
        .ok_or(EditError::EntryNotFound(id.uuid()))?;
    entry
        .move_to(group)
        .map_err(|err| EditError::Invalid(err.to_string()))?;
    entry.times.location_changed = Some(Times::now());
    Ok(())
}

impl RxEntryDelete {
    fn id(&self) -> EntryId {
        EntryId::from_uuid(self.uuid)
    }

    pub(super) fn apply(&self, db: &mut Database) -> Result<(), EditError> {
        let id = self.id();
        if db.entry(id).is_none() {
            return Err(EditError::EntryNotFound(self.uuid));
        }
        let bin_enabled = db.meta.recyclebin_enabled.unwrap_or(true);
        if self.permanent != (!bin_enabled || in_bin(db, id)) {
            return Err(EditError::Invalid("the recycle bin changed".into()));
        }
        if self.permanent {
            db.remove_unused_attachments();
            if let Some(mut entry) = db.entry_mut(id) {
                entry.track_changes().remove();
            }
            return Ok(());
        }
        let bin = ensure_bin(db);
        move_entry(db, id, bin)
    }

    pub(super) fn verify(&self, db: &Database) -> Result<(), EditError> {
        let mismatch = |what: &str| Err(EditError::Mismatch(what.into()));
        match db.entry(self.id()) {
            Some(_) if self.permanent => mismatch("the entry was not deleted"),
            None if !self.permanent => mismatch("the entry is missing"),
            None if !db.deleted_objects.contains_key(&self.uuid) => {
                mismatch("the deletion was not recorded")
            }
            Some(_) if !in_bin(db, self.id()) => mismatch("the entry is not in the bin"),
            _ => Ok(()),
        }
    }
}

impl RxEntryRestore {
    fn id(&self) -> EntryId {
        EntryId::from_uuid(self.uuid)
    }

    /// The group the entry was in before, or the root group when that one is
    /// gone or in the bin itself.
    fn target(&self, db: &Database) -> Result<GroupId, EditError> {
        let entry = db
            .entry(self.id())
            .ok_or(EditError::EntryNotFound(self.uuid))?;
        let previous = entry.previous_parent().map(|group| group.id());
        Ok(previous
            .filter(|group| !group_in_bin(db, *group))
            .unwrap_or_else(|| db.root().id()))
    }

    pub(super) fn apply(&self, db: &mut Database) -> Result<(), EditError> {
        let target = self.target(db)?;
        if !in_bin(db, self.id()) {
            return Err(EditError::Invalid(
                "the entry is not in the recycle bin".into(),
            ));
        }
        move_entry(db, self.id(), target)
    }

    pub(super) fn verify(&self, db: &Database) -> Result<(), EditError> {
        if db.entry(self.id()).is_none() {
            return Err(EditError::Mismatch("the entry is missing".into()));
        }
        if in_bin(db, self.id()) {
            return Err(EditError::Mismatch("the entry is still in the bin".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "rx_delete_tests.rs"]
mod tests;

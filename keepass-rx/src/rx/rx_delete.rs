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
pub struct RxGroupDelete {
    pub uuid: Uuid,
    pub permanent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RxGroupRestore {
    pub uuid: Uuid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RxEntryRestore {
    pub uuid: Uuid,
}

pub(super) fn bin_id(db: &Database) -> Option<GroupId> {
    db.recycle_bin().map(|bin| bin.id())
}

pub(super) fn in_bin(db: &Database, id: EntryId) -> bool {
    db.entry(id)
        .is_some_and(|entry| group_in_bin(db, entry.parent().id()))
}

pub(super) fn group_in_bin(db: &Database, id: GroupId) -> bool {
    bin_id(db).is_some_and(|bin| group_within(db, id, bin))
}

fn group_within(db: &Database, id: GroupId, ancestor: GroupId) -> bool {
    let mut group = Some(id);
    while let Some(current) = group {
        if current == ancestor {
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

pub(super) fn move_entry(
    db: &mut Database,
    id: EntryId,
    group: GroupId,
) -> Result<(), EditError> {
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

impl RxGroupDelete {
    fn id(&self) -> GroupId {
        GroupId::from_uuid(self.uuid)
    }

    fn check(&self, db: &Database) -> Result<(), EditError> {
        let id = self.id();
        if db.group(id).is_none() {
            return Err(EditError::GroupNotFound(self.uuid));
        }
        if id == db.root().id() {
            return Err(EditError::Invalid(
                "the root group cannot be deleted".into(),
            ));
        }
        if bin_id(db).is_some_and(|bin| bin != id && group_within(db, bin, id)) {
            return Err(EditError::Invalid("the group holds the recycle bin".into()));
        }
        let bin_enabled = db.meta.recyclebin_enabled.unwrap_or(true);
        if self.permanent != (!bin_enabled || group_in_bin(db, id)) {
            return Err(EditError::Invalid("the recycle bin changed".into()));
        }
        Ok(())
    }

    pub(super) fn apply(&self, db: &mut Database) -> Result<(), EditError> {
        self.check(db)?;
        let invalid = |err: &dyn std::fmt::Display| EditError::Invalid(err.to_string());
        if self.permanent {
            if let Some(mut group) = db.group_mut(self.id()) {
                group
                    .track_changes()
                    .remove()
                    .map_err(|err| invalid(&err))?;
            }
            if db.meta.recyclebin_uuid == Some(self.uuid) {
                db.meta.recyclebin_uuid = None;
                db.meta.recyclebin_changed = Some(Times::now());
            }
            db.remove_unused_attachments();
            return Ok(());
        }
        let bin = ensure_bin(db);
        db.group_mut(self.id())
            .ok_or(EditError::GroupNotFound(self.uuid))?
            .track_changes()
            .move_to(bin)
            .map_err(|err| invalid(&err))
    }

    pub(super) fn verify(&self, db: &Database) -> Result<(), EditError> {
        let mismatch = |what: &str| Err(EditError::Mismatch(what.into()));
        match db.group(self.id()) {
            Some(_) if self.permanent => mismatch("the group was not deleted"),
            None if !self.permanent => mismatch("the group is missing"),
            None if !db.deleted_objects.contains_key(&self.uuid) => {
                mismatch("the deletion was not recorded")
            }
            Some(_) if !group_in_bin(db, self.id()) => mismatch("the group is not in the bin"),
            _ => Ok(()),
        }
    }
}

fn restore_target(db: &Database, previous: Option<GroupId>) -> GroupId {
    previous
        .filter(|group| !group_in_bin(db, *group))
        .unwrap_or_else(|| db.root().id())
}

impl RxGroupRestore {
    fn id(&self) -> GroupId {
        GroupId::from_uuid(self.uuid)
    }

    pub(super) fn apply(&self, db: &mut Database) -> Result<(), EditError> {
        let group = db
            .group(self.id())
            .ok_or(EditError::GroupNotFound(self.uuid))?;
        let previous = group.previous_parent().map(|group| group.id());
        if bin_id(db) == Some(self.id()) || !group_in_bin(db, self.id()) {
            return Err(EditError::Invalid(
                "the group is not in the recycle bin".into(),
            ));
        }
        let target = restore_target(db, previous);
        db.group_mut(self.id())
            .ok_or(EditError::GroupNotFound(self.uuid))?
            .track_changes()
            .move_to(target)
            .map_err(|err| EditError::Invalid(err.to_string()))
    }

    pub(super) fn verify(&self, db: &Database) -> Result<(), EditError> {
        if db.group(self.id()).is_none() {
            return Err(EditError::Mismatch("the group is missing".into()));
        }
        if group_in_bin(db, self.id()) {
            return Err(EditError::Mismatch("the group is still in the bin".into()));
        }
        Ok(())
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
        Ok(restore_target(db, previous))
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

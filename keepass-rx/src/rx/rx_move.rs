use std::collections::HashMap;

use keepass::db::{Database, EntryId, GroupId};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::rx_db::RxDatabase;
use super::rx_delete::{group_in_bin, in_bin, move_entry};
use super::rx_edit::EditError;
use super::rx_edit_values::{EditValue, EditValues};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RxMove {
    pub uuid: Uuid,
    pub to: Uuid,
}

fn invalid(reason: &str) -> EditError {
    EditError::Invalid(reason.into())
}

impl RxMove {
    fn target(&self) -> GroupId {
        GroupId::from_uuid(self.to)
    }

    fn check_target(&self, db: &Database) -> Result<(), EditError> {
        if db.group(self.target()).is_none() {
            return Err(EditError::GroupNotFound(self.to));
        }
        if group_in_bin(db, self.target()) {
            return Err(invalid("the target group is in the recycle bin"));
        }
        Ok(())
    }

    pub(super) fn apply_entry(&self, db: &mut Database) -> Result<(), EditError> {
        let id = EntryId::from_uuid(self.uuid);
        if db.entry(id).is_none() {
            return Err(EditError::EntryNotFound(self.uuid));
        }
        self.check_target(db)?;
        if in_bin(db, id) {
            return Err(invalid("the entry is in the recycle bin"));
        }
        move_entry(db, id, self.target())
    }

    pub(super) fn apply_group(&self, db: &mut Database) -> Result<(), EditError> {
        let id = GroupId::from_uuid(self.uuid);
        if db.group(id).is_none() {
            return Err(EditError::GroupNotFound(self.uuid));
        }
        self.check_target(db)?;
        if id == db.root().id() {
            return Err(invalid("the root group cannot be moved"));
        }
        if group_in_bin(db, id) {
            return Err(invalid("the group is in the recycle bin"));
        }
        db.group_mut(id)
            .ok_or(EditError::GroupNotFound(self.uuid))?
            .track_changes()
            .move_to(self.target())
            .map_err(|err| EditError::Invalid(err.to_string()))
    }

    pub(super) fn verify_entry(&self, db: &Database) -> Result<(), EditError> {
        let entry = db
            .entry(EntryId::from_uuid(self.uuid))
            .ok_or(EditError::EntryNotFound(self.uuid))?;
        if entry.parent().id() != self.target() {
            return Err(EditError::Mismatch("the entry was not moved".into()));
        }
        Ok(())
    }

    pub(super) fn verify_group(&self, db: &Database) -> Result<(), EditError> {
        let group = db
            .group(GroupId::from_uuid(self.uuid))
            .ok_or(EditError::GroupNotFound(self.uuid))?;
        if group.parent().map(|parent| parent.id()) != Some(self.target()) {
            return Err(EditError::Mismatch("the group was not moved".into()));
        }
        Ok(())
    }
}

fn tree_order(
    root: Uuid,
    subgroups: impl Fn(Uuid) -> Vec<Uuid>,
    skip: impl Fn(Uuid) -> bool,
) -> Vec<(Uuid, usize)> {
    let mut order = Vec::new();
    let mut pending = vec![(root, 0)];
    while let Some((group, depth)) = pending.pop() {
        if skip(group) {
            continue;
        }
        order.push((group, depth));
        let children = subgroups(group);
        pending.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
    }
    order
}

pub fn move_targets(db: &RxDatabase, item: Uuid) -> EditValues {
    let parent = match db.get_entry(item) {
        Some(entry) => Some(entry.parent_group),
        None => db.get_group(item).and_then(|group| group.parent),
    };
    let order = tree_order(
        db.root_group().uuid,
        |group| {
            db.get_group(group)
                .map(|group| group.subgroups.clone())
                .unwrap_or_default()
        },
        |group| group == item || db.in_recycle_bin(group),
    );
    let rows = order
        .into_iter()
        .filter_map(|(uuid, depth)| {
            let group = db.get_group(uuid)?;
            Some(EditValue::Map(HashMap::from([
                ("uuid".into(), EditValue::text(uuid.to_string())),
                ("name".into(), EditValue::text(group.name.as_str())),
                ("depth".into(), EditValue::text(depth.to_string())),
                (
                    "iconPath".into(),
                    EditValue::text(group.icon.icon_path().unwrap_or_default()),
                ),
                ("iconBuiltin".into(), EditValue::Flag(group.icon.is_builtin())),
                ("current".into(), EditValue::Flag(parent == Some(uuid))),
            ])))
        })
        .collect();
    HashMap::from([
        ("itemUuid".into(), EditValue::text(item.to_string())),
        ("targets".into(), EditValue::List(rows)),
    ])
}

#[cfg(test)]
#[path = "rx_move_tests.rs"]
mod tests;

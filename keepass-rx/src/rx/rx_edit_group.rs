use std::collections::HashMap;

use gettextrs::gettext;
use keepass::db::{Database, GroupId, GroupMut, Icon};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::icons::{RxIcon, to_builtin_icon};
use super::rx_db::RxDatabase;
use super::rx_delete::group_in_bin;
use super::rx_edit::EditError;
use super::rx_edit_files::{EditFiles, IconChoice, RxIconEdit, icon_matches, resolve_icon};
use super::rx_edit_values::{EditValue, EditValues};
use super::rx_edit_values_extra::{icon_edit, icon_values, map_of, text_of};

#[derive(Clone, Serialize, Deserialize)]
pub struct RxGroupEdit {
    pub uuid: Uuid,
    #[serde(default)]
    pub new_in: Option<Uuid>,
    pub name: String,
    pub notes: String,
    #[serde(default)]
    pub icon: Option<RxIconEdit>,
}

fn apply_group_icon(group: &mut GroupMut<'_>, choice: IconChoice) {
    match choice {
        IconChoice::Builtin(id) if group.icon() != Some(&Icon::BuiltIn(id)) => {
            group.set_icon_builtin(id);
        }
        IconChoice::Custom(id) if group.icon() != Some(&Icon::Custom(id)) => {
            let _ = group.set_icon_custom(id);
        }
        IconChoice::New(data) => {
            group.set_icon_custom_new(data);
        }
        _ => {}
    }
}

impl RxGroupEdit {
    fn id(&self) -> GroupId {
        GroupId::from_uuid(self.uuid)
    }

    pub fn from_values_with_files(
        uuid: Uuid,
        values: &EditValues,
        files: &EditFiles,
    ) -> Result<Self, EditError> {
        let name = text_of(values, "name")
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            return Err(EditError::Invalid(gettext("Group name is empty")));
        }
        let icon = values
            .get("icon")
            .map(|icon| icon_edit(map_of(icon, "icon")?, Some(files)))
            .transpose()?;
        let new_in = text_of(values, "newIn")
            .filter(|parent| !parent.is_empty())
            .map(Uuid::parse_str)
            .transpose()
            .map_err(|_| EditError::Invalid("bad parent group".into()))?;
        Ok(Self {
            uuid,
            new_in,
            name,
            notes: text_of(values, "notes").unwrap_or_default().to_string(),
            icon,
        })
    }

    fn create(&self, db: &mut Database) -> Result<(), EditError> {
        let Some(parent) = self.new_in else {
            return Ok(());
        };
        if db.group(self.id()).is_some() {
            return Ok(());
        }
        let parent_id = GroupId::from_uuid(parent);
        if db.group(parent_id).is_some() && group_in_bin(db, parent_id) {
            return Err(EditError::Invalid("the group is in the recycle bin".into()));
        }
        db.group_mut(parent_id)
            .ok_or(EditError::GroupNotFound(parent))?
            .add_group_with_id(self.id())
            .map_err(|err| EditError::Invalid(err.to_string()))?;
        Ok(())
    }

    pub(super) fn apply(&self, db: &mut Database) -> Result<(), EditError> {
        self.create(db)?;
        if db.group(self.id()).is_none() {
            return Err(EditError::GroupNotFound(self.uuid));
        }
        if group_in_bin(db, self.id()) {
            return Err(EditError::Invalid("the group is in the recycle bin".into()));
        }
        let icon = self
            .icon
            .as_ref()
            .map(|icon| resolve_icon(db, icon))
            .transpose()?;
        let mut group = db
            .group_mut(self.id())
            .ok_or(EditError::GroupNotFound(self.uuid))?;
        let notes = (!self.notes.is_empty()).then(|| self.notes.clone());
        group.track_changes().edit(|tracked| {
            if tracked.name != self.name {
                tracked.name = self.name.clone();
            }
            if tracked.notes != notes {
                tracked.notes = notes;
            }
            if let Some(icon) = icon {
                apply_group_icon(&mut tracked.as_mut(), icon);
            }
        });
        Ok(())
    }

    pub(super) fn verify(&self, db: &Database) -> Result<(), EditError> {
        let mismatch = |what: &str| Err(EditError::Mismatch(format!("{what} differs")));
        let group = db
            .group(self.id())
            .ok_or(EditError::GroupNotFound(self.uuid))?;
        if group.name != self.name {
            return mismatch("group name");
        }
        if group.notes.as_deref().unwrap_or_default() != self.notes {
            return mismatch("group notes");
        }
        if self
            .icon
            .as_ref()
            .is_some_and(|icon| !icon_matches(db, group.icon(), icon))
        {
            return mismatch("group icon");
        }
        Ok(())
    }
}

pub fn group_values(db: &RxDatabase, uuid: Uuid) -> Option<EditValues> {
    let group = db.get_group(uuid)?;
    let icon = match &group.icon {
        RxIcon::Builtin(id) => icon_values("builtin", id.to_string(), group.icon.icon_path()),
        RxIcon::Image { uuid, .. } => {
            icon_values("custom", uuid.to_string(), group.icon.icon_path())
        }
        RxIcon::None => icon_values("builtin", "48".into(), to_builtin_icon(48)),
    };
    let flag = EditValue::Flag;
    let bin = db.metadata().recycle_bin_uuid;
    Some(HashMap::from([
        ("uuid".into(), EditValue::text(uuid.to_string())),
        ("name".into(), EditValue::text(group.name.as_str())),
        (
            "notes".into(),
            EditValue::text(group.notes.as_deref().unwrap_or_default()),
        ),
        ("icon".into(), icon),
        (
            "iconPath".into(),
            EditValue::text(group.icon.icon_path().unwrap_or_default()),
        ),
        ("iconBuiltin".into(), flag(group.icon.is_builtin())),
        ("isRoot".into(), flag(group.parent.is_none())),
        ("inRecycleBin".into(), flag(db.in_recycle_bin(uuid))),
        ("isRecycleBin".into(), flag(bin == Some(uuid))),
        (
            "deletesPermanently".into(),
            flag(db.deletes_permanently(uuid)),
        ),
        (
            "holdsRecycleBin".into(),
            flag(bin.is_some_and(|bin| bin != uuid && db.group_holds(uuid, bin))),
        ),
    ]))
}

pub fn new_group_values(uuid: Uuid, parent: Uuid) -> EditValues {
    let path = to_builtin_icon(48);
    let flag = EditValue::Flag;
    HashMap::from([
        ("uuid".into(), EditValue::text(uuid.to_string())),
        ("newIn".into(), EditValue::text(parent.to_string())),
        ("name".into(), EditValue::text("")),
        ("notes".into(), EditValue::text("")),
        ("icon".into(), icon_values("builtin", "48".into(), path.clone())),
        ("iconPath".into(), EditValue::text(path.unwrap_or_default())),
        ("iconBuiltin".into(), flag(true)),
        ("isRoot".into(), flag(false)),
        ("inRecycleBin".into(), flag(false)),
        ("isRecycleBin".into(), flag(false)),
        ("deletesPermanently".into(), flag(false)),
        ("holdsRecycleBin".into(), flag(false)),
    ])
}

#[cfg(test)]
#[path = "rx_edit_group_tests.rs"]
mod tests;

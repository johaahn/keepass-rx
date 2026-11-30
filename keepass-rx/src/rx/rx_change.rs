use keepass::db::Database;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::rx_delete::{RxEntryDelete, RxEntryRestore, RxGroupDelete, RxGroupRestore};
use super::rx_edit::{EditError, RxEntryEdit};
use super::rx_edit_group::RxGroupEdit;
use super::rx_move::RxMove;

#[derive(Clone, Serialize, Deserialize)]
pub enum RxEdit {
    UpdateEntry(Box<RxEntryEdit>),
    DeleteEntry(RxEntryDelete),
    RestoreEntry(RxEntryRestore),
    UpdateGroup(RxGroupEdit),
    DeleteGroup(RxGroupDelete),
    RestoreGroup(RxGroupRestore),
    MoveEntry(RxMove),
    MoveGroup(RxMove),
}

impl RxEdit {
    pub fn uuid(&self) -> Uuid {
        match self {
            RxEdit::UpdateEntry(edit) => edit.uuid,
            RxEdit::DeleteEntry(delete) => delete.uuid,
            RxEdit::RestoreEntry(restore) => restore.uuid,
            RxEdit::UpdateGroup(edit) => edit.uuid,
            RxEdit::DeleteGroup(delete) => delete.uuid,
            RxEdit::RestoreGroup(restore) => restore.uuid,
            RxEdit::MoveEntry(change) | RxEdit::MoveGroup(change) => change.uuid,
        }
    }

    pub fn entry_edit(&self) -> Option<&RxEntryEdit> {
        match self {
            RxEdit::UpdateEntry(edit) => Some(edit),
            _ => None,
        }
    }

    pub fn apply(&self, db: &mut Database) -> Result<(), EditError> {
        match self {
            RxEdit::UpdateEntry(edit) => edit.apply(db),
            RxEdit::DeleteEntry(delete) => delete.apply(db),
            RxEdit::RestoreEntry(restore) => restore.apply(db),
            RxEdit::UpdateGroup(edit) => edit.apply(db),
            RxEdit::DeleteGroup(delete) => delete.apply(db),
            RxEdit::RestoreGroup(restore) => restore.apply(db),
            RxEdit::MoveEntry(change) => change.apply_entry(db),
            RxEdit::MoveGroup(change) => change.apply_group(db),
        }
    }

    pub fn verify(&self, db: &Database) -> Result<(), EditError> {
        match self {
            RxEdit::UpdateEntry(edit) => edit.verify(db),
            RxEdit::DeleteEntry(delete) => delete.verify(db),
            RxEdit::RestoreEntry(restore) => restore.verify(db),
            RxEdit::UpdateGroup(edit) => edit.verify(db),
            RxEdit::DeleteGroup(delete) => delete.verify(db),
            RxEdit::RestoreGroup(restore) => restore.verify(db),
            RxEdit::MoveEntry(change) => change.verify_entry(db),
            RxEdit::MoveGroup(change) => change.verify_group(db),
        }
    }
}

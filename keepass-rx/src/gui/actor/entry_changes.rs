//! Creating, deleting and restoring entries.

use actix::prelude::*;
use anyhow::{Result, anyhow};
use log::{info, warn};
use qmetaobject::QString;
use uuid::Uuid;

use super::{KeepassRxActor, SaveCredential, staged_path_for};
use crate::gui::save_auth::AuthPurpose;
use crate::rx::staged::StagedEdit;
use crate::rx::{
    EditValue, EditValues, RxDatabase, RxEdit, RxEntryEdit, custom_icon_values,
    edit_values_to_map, group_values, known_tags, move_targets, new_entry_values,
    new_group_values,
};

#[derive(Message)]
#[rtype(result = "()")]
pub struct GetNewEntryForEdit {
    pub entry_uuid: Uuid,
    pub group_uuid: Uuid,
}

#[derive(Message)]
#[rtype(result = "()")]
pub struct GetGroup {
    pub group_uuid: Uuid,
}

#[derive(Message)]
#[rtype(result = "()")]
pub struct GetNewGroup {
    pub group_uuid: Uuid,
    pub parent_uuid: Uuid,
}

#[derive(Message)]
#[rtype(result = "()")]
pub struct GetMoveTargets {
    pub item_uuid: Uuid,
}

/// Deletes or restores an entry.
#[derive(Message)]
#[rtype(result = "()")]
pub struct ChangeEntry {
    pub edit: RxEdit,
    pub credential: SaveCredential,
}

/// Completes the values of the edit page with the draft and the known tags.
pub(super) fn values_for_edit(
    db: &RxDatabase,
    mut values: EditValues,
    draft: Option<&RxEntryEdit>,
) -> EditValues {
    if let Some(draft) = draft {
        values.insert("customIcons".into(), custom_icon_values(db));
        values = draft.values_over(values);
    }
    let known = known_tags(db.all_entries_iter().map(|entry| entry.as_ref()));
    let known = known.into_iter().map(EditValue::text).collect();
    values.insert("knownTags".into(), EditValue::List(known));
    values
}

impl Handler<GetNewEntryForEdit> for KeepassRxActor {
    type Result = ();
    fn handle(&mut self, msg: GetNewEntryForEdit, _: &mut Self::Context) {
        let draft = self.take_pending_draft(msg.entry_uuid);
        self.with_db(|gui, db| {
            let values = new_entry_values(msg.entry_uuid, msg.group_uuid);
            let values = values_for_edit(db, values, draft.as_ref());
            gui.entryForEditReceived(edit_values_to_map(&values));
        });
        self.open_draft = draft;
    }
}

impl Handler<GetGroup> for KeepassRxActor {
    type Result = ();
    fn handle(&mut self, msg: GetGroup, _: &mut Self::Context) {
        self.with_db(|gui, db| match group_values(db, msg.group_uuid) {
            Some(values) => gui.groupReceived(edit_values_to_map(&values)),
            None => gui.errorReceived(format!("Group {} not found", msg.group_uuid)),
        });
    }
}

impl Handler<GetNewGroup> for KeepassRxActor {
    type Result = ();
    fn handle(&mut self, msg: GetNewGroup, _: &mut Self::Context) {
        self.with_db(|gui, db| match db.get_group(msg.parent_uuid) {
            Some(_) => {
                let values = new_group_values(msg.group_uuid, msg.parent_uuid);
                gui.groupReceived(edit_values_to_map(&values));
            }
            None => gui.errorReceived(format!("Group {} not found", msg.parent_uuid)),
        });
    }
}

impl Handler<GetMoveTargets> for KeepassRxActor {
    type Result = ();
    fn handle(&mut self, msg: GetMoveTargets, _: &mut Self::Context) {
        self.with_db(|gui, db| {
            let targets = move_targets(db, msg.item_uuid);
            gui.moveTargetsReceived(edit_values_to_map(&targets));
        });
    }
}

impl KeepassRxActor {
    /// The group a restored draft of a new entry goes into: the root group
    /// when its own group is gone.
    fn group_for_new(&self, group: Uuid) -> Uuid {
        let app_state = self.app_state.pinned();
        let app_state = app_state.borrow();
        match app_state.curr_db_ref() {
            Ok(db) if db.get_group(group).is_none() || db.in_recycle_bin(group) => {
                db.root_group().uuid
            }
            _ => group,
        }
    }

    pub(super) fn take_pending_draft(&mut self, uuid: Uuid) -> Option<RxEntryEdit> {
        let edit = self.pending_restore.as_ref()?.entry_edit()?;
        let draft = (edit.uuid == uuid).then(|| edit.clone())?;
        self.pending_restore = None;
        Some(draft)
    }

    pub(super) fn already_applied(&self, edit: &RxEdit) -> bool {
        let app_state = self.app_state.pinned();
        let app_state = app_state.borrow();
        app_state
            .curr_db_ref()
            .is_ok_and(|db| db.already_applied(edit))
    }

    pub(super) fn staged_title(&self, edit: &RxEdit) -> QString {
        if let Some(edit) = edit.entry_edit() {
            return QString::from(edit.title.as_str());
        }
        if let RxEdit::UpdateGroup(edit) = edit {
            return QString::from(edit.name.as_str());
        }
        let app_state = self.app_state.pinned();
        let app_state = app_state.borrow();
        if let RxEdit::DeleteGroup(_) | RxEdit::RestoreGroup(_) | RxEdit::MoveGroup(_) = edit {
            let group = app_state
                .curr_db_ref()
                .ok()
                .and_then(|db| db.get_group(edit.uuid()));
            return group
                .map(|group| QString::from(group.name.as_str()))
                .unwrap_or_default();
        }
        let entry = app_state
            .curr_db_ref()
            .ok()
            .and_then(|db| db.get_entry(edit.uuid()));
        let title = entry.as_ref().and_then(|entry| entry.title()?.value());
        title
            .map(|title| QString::from(title.as_str()))
            .unwrap_or_default()
    }

    fn check_nothing_staged(&self) -> Result<()> {
        if staged_path_for(&self.current_source()?.path)?.exists() {
            return Err(anyhow!(
                "An unsaved change from an earlier save is waiting. Close and reopen the database to apply or discard it first."
            ));
        }
        Ok(())
    }

    pub(super) fn restore_new_entry_draft(&mut self, mut edit: RxEntryEdit, group: Uuid) {
        let uuid = edit.uuid;
        let group = self.group_for_new(group);
        info!("Reopening the unsaved new entry {uuid}");
        edit.new_in = Some(group);
        self.staged_entry = Some(uuid);
        self.pending_restore = Some(RxEdit::UpdateEntry(Box::new(edit)));
        let gui = self.gui.pinned();
        let gui = gui.borrow();
        gui.databaseOpened();
        gui.stagedNewDraftFound(
            QString::from(uuid.to_string()),
            QString::from(group.to_string()),
        );
    }

    fn begin_change(
        &mut self,
        msg: ChangeEntry,
        ctx: &mut Context<Self>,
    ) -> ResponseActFuture<Self, ()> {
        let uuid = msg.edit.uuid();
        let plan = match self.prepare_save(msg.credential).and_then(|plan| {
            self.discard_draft(uuid)?;
            self.check_nothing_staged()?;
            Ok(plan)
        }) {
            Ok(plan) => plan,
            Err(err) => {
                self.save_failed(&err, ctx);
                return Box::pin(async {}.into_actor(self));
            }
        };

        let staged = StagedEdit {
            edit: msg.edit.clone(),
            base_sha256: plan.source.sha256,
            base: self.entry_snapshot(uuid).unwrap_or_default(),
            draft: false,
        };
        let source = plan.source.clone();
        info!("Changing entry {uuid}");
        let kind = msg.edit.clone();
        Box::pin(
            self.run_save(plan, msg.edit, Some(staged))
                .map(move |result, this, ctx| {
                    this.finish_save(ctx);
                    let moved = matches!(kind, RxEdit::MoveEntry(_) | RxEdit::MoveGroup(_));
                    if result.is_ok() && !moved {
                        this.pending_restore.take_if(|edit| edit.uuid() == uuid);
                        this.open_draft.take_if(|edit| edit.uuid == uuid);
                    }
                    this.report_save(result, source, |gui| {
                        if !moved {
                            gui.clear_edit_files();
                        }
                        let uuid = QString::from(uuid.to_string());
                        match kind {
                            RxEdit::RestoreEntry(_) => gui.entryRestored(uuid),
                            RxEdit::MoveEntry(_) => gui.entryMoved(uuid),
                            RxEdit::UpdateGroup(_)
                            | RxEdit::RestoreGroup(_)
                            | RxEdit::MoveGroup(_) => {
                                gui.groupSaved(uuid)
                            }
                            RxEdit::DeleteGroup(_) => gui.groupDeleted(uuid),
                            _ => gui.entryDeleted(uuid),
                        }
                    });
                }),
        )
    }
}

impl Handler<ChangeEntry> for KeepassRxActor {
    type Result = ResponseActFuture<Self, ()>;
    fn handle(&mut self, msg: ChangeEntry, ctx: &mut Self::Context) -> Self::Result {
        let system = matches!(msg.credential, SaveCredential::System);
        self.confirm_then(system, ctx, move |this, ctx| this.begin_change(msg, ctx))
    }
}

impl KeepassRxActor {
    /// Runs a save after the system confirmed the user, when it asks for that.
    pub(super) fn confirm_then(
        &mut self,
        system: bool,
        ctx: &mut Context<Self>,
        begin: impl FnOnce(&mut Self, &mut Context<Self>) -> ResponseActFuture<Self, ()> + 'static,
    ) -> ResponseActFuture<Self, ()> {
        if system && let Some(confirmation) = self.save_authorizer.confirm(AuthPurpose::Save) {
            return Box::pin(confirmation.into_actor(self).map(move |result, this, ctx| {
                match result {
                    Ok(()) => {
                        let saving = begin(this, ctx);
                        ctx.spawn(saving);
                    }
                    Err(err) => {
                        warn!("System authorization failed: {err}");
                        this.gui.pinned().borrow().entrySaveCodeRequired();
                    }
                }
            }));
        }
        begin(self, ctx)
    }
}

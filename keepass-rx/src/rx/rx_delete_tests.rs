use super::*;
use keepass::db::{Icon, Value};

fn test_db() -> (Database, Uuid) {
    let mut db = Database::new();
    let mut root = db.root_mut();
    let mut entry = root.add_entry();
    entry.edit(|e| e.set_unprotected("Title", "v0"));
    entry.add_attachment("a.txt", Value::unprotected(b"own".to_vec()));
    entry.edit_tracking(|t| t.set_unprotected("Title", "v1"));
    let uuid = entry.id().uuid();
    (db, uuid)
}

fn delete(db: &mut Database, uuid: Uuid, permanent: bool) -> Result<(), EditError> {
    let edit = RxEntryDelete { uuid, permanent };
    edit.apply(db)?;
    edit.verify(db)
}

fn history_len(db: &Database, uuid: Uuid) -> usize {
    let entry = db.entry(EntryId::from_uuid(uuid)).unwrap();
    entry.history.as_ref().map_or(0, |h| h.get_entries().len())
}

#[test]
fn a_missing_bin_is_created_like_keepassxc() {
    let (mut db, uuid) = test_db();
    delete(&mut db, uuid, false).unwrap();

    let bin = db.recycle_bin().unwrap();
    assert_eq!(bin.name, "Recycle Bin");
    assert!(matches!(bin.icon(), Some(Icon::BuiltIn(43))));
    assert_eq!(bin.enable_searching, Some(false));
    assert_eq!(bin.enable_autotype, Some(false));
    assert_eq!(bin.parent().unwrap().id(), db.root().id());
    assert!(db.meta.recyclebin_changed.is_some());

    let entry = db.entry(EntryId::from_uuid(uuid)).unwrap();
    assert_eq!(entry.get("Title"), Some("v1"));
    assert!(entry.attachment_by_name("a.txt").is_some());
    assert!(entry.times.location_changed.is_some());
    assert_eq!(history_len(&db, uuid), 1);
    assert!(db.deleted_objects.is_empty());
}

#[test]
fn the_bin_is_reused() {
    let (mut db, uuid) = test_db();
    let other = db.root_mut().add_entry().id().uuid();
    delete(&mut db, uuid, false).unwrap();
    let groups = db.num_groups();
    delete(&mut db, other, false).unwrap();
    assert_eq!(db.num_groups(), groups);
}

#[test]
fn an_entry_in_the_bin_is_deleted_for_good() {
    let (mut db, uuid) = test_db();
    delete(&mut db, uuid, false).unwrap();
    assert!(delete(&mut db, uuid, false).is_err());
    delete(&mut db, uuid, true).unwrap();
    assert!(db.entry(EntryId::from_uuid(uuid)).is_none());
    assert_eq!(db.num_attachments(), 0);
    assert!(db.deleted_objects.contains_key(&uuid));
}

#[test]
fn an_entry_in_a_group_inside_the_bin_is_deleted_for_good() {
    let (mut db, uuid) = test_db();
    delete(&mut db, uuid, false).unwrap();
    let inner = db
        .recycle_bin_mut()
        .unwrap()
        .add_group()
        .add_entry()
        .id()
        .uuid();
    delete(&mut db, inner, true).unwrap();
}

#[test]
fn a_disabled_bin_deletes_for_good() {
    let (mut db, uuid) = test_db();
    db.meta.recyclebin_enabled = Some(false);
    assert!(delete(&mut db, uuid, false).is_err());
    assert!(db.recycle_bin().is_none());
    delete(&mut db, uuid, true).unwrap();
    assert!(db.recycle_bin().is_none());
}

#[test]
fn an_enabled_bin_refuses_a_permanent_delete() {
    let (mut db, uuid) = test_db();
    assert!(delete(&mut db, uuid, true).is_err());
    assert!(db.entry(EntryId::from_uuid(uuid)).is_some());
}

#[test]
fn an_unknown_entry_fails() {
    let (mut db, _) = test_db();
    assert!(matches!(
        delete(&mut db, Uuid::new_v4(), false),
        Err(EditError::EntryNotFound(_))
    ));
}

#[test]
fn the_files_of_other_entries_are_kept() {
    let (mut db, uuid) = test_db();
    db.meta.recyclebin_enabled = Some(false);
    let mut root = db.root_mut();
    let mut other = root.add_entry();
    other.add_attachment("a.txt", Value::unprotected(b"own".to_vec()));
    let other_id = other.id();

    delete(&mut db, uuid, true).unwrap();
    let other = db.entry(other_id).unwrap();
    let kept = other.attachment_by_name("a.txt").unwrap();
    assert_eq!(kept.data.get().as_slice(), b"own");
    assert_eq!(db.num_attachments(), 1);
}

fn restore(db: &mut Database, uuid: Uuid) -> Result<(), EditError> {
    let edit = RxEntryRestore { uuid };
    edit.apply(db)?;
    edit.verify(db)
}

fn parent_of(db: &Database, uuid: Uuid) -> GroupId {
    db.entry(EntryId::from_uuid(uuid)).unwrap().parent().id()
}

fn entry_in_a_group() -> (Database, Uuid, GroupId) {
    let (mut db, _) = test_db();
    let mut root = db.root_mut();
    let mut group = root.add_group();
    let group_id = group.id();
    let uuid = group.add_entry().id().uuid();
    (db, uuid, group_id)
}

#[test]
fn a_restored_entry_is_back_in_its_group() {
    let (mut db, uuid, group) = entry_in_a_group();
    delete(&mut db, uuid, false).unwrap();
    restore(&mut db, uuid).unwrap();
    assert_eq!(parent_of(&db, uuid), group);
}

#[test]
fn a_restored_entry_keeps_its_fields_files_and_history() {
    let (mut db, uuid) = test_db();
    delete(&mut db, uuid, false).unwrap();
    restore(&mut db, uuid).unwrap();
    let entry = db.entry(EntryId::from_uuid(uuid)).unwrap();
    assert_eq!(entry.get("Title"), Some("v1"));
    assert!(entry.attachment_by_name("a.txt").is_some());
    assert_eq!(history_len(&db, uuid), 1);
}

#[test]
fn an_entry_without_its_old_group_goes_to_the_root() {
    let (mut db, uuid, group) = entry_in_a_group();
    delete(&mut db, uuid, false).unwrap();
    db.group_mut(group).unwrap().remove();
    restore(&mut db, uuid).unwrap();
    assert_eq!(parent_of(&db, uuid), db.root().id());
}

#[test]
fn an_entry_whose_old_group_is_in_the_bin_goes_to_the_root() {
    let (mut db, uuid, group) = entry_in_a_group();
    delete(&mut db, uuid, false).unwrap();
    let bin = db.recycle_bin().unwrap().id();
    db.group_mut(group).unwrap().move_to(bin).unwrap();
    restore(&mut db, uuid).unwrap();
    assert_eq!(parent_of(&db, uuid), db.root().id());
}

#[test]
fn an_entry_outside_the_bin_is_not_restored() {
    let (mut db, uuid, group) = entry_in_a_group();
    assert!(matches!(restore(&mut db, uuid), Err(EditError::Invalid(_))));
    assert_eq!(parent_of(&db, uuid), group);
}

fn group_db() -> (Database, Uuid, Uuid) {
    let (mut db, _) = test_db();
    let mut root = db.root_mut();
    let mut group = root.add_group();
    group.name = "Email".into();
    let group_uuid = group.id().uuid();
    let mut entry = group.add_entry();
    entry.add_attachment("b.txt", Value::unprotected(b"inner".to_vec()));
    let entry_uuid = entry.id().uuid();
    (db, group_uuid, entry_uuid)
}

fn delete_group(db: &mut Database, uuid: Uuid, permanent: bool) -> Result<(), EditError> {
    let edit = RxGroupDelete { uuid, permanent };
    edit.apply(db)?;
    edit.verify(db)
}

fn restore_group(db: &mut Database, uuid: Uuid) -> Result<(), EditError> {
    let edit = RxGroupRestore { uuid };
    edit.apply(db)?;
    edit.verify(db)
}

fn group_parent(db: &Database, uuid: Uuid) -> GroupId {
    db.group(GroupId::from_uuid(uuid))
        .unwrap()
        .parent()
        .unwrap()
        .id()
}

#[test]
fn a_deleted_group_moves_to_the_bin_with_its_entries() {
    let (mut db, group, entry) = group_db();
    delete_group(&mut db, group, false).unwrap();
    let bin = db.recycle_bin().unwrap().id();
    assert_eq!(group_parent(&db, group), bin);
    assert_eq!(parent_of(&db, entry).uuid(), group);
    let moved = db.group(GroupId::from_uuid(group)).unwrap();
    assert!(moved.times.location_changed.is_some());
    assert!(db.deleted_objects.is_empty());
}

#[test]
fn a_group_in_the_bin_is_deleted_for_good() {
    let (mut db, group, entry) = group_db();
    delete_group(&mut db, group, false).unwrap();
    assert!(delete_group(&mut db, group, false).is_err());
    delete_group(&mut db, group, true).unwrap();
    assert!(db.group(GroupId::from_uuid(group)).is_none());
    assert!(db.entry(EntryId::from_uuid(entry)).is_none());
    assert!(db.deleted_objects.contains_key(&group));
    assert!(db.deleted_objects.contains_key(&entry));
    assert_eq!(db.num_attachments(), 1);
}

#[test]
fn the_root_group_is_not_deleted() {
    let (mut db, _, _) = group_db();
    let groups = db.num_groups();
    let root = db.root().id().uuid();
    assert!(matches!(
        delete_group(&mut db, root, false),
        Err(EditError::Invalid(_))
    ));
    assert_eq!(db.num_groups(), groups);
}

#[test]
fn a_group_holding_the_bin_is_not_deleted() {
    let (mut db, group, entry) = group_db();
    delete(&mut db, entry, false).unwrap();
    let bin = db.recycle_bin().unwrap().id();
    db.group_mut(bin)
        .unwrap()
        .move_to(GroupId::from_uuid(group))
        .unwrap();
    assert!(matches!(
        delete_group(&mut db, group, false),
        Err(EditError::Invalid(_))
    ));
}

#[test]
fn an_enabled_bin_refuses_a_permanent_group_delete() {
    let (mut db, group, _) = group_db();
    assert!(delete_group(&mut db, group, true).is_err());
    assert!(db.group(GroupId::from_uuid(group)).is_some());
}

#[test]
fn a_disabled_bin_deletes_a_group_for_good() {
    let (mut db, group, _) = group_db();
    db.meta.recyclebin_enabled = Some(false);
    delete_group(&mut db, group, true).unwrap();
    assert!(db.recycle_bin().is_none());
}

#[test]
fn deleting_the_bin_clears_it() {
    let (mut db, group, entry) = group_db();
    delete_group(&mut db, group, false).unwrap();
    let bin = db.recycle_bin().unwrap().id().uuid();
    delete_group(&mut db, bin, true).unwrap();
    assert_eq!(db.meta.recyclebin_uuid, None);
    assert!(db.entry(EntryId::from_uuid(entry)).is_none());
    let other = db.root_mut().add_entry().id().uuid();
    delete(&mut db, other, false).unwrap();
    assert_ne!(db.recycle_bin().unwrap().id().uuid(), bin);
}

#[test]
fn a_restored_group_is_back_in_its_parent() {
    let (mut db, group, entry) = group_db();
    let root = db.root().id();
    delete_group(&mut db, group, false).unwrap();
    restore_group(&mut db, group).unwrap();
    assert_eq!(group_parent(&db, group), root);
    assert_eq!(parent_of(&db, entry).uuid(), group);
}

#[test]
fn a_group_outside_the_bin_is_not_restored() {
    let (mut db, group, _) = group_db();
    assert!(matches!(
        restore_group(&mut db, group),
        Err(EditError::Invalid(_))
    ));
}

#[test]
fn the_bin_itself_is_not_restored() {
    let (mut db, group, _) = group_db();
    delete_group(&mut db, group, false).unwrap();
    let bin = db.recycle_bin().unwrap().id().uuid();
    assert!(restore_group(&mut db, bin).is_err());
}

#[test]
fn an_entry_in_the_bin_is_not_edited() {
    use super::super::rx_edit::{RxEdit, RxEntryEdit};
    let (mut db, uuid) = test_db();
    delete(&mut db, uuid, false).unwrap();
    let edit = RxEdit::UpdateEntry(Box::new(RxEntryEdit {
        uuid,
        ..Default::default()
    }));
    assert!(matches!(edit.apply(&mut db), Err(EditError::Invalid(_))));
    let entry = db.entry(EntryId::from_uuid(uuid)).unwrap();
    assert_eq!(entry.get("Title"), Some("v1"));
}

#[test]
fn no_entry_is_created_in_a_group_in_the_bin() {
    use super::super::rx_edit::{RxEdit, RxEntryEdit};
    let (mut db, group, _) = group_db();
    delete_group(&mut db, group, false).unwrap();
    let entries = db.num_entries();
    let edit = RxEdit::UpdateEntry(Box::new(RxEntryEdit {
        uuid: Uuid::new_v4(),
        new_in: Some(group),
        ..Default::default()
    }));
    assert!(matches!(edit.apply(&mut db), Err(EditError::Invalid(_))));
    assert_eq!(db.num_entries(), entries);
}

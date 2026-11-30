use crate::harness::*;
use crate::kpxc::{cli, cli_available};
use keepass::db::EntryId;
use keepassrx::rx::{RxEdit, RxEntryDelete, RxEntryEdit, RxEntryRestore};
use uuid::Uuid;

fn new_entry(group: Uuid) -> RxEntryEdit {
    RxEntryEdit {
        uuid: Uuid::new_v4(),
        new_in: Some(group),
        title: s("Bank"),
        username: s("alice"),
        password: Some(s("new-entry-pass")),
        ..Default::default()
    }
}

fn delete(uuid: Uuid, permanent: bool) -> RxEdit {
    RxEdit::DeleteEntry(RxEntryDelete { uuid, permanent })
}

#[test]
fn a_new_entry_survives_a_reopen() {
    let vault = TestVault::from_fixture(FULL);
    let before = vault.reopen_raw();
    let edit = new_entry(before.root().id().uuid());
    let uuid = edit.uuid;
    vault.save_now(&RxEdit::UpdateEntry(Box::new(edit)));

    let after = vault.reopen_raw();
    assert_eq!(after.num_entries(), before.num_entries() + 1);
    assert_eq!(password_of(&after, uuid), "new-entry-pass");
    assert!(history_passwords(&after, uuid).is_empty());
}

#[test]
fn a_missing_group_leaves_the_file_unchanged() {
    let vault = TestVault::from_fixture(FULL);
    let before = vault.bytes();
    let edit = RxEdit::UpdateEntry(Box::new(new_entry(Uuid::new_v4())));
    let result = vault.save(&vault.source(), Some(&edit), &keepassrx::rx::NoHooks);
    assert!(result.is_err());
    assert_eq!(vault.bytes(), before);
}

#[test]
fn a_deleted_entry_keeps_its_fields_history_and_files_in_the_bin() {
    let vault = TestVault::from_fixture(FULL);
    let before = vault.reopen_raw();
    let uuid = entry_uuid(&before, "Full Entry");
    vault.save_now(&delete(uuid, false));

    let after = vault.reopen_raw();
    let bin = after.recycle_bin().expect("bin").id();
    let entry = after.entry(EntryId::from_uuid(uuid)).expect("entry");
    assert_eq!(entry.parent().id(), bin);
    assert_eq!(
        history_passwords(&after, uuid),
        history_passwords(&before, uuid)
    );
    let old = before.entry(EntryId::from_uuid(uuid)).expect("old entry");
    assert_eq!(entry.fields, old.fields);
    assert_eq!(entry.attachments().count(), old.attachments().count());

    let (db, _) = vault.open();
    assert!(db.in_recycle_bin(uuid));
    assert!(db.deletes_permanently(uuid));
    assert!(db.hidden_in(db.root_group().uuid, uuid));
    assert!(!db.hidden_in(bin.uuid(), uuid));
}

#[test]
fn deleting_twice_removes_the_entry_for_good() {
    let vault = TestVault::from_fixture(FULL);
    let uuid = entry_uuid(&vault.reopen_raw(), "Full Entry");
    vault.save_now(&delete(uuid, false));
    vault.save_now(&delete(uuid, true));

    let after = vault.reopen_raw();
    assert!(after.entry(EntryId::from_uuid(uuid)).is_none());
    assert!(after.deleted_objects.contains_key(&uuid));
}

#[test]
fn keepassxc_finds_the_new_and_the_deleted_entry() {
    if !cli_available() {
        return;
    }
    let vault = TestVault::from_fixture(V4_40);
    let raw = vault.reopen_raw();
    vault.save_now(&RxEdit::UpdateEntry(Box::new(new_entry(
        raw.root().id().uuid(),
    ))));
    vault.save_now(&delete(entry_uuid(&raw, "Test"), false));

    let db = vault.path();
    let bank = cli(&["show", "-s", "-a", "Password"], &db, &["Bank"]);
    assert_eq!(bank, "new-entry-pass");
    let bin = vault.reopen_raw().recycle_bin().expect("bin").name.clone();
    let listed = cli(&["ls"], &db, &[&bin]);
    assert!(listed.lines().any(|line| line == "Test"), "{listed}");
    cli(&["rm"], &db, &["Bank"]);
    let listed = cli(&["ls"], &db, &[&bin]);
    assert!(listed.lines().any(|line| line == "Bank"), "{listed}");
}

#[test]
fn a_restore_outside_the_bin_leaves_the_file_unchanged() {
    let vault = TestVault::from_fixture(FULL);
    let before = vault.bytes();
    let uuid = entry_uuid(&vault.reopen_raw(), "Full Entry");
    let edit = RxEdit::RestoreEntry(RxEntryRestore { uuid });
    let result = vault.save(&vault.source(), Some(&edit), &keepassrx::rx::NoHooks);
    assert!(result.is_err());
    assert_eq!(vault.bytes(), before);
}

#[test]
fn keepassxc_lists_a_restored_entry_in_its_old_group() {
    if !cli_available() {
        return;
    }
    let vault = TestVault::from_fixture(V4_40);
    let db = vault.path();
    cli(&["mkdir"], &db, &["Work"]);
    cli(&["mv"], &db, &["Test", "Work"]);
    let uuid = entry_uuid(&vault.reopen_raw(), "Test");
    vault.save_now(&delete(uuid, false));
    vault.save_now(&RxEdit::RestoreEntry(RxEntryRestore { uuid }));
    let listed = cli(&["ls"], &db, &["Work"]);
    assert_eq!(listed, "Test");
}

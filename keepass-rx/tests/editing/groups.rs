use crate::harness::*;
use crate::kpxc::{cli, cli_available};
use keepass::Database;
use keepass::db::{EntryId, GroupId};
use keepassrx::rx::{
    RxEdit, RxGroupDelete, RxGroupEdit, RxGroupRestore, RxIconEdit, RxMove,
};
use uuid::Uuid;

fn group_uuid(db: &Database, name: &str) -> Uuid {
    db.root()
        .groups()
        .find(|group| group.name == name)
        .map(|group| group.id().uuid())
        .expect("group")
}

fn rename(uuid: Uuid) -> RxEdit {
    RxEdit::UpdateGroup(RxGroupEdit {
        uuid,
        new_in: None,
        name: "Renamed".into(),
        notes: "new notes".into(),
        icon: Some(RxIconEdit::Builtin(12)),
    })
}

#[test]
fn a_renamed_group_survives_a_reopen() {
    let vault = TestVault::from_fixture(FULL);
    let uuid = group_uuid(&vault.reopen_raw(), "Nested One");
    vault.save_now(&rename(uuid));

    let after = vault.reopen_raw();
    let group = after.group(GroupId::from_uuid(uuid)).expect("group");
    assert_eq!(group.name, "Renamed");
    assert_eq!(group.notes.as_deref(), Some("new notes"));
}

#[test]
fn a_deleted_group_is_in_the_bin_after_a_reopen() {
    let vault = TestVault::from_fixture(FULL);
    let uuid = group_uuid(&vault.reopen_raw(), "Nested One");
    vault.save_now(&RxEdit::DeleteGroup(RxGroupDelete {
        uuid,
        permanent: false,
    }));

    let (db, _) = vault.open();
    assert!(db.in_recycle_bin(uuid));
    assert!(db.deletes_permanently(uuid));

    vault.save_now(&RxEdit::RestoreGroup(RxGroupRestore { uuid }));
    let (db, _) = vault.open();
    assert!(!db.in_recycle_bin(uuid));
}

#[test]
fn the_root_group_delete_leaves_the_file_unchanged() {
    let vault = TestVault::from_fixture(FULL);
    let before = vault.bytes();
    let uuid = vault.reopen_raw().root().id().uuid();
    let edit = RxEdit::DeleteGroup(RxGroupDelete {
        uuid,
        permanent: false,
    });
    let result = vault.save(&vault.source(), Some(&edit), &keepassrx::rx::NoHooks);
    assert!(result.is_err());
    assert_eq!(vault.bytes(), before);
}

#[test]
fn keepassxc_lists_the_renamed_and_the_deleted_group() {
    if !cli_available() {
        return;
    }
    let vault = TestVault::from_fixture(V4_40);
    let db = vault.path();
    cli(&["mkdir"], &db, &["Work"]);
    cli(&["mkdir"], &db, &["Home"]);
    let raw = vault.reopen_raw();
    vault.save_now(&rename(group_uuid(&raw, "Work")));
    vault.save_now(&RxEdit::DeleteGroup(RxGroupDelete {
        uuid: group_uuid(&raw, "Home"),
        permanent: false,
    }));

    let listed = cli(&["ls"], &db, &[]);
    assert!(listed.lines().any(|line| line == "Renamed/"), "{listed}");
    let bin = vault.reopen_raw().recycle_bin().expect("bin").name.clone();
    let listed = cli(&["ls"], &db, &[&bin]);
    assert!(listed.lines().any(|line| line == "Home/"), "{listed}");
}

fn new_group(parent: Uuid) -> RxGroupEdit {
    RxGroupEdit {
        uuid: Uuid::new_v4(),
        new_in: Some(parent),
        name: "Bills".into(),
        notes: String::new(),
        icon: Some(RxIconEdit::Builtin(48)),
    }
}

#[test]
fn a_new_group_and_a_moved_entry_survive_a_reopen() {
    let vault = TestVault::from_fixture(FULL);
    let raw = vault.reopen_raw();
    let edit = new_group(raw.root().id().uuid());
    let group = edit.uuid;
    let entry = entry_uuid(&raw, "Full Entry");
    vault.save_now(&RxEdit::UpdateGroup(edit));
    vault.save_now(&RxEdit::MoveEntry(RxMove {
        uuid: entry,
        to: group,
    }));

    let after = vault.reopen_raw();
    let created = after.group(GroupId::from_uuid(group)).expect("group");
    assert_eq!(created.name, "Bills");
    assert_eq!(created.parent().expect("parent").id(), after.root().id());
    let moved = after.entry(EntryId::from_uuid(entry)).expect("entry");
    assert_eq!(moved.parent().id().uuid(), group);
}

#[test]
fn keepassxc_lists_the_moved_entry_in_the_new_group() {
    if !cli_available() {
        return;
    }
    let vault = TestVault::from_fixture(V4_40);
    let raw = vault.reopen_raw();
    let edit = new_group(raw.root().id().uuid());
    let group = edit.uuid;
    vault.save_now(&RxEdit::UpdateGroup(edit));
    vault.save_now(&RxEdit::MoveEntry(RxMove {
        uuid: entry_uuid(&raw, "Test"),
        to: group,
    }));

    let listed = cli(&["ls"], &vault.path(), &["Bills"]);
    assert!(listed.lines().any(|line| line == "Test"), "{listed}");
}

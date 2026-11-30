use super::*;
use crate::rx::{RxEntryDelete, ZeroableDatabase};
use zeroize::Zeroizing;

struct Tree {
    db: Database,
    work: Uuid,
    sub: Uuid,
    email: Uuid,
    entry: Uuid,
    binned: Uuid,
}

fn tree() -> Tree {
    let mut db = Database::new();
    let mut root = db.root_mut();
    let mut work = root.add_group();
    work.name = "Work".into();
    let work_id = work.id().uuid();
    let mut sub = work.add_group();
    sub.name = "Sub".into();
    let sub_id = sub.id().uuid();
    let mut root = db.root_mut();
    let mut email = root.add_group();
    email.name = "Email".into();
    let email_id = email.id().uuid();
    email.add_entry();
    let mut root = db.root_mut();
    let entry = root.add_entry().id().uuid();
    let binned = root.add_entry().id().uuid();
    let delete = RxEntryDelete {
        uuid: binned,
        permanent: false,
    };
    crate::rx::RxEdit::DeleteEntry(delete).apply(&mut db).unwrap();
    Tree {
        db,
        work: work_id,
        sub: sub_id,
        email: email_id,
        entry,
        binned,
    }
}

fn move_entry(db: &mut Database, uuid: Uuid, to: Uuid) -> Result<(), EditError> {
    let change = RxMove { uuid, to };
    change.apply_entry(db)?;
    change.verify_entry(db)
}

fn move_group(db: &mut Database, uuid: Uuid, to: Uuid) -> Result<(), EditError> {
    let change = RxMove { uuid, to };
    change.apply_group(db)?;
    change.verify_group(db)
}

fn bin(db: &Database) -> Uuid {
    db.recycle_bin().unwrap().id().uuid()
}

#[test]
fn an_entry_moves_to_another_group() {
    let Tree {
        mut db,
        email,
        entry,
        ..
    } = tree();
    move_entry(&mut db, entry, email).unwrap();
    let moved = db.entry(EntryId::from_uuid(entry)).unwrap();
    assert_eq!(moved.parent().id().uuid(), email);
    assert!(moved.times.location_changed.is_some());
}

#[test]
fn a_group_moves_with_its_entries() {
    let Tree {
        mut db,
        work,
        email,
        ..
    } = tree();
    move_group(&mut db, email, work).unwrap();
    let moved = db.group(GroupId::from_uuid(email)).unwrap();
    assert_eq!(moved.parent().unwrap().id().uuid(), work);
    assert_eq!(moved.entries().count(), 1);
    assert!(moved.times.location_changed.is_some());
}

#[test]
fn a_group_does_not_move_into_its_own_subgroup() {
    let Tree {
        mut db, work, sub, ..
    } = tree();
    assert!(matches!(
        move_group(&mut db, work, sub),
        Err(EditError::Invalid(_))
    ));
}

#[test]
fn nothing_moves_into_the_bin() {
    let Tree {
        mut db,
        work,
        entry,
        ..
    } = tree();
    let bin = bin(&db);
    assert!(move_group(&mut db, work, bin).is_err());
    assert!(move_entry(&mut db, entry, bin).is_err());
}

#[test]
fn the_root_and_the_bin_do_not_move() {
    let Tree { mut db, work, .. } = tree();
    let root = db.root().id().uuid();
    let bin = bin(&db);
    assert!(move_group(&mut db, root, work).is_err());
    assert!(move_group(&mut db, bin, work).is_err());
}

#[test]
fn an_entry_in_the_bin_does_not_move() {
    let Tree {
        mut db,
        work,
        binned,
        ..
    } = tree();
    assert!(matches!(
        move_entry(&mut db, binned, work),
        Err(EditError::Invalid(_))
    ));
}

#[test]
fn a_missing_target_fails() {
    let Tree { mut db, entry, .. } = tree();
    assert!(matches!(
        move_entry(&mut db, entry, Uuid::new_v4()),
        Err(EditError::GroupNotFound(_))
    ));
}

fn target_names(targets: &EditValues) -> Vec<(String, String, bool)> {
    let Some(EditValue::List(rows)) = targets.get("targets") else {
        panic!("no targets");
    };
    rows.iter()
        .map(|row| {
            let EditValue::Map(row) = row else {
                panic!("not a map")
            };
            let text = |key: &str| match row.get(key) {
                Some(EditValue::Text(text)) => text.as_str().to_string(),
                _ => String::new(),
            };
            let current = matches!(row.get("current"), Some(EditValue::Flag(true)));
            (text("name"), text("depth"), current)
        })
        .collect()
}

#[test]
fn the_targets_leave_out_the_group_and_the_bin() {
    let Tree { db, work, .. } = tree();
    crate::crypto::test_keyring::install();
    let db = RxDatabase::new(Zeroizing::new(ZeroableDatabase(db))).expect("load");
    let names = target_names(&move_targets(&db, work));
    let root = db.root_group().name.clone();
    assert_eq!(
        names,
        vec![(root, "0".to_string(), true), ("Email".into(), "1".into(), false)]
    );
}

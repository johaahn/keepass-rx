use super::*;
use keepass::db::{GroupId, Icon};

fn test_db() -> (Database, Uuid) {
    let mut db = Database::new();
    let mut root = db.root_mut();
    let mut group = root.add_group();
    group.name = "Email".into();
    let uuid = group.id().uuid();
    (db, uuid)
}

fn edit(uuid: Uuid) -> RxGroupEdit {
    RxGroupEdit {
        uuid,
        new_in: None,
        name: "Mail".into(),
        notes: "two\nlines".into(),
        icon: None,
    }
}

fn save(db: &mut Database, edit: &RxGroupEdit) -> Result<(), EditError> {
    edit.apply(db)?;
    edit.verify(db)
}

#[test]
fn the_name_and_the_notes_are_saved() {
    let (mut db, uuid) = test_db();
    save(&mut db, &edit(uuid)).unwrap();
    let group = db.group(GroupId::from_uuid(uuid)).unwrap();
    assert_eq!(group.name, "Mail");
    assert_eq!(group.notes.as_deref(), Some("two\nlines"));
    assert!(group.times.last_modification.is_some());
}

#[test]
fn empty_notes_remove_the_notes() {
    let (mut db, uuid) = test_db();
    save(&mut db, &edit(uuid)).unwrap();
    let cleared = RxGroupEdit {
        notes: String::new(),
        ..edit(uuid)
    };
    save(&mut db, &cleared).unwrap();
    assert_eq!(db.group(GroupId::from_uuid(uuid)).unwrap().notes, None);
}

#[test]
fn a_builtin_icon_is_set() {
    let (mut db, uuid) = test_db();
    let with_icon = RxGroupEdit {
        icon: Some(RxIconEdit::Builtin(12)),
        ..edit(uuid)
    };
    save(&mut db, &with_icon).unwrap();
    let group = db.group(GroupId::from_uuid(uuid)).unwrap();
    assert!(matches!(group.icon(), Some(Icon::BuiltIn(12))));
}

#[test]
fn a_new_icon_becomes_a_custom_icon() {
    let (mut db, uuid) = test_db();
    let png = b"\x89PNG\r\n\x1a\n".to_vec();
    let with_icon = RxGroupEdit {
        icon: Some(RxIconEdit::New(Some(secstr::SecStr::new(png.clone())))),
        ..edit(uuid)
    };
    save(&mut db, &with_icon).unwrap();
    let group = db.group(GroupId::from_uuid(uuid)).unwrap();
    assert!(matches!(group.icon(), Some(Icon::Custom(_))));
    assert_eq!(group.custom_icon().unwrap().data, png);
}

#[test]
fn an_unknown_group_fails() {
    let (mut db, _) = test_db();
    assert!(matches!(
        save(&mut db, &edit(Uuid::new_v4())),
        Err(EditError::GroupNotFound(_))
    ));
}

#[test]
fn an_empty_name_is_refused() {
    let values = EditValues::from([("name".into(), EditValue::text("  "))]);
    let files = EditFiles::new();
    assert!(RxGroupEdit::from_values_with_files(Uuid::new_v4(), &values, &files).is_err());
}

#[test]
fn values_read_the_name_notes_and_icon() {
    let icon = HashMap::from([
        ("kind".to_string(), EditValue::text("builtin")),
        ("id".to_string(), EditValue::text("7")),
    ]);
    let values = EditValues::from([
        ("name".into(), EditValue::text("Mail")),
        ("notes".into(), EditValue::text("n")),
        ("icon".into(), EditValue::Map(icon)),
    ]);
    let edit = RxGroupEdit::from_values_with_files(Uuid::new_v4(), &values, &EditFiles::new())
        .unwrap();
    assert_eq!(edit.name, "Mail");
    assert_eq!(edit.notes, "n");
    assert_eq!(edit.icon, Some(RxIconEdit::Builtin(7)));
}

#[test]
fn a_group_in_the_bin_is_not_edited() {
    let (mut db, uuid) = test_db();
    let bin = db.root_mut().add_group().id();
    db.meta.recyclebin_uuid = Some(bin.uuid());
    db.group_mut(GroupId::from_uuid(uuid))
        .unwrap()
        .move_to(bin)
        .unwrap();
    assert!(matches!(
        save(&mut db, &edit(uuid)),
        Err(EditError::Invalid(_))
    ));
    assert_eq!(db.group(GroupId::from_uuid(uuid)).unwrap().name, "Email");
}

fn new_group(uuid: Uuid, parent: Uuid) -> RxGroupEdit {
    RxGroupEdit {
        uuid,
        new_in: Some(parent),
        name: "Bills".into(),
        notes: "paper".into(),
        icon: Some(RxIconEdit::Builtin(48)),
    }
}

#[test]
fn a_new_group_is_created_in_its_parent() {
    let (mut db, _) = test_db();
    let root = db.root().id();
    let uuid = Uuid::new_v4();
    save(&mut db, &new_group(uuid, root.uuid())).unwrap();
    let group = db.group(GroupId::from_uuid(uuid)).unwrap();
    assert_eq!(group.parent().unwrap().id(), root);
    assert_eq!(group.name, "Bills");
    assert_eq!(group.notes.as_deref(), Some("paper"));
    assert!(matches!(group.icon(), Some(Icon::BuiltIn(48))));
}

#[test]
fn the_same_new_group_twice_is_one_group() {
    let (mut db, _) = test_db();
    let root = db.root().id().uuid();
    let groups = db.num_groups();
    let edit = new_group(Uuid::new_v4(), root);
    save(&mut db, &edit).unwrap();
    save(&mut db, &edit).unwrap();
    assert_eq!(db.num_groups(), groups + 1);
}

#[test]
fn a_new_group_in_a_missing_parent_fails() {
    let (mut db, _) = test_db();
    assert!(matches!(
        save(&mut db, &new_group(Uuid::new_v4(), Uuid::new_v4())),
        Err(EditError::GroupNotFound(_))
    ));
}

#[test]
fn no_group_is_created_in_the_bin() {
    let (mut db, uuid) = test_db();
    db.meta.recyclebin_uuid = Some(uuid);
    let groups = db.num_groups();
    assert!(matches!(
        save(&mut db, &new_group(Uuid::new_v4(), uuid)),
        Err(EditError::Invalid(_))
    ));
    assert_eq!(db.num_groups(), groups);
}

#[test]
fn values_read_the_parent() {
    let parent = Uuid::new_v4();
    let values = EditValues::from([
        ("name".into(), EditValue::text("Bills")),
        ("newIn".into(), EditValue::text(parent.to_string())),
    ]);
    let edit =
        RxGroupEdit::from_values_with_files(Uuid::new_v4(), &values, &EditFiles::new()).unwrap();
    assert_eq!(edit.new_in, Some(parent));
}

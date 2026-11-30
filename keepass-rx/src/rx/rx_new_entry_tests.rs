use super::*;
use crate::rx::RxEdit;
use crate::rx::staged::StagedEdit;
use keepass::Database;
use keepass::db::{EntryId, GroupId};

fn values(uuid: Uuid, group: Uuid) -> EditValues {
    let mut values = new_entry_values(uuid, group);
    values.insert("title".into(), EditValue::text("Bank"));
    values.insert("password".into(), EditValue::text("pw"));
    values
}

fn edit(uuid: Uuid, group: Uuid) -> RxEntryEdit {
    RxEntryEdit::from_values(uuid, &values(uuid, group)).unwrap()
}

#[test]
fn a_new_entry_goes_into_its_group_without_history() {
    let mut db = Database::new();
    let group = db.root_mut().add_group().id().uuid();
    let uuid = Uuid::new_v4();
    let edit = RxEdit::UpdateEntry(Box::new(edit(uuid, group)));
    edit.apply(&mut db).unwrap();
    edit.verify(&db).unwrap();

    let entry = db.entry(EntryId::from_uuid(uuid)).unwrap();
    assert_eq!(entry.parent().id(), GroupId::from_uuid(group));
    assert_eq!(entry.get("Title"), Some("Bank"));
    assert!(entry.fields["Password"].is_protected());
    assert!(entry.times.creation.is_some());
    assert!(entry.times.last_modification.is_some());
    assert!(entry.history.as_ref().unwrap().get_entries().is_empty());
}

#[test]
fn the_same_new_entry_twice_is_one_entry() {
    let mut db = Database::new();
    let group = db.root().id().uuid();
    let edit = RxEdit::UpdateEntry(Box::new(edit(Uuid::new_v4(), group)));
    edit.apply(&mut db).unwrap();
    edit.apply(&mut db).unwrap();
    edit.verify(&db).unwrap();
    assert_eq!(db.num_entries(), 1);
}

#[test]
fn a_missing_group_fails() {
    let mut db = Database::new();
    let edit = RxEdit::UpdateEntry(Box::new(edit(Uuid::new_v4(), Uuid::new_v4())));
    assert!(matches!(
        edit.apply(&mut db),
        Err(EditError::GroupNotFound(_))
    ));
    assert_eq!(db.num_entries(), 0);
}

#[test]
fn a_draft_keeps_the_group_and_the_values() {
    let (uuid, group) = (Uuid::new_v4(), Uuid::new_v4());
    let draft = edit(uuid, group);
    let json = serde_json::to_string(&draft).unwrap();
    let draft: RxEntryEdit = serde_json::from_str(&json).unwrap();
    let restored = draft.values_over(new_entry_values(uuid, group));
    let again = RxEntryEdit::from_values(uuid, &restored).unwrap();
    assert_eq!(again.new_in, Some(group));
    assert_eq!(again.title.as_str(), "Bank");
    assert_eq!(again.password.unwrap().as_str(), "pw");
}

#[test]
fn a_new_entry_that_is_not_saved_yet_has_not_changed() {
    let staged = StagedEdit {
        edit: RxEdit::UpdateEntry(Box::new(edit(Uuid::new_v4(), Uuid::new_v4()))),
        base_sha256: [0; 32],
        base: Default::default(),
        draft: false,
    };
    assert!(!staged.entry_changed(&[1; 32], None));
}

#[test]
fn an_edit_staged_by_an_older_version_has_no_group() {
    let mut json = serde_json::to_value(edit(Uuid::new_v4(), Uuid::new_v4())).unwrap();
    json.as_object_mut().unwrap().remove("new_in");
    let edit: RxEntryEdit = serde_json::from_value(json).unwrap();
    assert_eq!(edit.new_in, None);
}

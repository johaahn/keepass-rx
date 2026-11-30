use super::*;
use keepass::Database;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn load(db: Database) -> RxDatabase {
    crate::crypto::test_keyring::install();
    RxDatabase::new(Zeroizing::new(ZeroableDatabase(db))).expect("load")
}

#[test]
fn each_custom_icon_is_listed_once() {
    let mut db = Database::new();
    let mut root = db.root_mut();
    let icon = root.add_entry().set_icon_custom_new(PNG.to_vec()).id();
    root.add_entry().set_icon_custom(icon).expect("set icon");
    root.add_entry().set_icon_builtin(3);

    let db = load(db);
    for _ in 0..2 {
        let icons: Vec<_> = db.custom_icons().collect();
        assert_eq!(icons.len(), 1);
        assert_eq!(icons[0].0, icon.uuid());
        assert!(icons[0].1.starts_with("data:image/png;base64,"));
    }
}

#[test]
fn builtin_icons_are_not_custom_icons() {
    let mut db = Database::new();
    db.root_mut().add_entry().set_icon_builtin(3);
    assert_eq!(load(db).custom_icons().count(), 0);
}

#[test]
fn groups_have_their_custom_or_builtin_icon() {
    let mut db = Database::new();
    let mut root = db.root_mut();
    root.set_icon_builtin(3);
    let mut group = root.add_group();
    let icon = group.set_icon_custom_new(PNG.to_vec()).id();
    let group = group.id().uuid();

    let db = load(db);
    assert_eq!(db.root_group().icon, RxIcon::Builtin(3));
    let expected = RxIcon::Image {
        uuid: icon.uuid(),
        data: PNG.to_vec(),
    };
    assert_eq!(db.get_group(group).expect("group").icon, expected);
}

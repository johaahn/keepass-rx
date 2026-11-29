use super::*;
use crate::rx::RxIconEdit;

fn t(value: &str) -> EditValue {
    EditValue::text(value)
}

fn field(original: &str, name: &str, value: &str, protected: bool) -> EditValue {
    EditValue::Map(HashMap::from([
        ("originalName".to_string(), t(original)),
        ("name".to_string(), t(name)),
        ("value".to_string(), t(value)),
        ("protected".to_string(), EditValue::Flag(protected)),
    ]))
}

fn base() -> EditValues {
    HashMap::from([
        ("title".to_string(), t("Title")),
        ("username".to_string(), t("bob")),
        ("password".to_string(), t("secret")),
        ("url".to_string(), t("https://example.com")),
        ("notes".to_string(), t("")),
    ])
}

#[test]
fn converts_all_keys() {
    let mut values = base();
    values.insert(
        "customFields".into(),
        EditValue::List(vec![
            field("PIN", "Code", "1234", true),
            field("", "New", "x", false),
        ]),
    );
    values.insert("removedFields".into(), EditValue::List(vec![t("Old")]));

    let uuid = Uuid::new_v4();
    let edit = RxEntryEdit::from_values(uuid, &values).unwrap();

    assert_eq!(edit.uuid, uuid);
    assert_eq!(edit.title.as_str(), "Title");
    assert_eq!(edit.password.as_deref(), Some("secret"));
    assert_eq!(edit.removed_fields, vec!["Old".to_string()]);
    assert_eq!(edit.custom_fields.len(), 2);
    assert_eq!(edit.custom_fields[0].original_name.as_deref(), Some("PIN"));
    assert_eq!(edit.custom_fields[0].name, "Code");
    assert!(edit.custom_fields[0].protected);
    assert_eq!(edit.custom_fields[1].original_name, None);
    assert!(!edit.custom_fields[1].protected);
}

#[test]
fn values_over_restores_the_edit() {
    let mut values = base();
    let mut read_only = field("", "otp", "x", false);
    if let EditValue::Map(map) = &mut read_only {
        map.insert("editable".to_string(), EditValue::Flag(false));
    }
    values.insert(
        "customFields".into(),
        EditValue::List(vec![field("", "PIN", "1", true), read_only.clone()]),
    );
    let mut edited = base();
    edited.insert("password".into(), t("changed"));
    edited.insert(
        "customFields".into(),
        EditValue::List(vec![field("PIN", "Code", "2", true)]),
    );
    edited.insert("removedFields".into(), EditValue::List(vec![t("Old")]));
    let edit = RxEntryEdit::from_values(Uuid::nil(), &edited).unwrap();

    let over = edit.values_over(values);
    assert_eq!(over.get("password"), Some(&t("changed")));
    assert_eq!(
        over.get("removedFields"),
        Some(&EditValue::List(vec![t("Old")]))
    );
    let Some(EditValue::List(fields)) = over.get("customFields") else {
        panic!("no custom fields");
    };
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[1], read_only);
    let mut expected = field("PIN", "Code", "2", true);
    if let EditValue::Map(map) = &mut expected {
        map.insert("editable".to_string(), EditValue::Flag(true));
    }
    assert_eq!(fields[0], expected);
}

#[test]
fn custom_and_removed_fields_are_optional() {
    let edit = RxEntryEdit::from_values(Uuid::new_v4(), &base()).unwrap();
    assert!(edit.custom_fields.is_empty());
    assert!(edit.removed_fields.is_empty());
}

#[test]
fn missing_text_value_fails() {
    let mut values = base();
    values.remove("title");
    assert!(RxEntryEdit::from_values(Uuid::new_v4(), &values).is_err());
}

#[test]
fn missing_secret_values_are_absent() {
    let mut values = base();
    values.remove("password");
    let mut pin = field("PIN", "PIN", "1234", true);
    if let EditValue::Map(map) = &mut pin {
        map.remove("value");
    }
    values.insert("customFields".into(), EditValue::List(vec![pin]));

    let edit = RxEntryEdit::from_values(Uuid::new_v4(), &values).unwrap();
    assert!(edit.password.is_none());
    assert!(edit.custom_fields[0].value.is_none());

    let over = edit.values_over(base());
    assert_eq!(over.get("password"), Some(&t("secret")));
}

#[test]
fn malformed_field_fails() {
    let mut values = base();
    values.insert(
        "customFields".into(),
        EditValue::List(vec![EditValue::Map(HashMap::from([(
            "name".to_string(),
            t("x"),
        )]))]),
    );
    assert!(RxEntryEdit::from_values(Uuid::new_v4(), &values).is_err());
}

fn problems_of(fields: Vec<EditValue>) -> Vec<(usize, String)> {
    let mut values = base();
    values.insert("customFields".into(), EditValue::List(fields));
    validate_edit_values(&values)
        .into_iter()
        .map(|p| (p.index.unwrap(), p.message))
        .collect()
}

#[test]
fn blank_new_row_is_dropped() {
    let mut values = base();
    values.insert(
        "customFields".into(),
        EditValue::List(vec![
            field("", "  ", "", false),
            field("", "Kept", "x", false),
            field("PIN", "", "", false),
        ]),
    );
    let edit = RxEntryEdit::from_values(Uuid::new_v4(), &values).unwrap();
    assert_eq!(edit.custom_fields.len(), 2);
    assert_eq!(edit.custom_fields[0].name, "Kept");
    assert_eq!(edit.custom_fields[1].original_name.as_deref(), Some("PIN"));
    assert!(problems_of(vec![field("", "", "", false)]).is_empty());
}

#[test]
fn value_without_name_is_a_problem_at_its_row() {
    let problems = problems_of(vec![
        field("", "", "", false),
        field("", "Ok", "1", false),
        field("", "", "secret", false),
    ]);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].0, 2);
}

#[test]
fn duplicate_name_is_a_problem_on_the_second_row() {
    let problems = problems_of(vec![
        field("", "Dup", "1", false),
        field("", "Dup", "2", false),
    ]);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].0, 1);
}

#[test]
fn reserved_names_are_problems() {
    let problems = problems_of(vec![
        field("", "Password", "1", false),
        field("", "ok", "1", false),
        field("", "_etm_template_uuid", "1", false),
    ]);
    let rows: Vec<usize> = problems.iter().map(|p| p.0).collect();
    assert_eq!(rows, vec![0, 2]);
}

fn row(pairs: &[(&str, &str)]) -> EditValue {
    EditValue::Map(
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), t(value)))
            .collect(),
    )
}

#[test]
fn url_list_round_trips() {
    let mut values = base();
    values.insert("urls".into(), EditValue::List(vec![t("a"), t("b"), t("c")]));
    let edit = RxEntryEdit::from_values(Uuid::nil(), &values).unwrap();
    assert_eq!(edit.url.as_str(), "a");
    assert_eq!(edit.additional_urls.as_ref().unwrap().len(), 2);
    let over = edit.values_over(base());
    assert_eq!(
        over.get("urls"),
        Some(&EditValue::List(vec![t("a"), t("b"), t("c")]))
    );

    let edit = RxEntryEdit::from_values(Uuid::nil(), &base()).unwrap();
    assert!(edit.additional_urls.is_none());
    assert_eq!(edit.url.as_str(), "https://example.com");
}

#[test]
fn picked_files_resolve_by_token() {
    let mut values = base();
    values.insert(
        "attachments".into(),
        EditValue::List(vec![
            row(&[("name", "old.txt"), ("state", "removed")]),
            row(&[("name", "new.txt"), ("state", "added"), ("token", "t1")]),
            row(&[("name", "kept.txt"), ("state", "kept")]),
        ]),
    );
    values.insert(
        "icon".into(),
        row(&[("kind", "new"), ("id", ""), ("token", "t2")]),
    );
    let files = EditFiles::from([
        ("t1".to_string(), secstr::SecStr::new(b"hello".to_vec())),
        ("t2".to_string(), secstr::SecStr::new(b"png".to_vec())),
    ]);
    let edit = RxEntryEdit::from_values_with_files(Uuid::nil(), &values, &files).unwrap();
    assert_eq!(edit.removed_attachments, vec!["old.txt".to_string()]);
    assert_eq!(edit.added_attachments[0].name, "new.txt");
    assert_eq!(
        edit.added_attachments[0].data.as_ref().map(|d| d.unsecure().to_vec()),
        Some(b"hello".to_vec())
    );
    assert!(matches!(edit.icon, Some(RxIconEdit::New(Some(_)))));

    assert!(RxEntryEdit::from_values_with_files(Uuid::nil(), &values, &EditFiles::new()).is_err());
    let lenient = RxEntryEdit::from_values(Uuid::nil(), &values).unwrap();
    assert!(lenient.added_attachments[0].data.is_none());
}

#[test]
fn a_repeated_attachment_name_is_a_problem_at_its_row() {
    let mut values = base();
    values.insert(
        "attachments".into(),
        EditValue::List(vec![
            row(&[("name", "a.txt"), ("state", "kept")]),
            row(&[("name", "a.txt"), ("state", "added")]),
            row(&[("name", "b.txt"), ("state", "removed")]),
            row(&[("name", "b.txt"), ("state", "added")]),
        ]),
    );
    let problems = validate_edit_values(&values);
    assert_eq!(problems.len(), 1);
    assert_eq!((problems[0].part, problems[0].index), ("attachment", Some(1)));
}

#[test]
fn two_factor_settings_read_from_the_map() {
    let mut values = base();
    values.insert(
        "otp".into(),
        EditValue::Map(HashMap::from([
            ("present".to_string(), EditValue::Flag(true)),
            ("secret".to_string(), t("JBSWY3DPEHPK3PXP")),
            ("kind".to_string(), t("totp")),
            ("digits".to_string(), t("8")),
            ("period".to_string(), t("60")),
            ("algorithm".to_string(), t("SHA512")),
            ("issuer".to_string(), t("Ex")),
            ("account".to_string(), t("bob")),
        ])),
    );
    let edit = RxEntryEdit::from_values(Uuid::nil(), &values).unwrap();
    let otp = edit.otp.as_ref().unwrap();
    assert_eq!((otp.digits, otp.period), (8, 60));
    assert_eq!(otp.algorithm, crate::rx::RxOtpAlgorithm::Sha512);
    let over = edit.values_over(base());
    let Some(EditValue::Map(map)) = over.get("otp") else {
        panic!("no otp");
    };
    assert_eq!(map.get("digits"), Some(&t("8")));

    values.insert(
        "otp".into(),
        EditValue::Map(HashMap::from([("present".to_string(), EditValue::Flag(false))])),
    );
    let edit = RxEntryEdit::from_values(Uuid::nil(), &values).unwrap();
    assert!(edit.otp.unwrap().remove);
}

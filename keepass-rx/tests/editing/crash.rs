use crate::harness::*;
use keepass::db::EntryId;
use keepassrx::rx::{
    NoHooks, RxEdit, RxEntryDelete, RxEntryEdit, RxEntryRestore, SaveHooks, SaveStep,
    open::read_database, save_database,
};
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::Command;
use uuid::Uuid;

const STEP_VAR: &str = "KPRX_CRASH_AT";
const VAULT_VAR: &str = "KPRX_CRASH_VAULT";
const TARGET: &str = "Full Entry";
const KIND_VAR: &str = "KPRX_CRASH_KIND";
const NEW_PASSWORD: &str = "changed-pass";
const NEW_UUID: Uuid = Uuid::from_u128(1);
const SIGABRT: i32 = 6;

struct AbortAt(SaveStep);

impl SaveHooks for AbortAt {
    fn before(&self, step: SaveStep) -> io::Result<()> {
        if step == self.0 {
            std::process::abort();
        }
        Ok(())
    }
}

fn step_named(name: &str) -> SaveStep {
    ALL_STEPS
        .into_iter()
        .find(|step| format!("{step:?}") == name)
        .unwrap_or_else(|| panic!("unknown step {name}"))
}

fn bin_edit(kind: &str, uuid: Uuid) -> RxEdit {
    match kind {
        "restore" => RxEdit::RestoreEntry(RxEntryRestore { uuid }),
        _ => RxEdit::DeleteEntry(RxEntryDelete {
            uuid,
            permanent: kind == "delete-permanently",
        }),
    }
}

#[test]
fn crash_child() {
    let (Ok(step), Ok(path)) = (std::env::var(STEP_VAR), std::env::var(VAULT_VAR)) else {
        return;
    };
    let path = PathBuf::from(path);
    let (db, src) = read_database(&path, key()).expect("open");
    let uuid = entry_uuid(&db, TARGET);
    let edit = match std::env::var(KIND_VAR).as_deref() {
        Ok("create") => RxEdit::UpdateEntry(Box::new(RxEntryEdit {
            uuid: NEW_UUID,
            new_in: Some(db.root().id().uuid()),
            title: s("New"),
            ..Default::default()
        })),
        Ok("edit") => password_edit(&db, uuid, NEW_PASSWORD),
        kind => bin_edit(kind.expect("kind"), uuid),
    };
    let backup = path
        .parent()
        .expect("parent")
        .join(BACKUP_DIR)
        .join("db.bak");
    let _ = save_database(
        &src,
        key(),
        &backup,
        |db| edit.apply(db).map_err(Into::into),
        |_| Ok(()),
        &AbortAt(step_named(&step)),
    );
    std::process::exit(0);
}

fn crash(vault: &TestVault, step: SaveStep, kind: &str) {
    let status = Command::new(std::env::current_exe().expect("current exe"))
        .args(["--exact", "crash::crash_child", "--test-threads=1"])
        .env(STEP_VAR, format!("{step:?}"))
        .env(VAULT_VAR, vault.path())
        .env(KIND_VAR, kind)
        .status()
        .expect("spawn child");
    assert_eq!(status.signal(), Some(SIGABRT), "{step:?}: {status:?}");
}

#[test]
fn a_crash_while_creating_does_all_or_nothing() {
    for step in ALL_STEPS {
        let vault = TestVault::from_fixture(FULL);
        crash(&vault, step, "create");
        let created = vault
            .reopen_raw()
            .entry(EntryId::from_uuid(NEW_UUID))
            .is_some();
        assert_eq!(created, after_swap(step), "{step:?}");
    }
}

fn after_swap(step: SaveStep) -> bool {
    step_index(step) > step_index(SaveStep::SwapDatabase)
}

fn crash_then_apply(kind: &str, binned: bool) {
    for step in ALL_STEPS {
        let vault = TestVault::from_fixture(FULL);
        let uuid = entry_uuid(&vault.reopen_raw(), TARGET);
        if binned {
            vault.save_now(&bin_edit("delete", uuid));
        }
        crash(&vault, step, kind);

        let edit = bin_edit(kind, uuid);
        let applied = vault.open().0.already_applied(&edit);
        assert_eq!(applied, after_swap(step), "{kind} {step:?}");
        if !applied {
            vault.save_now(&edit);
        }
        assert!(vault.open().0.already_applied(&edit), "{kind} {step:?}");
    }
}

#[test]
fn a_crashed_delete_can_be_applied_afterwards() {
    crash_then_apply("delete", false);
}

#[test]
fn a_crashed_permanent_delete_can_be_applied_afterwards() {
    crash_then_apply("delete-permanently", true);
}

#[test]
fn a_crashed_restore_can_be_applied_afterwards() {
    crash_then_apply("restore", true);
}

#[test]
fn a_crash_at_any_step_leaves_an_openable_database() {
    for step in ALL_STEPS {
        let vault = TestVault::from_fixture(FULL);
        let before = vault.bytes();
        let raw = vault.reopen_raw();
        let uuid = entry_uuid(&raw, TARGET);
        let old_password = password_of(&raw, uuid);

        crash(&vault, step, "edit");

        let after = vault.reopen_raw();
        let password = password_of(&after, uuid);
        assert!(
            password == old_password || password == NEW_PASSWORD,
            "{step:?}: {password}"
        );
        if step_index(step) <= step_index(SaveStep::SwapDatabase) {
            assert_eq!(vault.bytes(), before, "{step:?}");
            assert_eq!(password, old_password, "{step:?}");
        } else {
            assert_eq!(password, NEW_PASSWORD, "{step:?}");
        }
        vault
            .save(&vault.source(), None, &NoHooks)
            .expect("save after crash");
    }
}

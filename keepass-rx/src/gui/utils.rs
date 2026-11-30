use anyhow::{Result, anyhow};
use chrono::{DateTime, Datelike, Local, Timelike};
use log::{debug, error, info, warn};
use qmeta_async::with_executor;
use std::fs::{create_dir_all, remove_dir_all};
use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;

use dirs::data_dir;

use std::str::FromStr;
use uuid::Uuid;

use secstr::SecUtf8;
use unicase::UniCase;
use zeroize::Zeroizing;

use super::actor::{
    ChangeEntry, DiscardDraft, GetEntryForEdit, GetGroup, GetMoveTargets, GetNewEntryForEdit,
    GetNewGroup,
    ResolveStagedEdit, SaveCredential, SaveDraft, SaveEntry, StagedChoice,
};
use super::{KeepassRx, RxDbType};
use crate::rx::{
    EditFiles, RxEdit, RxEntryDelete, RxEntryEdit, RxEntryRestore, RxGroupDelete, RxGroupEdit,
    RxGroupRestore, RxMove, edit_values_from_map, validate_edit_values,
};
use qmetaobject::{QDate, QDateTime, QString, QTime, QVariant, QVariantList, QVariantMap};

#[cfg(not(feature = "sailfish"))]
const APP_ID: &'static str = "keepassrx.projectmoon";
// Sailjail confines the app to ~/.local/share/<desktop-name>, so on Sailfish the
// data directory must match the harbour app name.
#[cfg(feature = "sailfish")]
const APP_ID: &'static str = "harbour-keepassrx";

/// Old messed up data path, that had the app ID twice.
pub fn app_data_path() -> PathBuf {
    let data_dir = data_dir().expect("no data dir?");
    PathBuf::from(data_dir).join(APP_ID)
}

pub fn imported_databases_path() -> PathBuf {
    PathBuf::from(app_data_path()).join("imported")
}

pub fn synced_databases_path() -> PathBuf {
    PathBuf::from(app_data_path()).join("synced")
}

pub fn exported_attachments_path() -> PathBuf {
    PathBuf::from(app_data_path()).join("exports")
}

pub fn db_path_for_type(db_type: RxDbType) -> PathBuf {
    match db_type {
        RxDbType::Imported => imported_databases_path(),
        RxDbType::Synced => synced_databases_path(),
    }
}

/// Perform random migrations and file moves from old versions of the
/// app. This is not a proper migration facility, but rather a quick
/// hack job to update directory structures to what they should be.
pub fn move_old_dirs_and_files() -> Result<()> {
    // Original version of the app stored only one database at
    // db.kdbx. This moves it into the new multiple DB directory
    // structure.
    let old_db_path = app_data_path().join("db.kdbx");

    if old_db_path.exists() {
        let dest = imported_databases_path().join("db.kdbx");
        match std::fs::copy(&old_db_path, dest) {
            Ok(_) => {
                info!("Copied old db.kdbx to imported directory");
                if let Err(err) = std::fs::remove_file(old_db_path) {
                    warn!("Failed to remove old db.kdbx: {}", err);
                }
            }
            Err(err) => error!("Failed to copy old db.kdbx: {}", err),
        }
    }

    // Older versions of the app had a messed up data directory that
    // had the app ID twice: keepassrx.projectmoon/keepassrx.projectmoon.
    // This was caused by the synced and imported db path functions
    // appending APP_ID after calling app_data_dir().
    let incorrect_data_dir = app_data_path().join(APP_ID);
    if incorrect_data_dir.exists() {
        // Move all files and folders in this directory up one.
        let parent = incorrect_data_dir
            .parent()
            .expect("Old data directory has no parent?");

        info!(
            "Moving data from incorrect data directory: {:?}",
            std::fs::canonicalize(&incorrect_data_dir)?
        );

        for entry in std::fs::read_dir(&incorrect_data_dir)? {
            debug!("Processing entry: {:?}", entry);
            let entry = entry?;
            let src = std::fs::canonicalize(entry.path())?;
            let dest = parent.join(&entry.file_name());
            let abs_dst = parent.join(&src).canonicalize();
            let abs_dst = abs_dst.as_ref().unwrap_or(&dest);

            info!("Moving '{}' to: '{}'", src.display(), abs_dst.display());

            // If destination already exists, nuke it.
            match dest {
                ref dir if dir.exists() && dir.is_dir() => {
                    warn!("Removing existing directory: {}", dir.display());
                    std::fs::remove_dir_all(dir)?;
                }
                ref file if file.exists() => {
                    warn!("Removing existing file: {}", file.display());
                    std::fs::remove_file(&file)?;
                }
                _ => (),
            }

            std::fs::rename(src, dest)?;
        }

        // Now finally remove the bad data dir.
        std::fs::remove_dir_all(&incorrect_data_dir)?;
    }

    Ok(())
}

pub fn import_database_file(path: &str) -> Result<(String, QDateTime)> {
    let source = Path::new(&path);
    let db_name = source
        .file_name()
        .ok_or(anyhow!("No filename found"))?
        .to_string_lossy()
        .into_owned();

    let dest_dir = imported_databases_path();
    let dest = dest_dir.join(&db_name);

    if source == dest {
        return Err(anyhow!("Trying to copy source to the same destination"));
    }

    debug!("Making directory: {}", dest_dir.display());
    create_dir_all(&dest_dir)?;

    info!(
        "Copying database from {} to {}",
        source.display(),
        dest.display()
    );

    if dest.exists() && dest.is_dir() {
        warn!(
            "{} is a directory for some reason. Removing.",
            dest.display()
        );
        remove_dir_all(&dest)?;
    }

    let bytes_copied = std::fs::copy(&source, &dest)?;
    info!("Copied {} bytes", bytes_copied);

    let modified = dest.metadata()?.modified()?;
    Ok((db_name, qdatetime_from_system_time(modified)))
}

pub fn save_entry_message(
    entry_uuid: &QString,
    values: QVariantMap,
    credential: &QString,
    files: &EditFiles,
) -> Result<SaveEntry, String> {
    let uuid = Uuid::from_str(&entry_uuid.to_string()).map_err(|err| err.to_string())?;
    let edit = RxEntryEdit::from_values_with_files(uuid, &edit_values_from_map(values), files)
        .map_err(|err| err.to_string())?;
    Ok(SaveEntry {
        edit,
        credential: SaveCredential::from_input(&credential.to_string()),
    })
}

pub fn entry_edit_problems(values: QVariantMap) -> QVariantList {
    validate_edit_values(&edit_values_from_map(values))
        .into_iter()
        .filter_map(|problem| {
            let (part, index) = match (problem.part, problem.index) {
                ("field", Some(index)) => ("name", i32::try_from(index).ok()?),
                ("field", None) => return None,
                (part, index) => (
                    part,
                    index.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1),
                ),
            };
            let mut map = QVariantMap::default();
            map.insert("index".into(), QVariant::from(index));
            map.insert("part".into(), QVariant::from(QString::from(part)));
            map.insert(
                "message".into(),
                QVariant::from(QString::from(problem.message)),
            );
            Some(QVariant::from(map))
        })
        .collect()
}

pub fn qstring_to_secure_utf8(value: &QString) -> SecUtf8 {
    let utf16 = value.to_slice();
    let mut utf8 = Zeroizing::new(Vec::with_capacity(utf16.len() * 3));

    for ch in char::decode_utf16(utf16.iter().copied()) {
        let ch = ch.unwrap_or(char::REPLACEMENT_CHARACTER);
        let mut buf = Zeroizing::new([0u8; 4]);
        utf8.extend_from_slice(ch.encode_utf8(&mut *buf).as_bytes());
    }

    std::str::from_utf8(&utf8)
        .ok()
        .and_then(|s| SecUtf8::from_str(s).ok())
        .unwrap_or_else(|| SecUtf8::from(""))
}

pub fn qdatetime_from_system_time(time: SystemTime) -> QDateTime {
    let local: DateTime<Local> = time.into();
    let date = QDate::from_y_m_d(local.year(), local.month() as i32, local.day() as i32);
    let time = QTime::from_h_m_s_ms(
        local.hour() as i32,
        local.minute() as i32,
        Some(local.second() as i32),
        Some(local.timestamp_subsec_millis() as i32),
    );

    QDateTime::from_date_time_local_timezone(date, time)
}

impl KeepassRx {
    pub(super) fn list_databases(&self) -> Result<()> {
        fn last_modified_datetime(db: &std::fs::DirEntry) -> Result<QDateTime> {
            Ok(qdatetime_from_system_time(db.metadata()?.modified()?))
        }

        let want_file = |db: &std::fs::DirEntry| -> bool {
            match db.file_name().into_string() {
                Ok(file_str) => file_str.ends_with(".kdbx") || file_str.ends_with(".kdb"),
                Err(os_str) => {
                    let file_str = os_str.to_string_lossy();
                    file_str.ends_with(".kdbx") || file_str.ends_with(".kdb")
                }
            }
        };

        create_dir_all(&imported_databases_path())?;
        create_dir_all(&synced_databases_path())?;

        let imported_dbs = std::fs::read_dir(imported_databases_path())?;
        let synced_dbs = std::fs::read_dir(synced_databases_path())?;
        let mut dbs = vec![];

        struct DbListing(std::fs::DirEntry, RxDbType);

        for db in imported_dbs {
            let db = db?;
            if want_file(&db) {
                dbs.push(DbListing(db, RxDbType::Imported));
            }
        }

        for db in synced_dbs {
            let db = db?;
            if want_file(&db) {
                dbs.push(DbListing(db, RxDbType::Synced));
            }
        }

        dbs.sort_by(|DbListing(this, _), DbListing(that, _)| {
            let name1 = UniCase::new(this.file_name().to_string_lossy()).to_folded_case();
            let name2 = UniCase::new(that.file_name().to_string_lossy()).to_folded_case();
            name1.cmp(&name2)
        });

        for DbListing(db, db_type) in dbs {
            let last_modified = last_modified_datetime(&db)?;
            self.databaseImported(
                QString::from(db.file_name().to_string_lossy().to_string()),
                db_type,
                last_modified,
            );
        }

        Ok(())
    }

    #[with_executor]
    pub(super) fn resolve_staged_edit(&self, choice: QString) {
        match StagedChoice::parse(&choice.to_string()) {
            Ok(choice) => {
                actix::spawn(self.actor_ref().send(ResolveStagedEdit(choice)));
            }
            Err(err) => self.stagedEditFailed(QString::from(err.to_string())),
        }
    }

    #[with_executor]
    pub(super) fn get_entry_for_edit(&self, entry_uuid: QString) {
        match Uuid::from_str(&entry_uuid.to_string()) {
            Ok(entry_uuid) => {
                actix::spawn(self.actor_ref().send(GetEntryForEdit { entry_uuid }));
            }
            Err(err) => self.errorReceived(err.to_string()),
        }
    }

    #[with_executor]
    pub(super) fn get_new_entry_for_edit(&self, entry_uuid: QString, group_uuid: QString) {
        let parse = |uuid: QString| Uuid::from_str(&uuid.to_string());
        match (parse(entry_uuid), parse(group_uuid)) {
            (Ok(entry_uuid), Ok(group_uuid)) => {
                actix::spawn(self.actor_ref().send(GetNewEntryForEdit {
                    entry_uuid,
                    group_uuid,
                }));
            }
            (Err(err), _) | (_, Err(err)) => self.errorReceived(err.to_string()),
        }
    }

    #[with_executor]
    fn change_entry(
        &self,
        entry_uuid: QString,
        credential: QString,
        edit: impl FnOnce(Uuid) -> RxEdit,
    ) {
        match Uuid::from_str(&entry_uuid.to_string()) {
            Ok(uuid) => {
                actix::spawn(self.actor_ref().send(ChangeEntry {
                    edit: edit(uuid),
                    credential: SaveCredential::from_input(&credential.to_string()),
                }));
            }
            Err(err) => self.entrySaveFailed(QString::from(err.to_string()), false),
        }
    }

    pub(super) fn delete_entry(
        &self,
        entry_uuid: QString,
        permanent: bool,
        credential: QString,
    ) {
        self.change_entry(entry_uuid, credential, |uuid| {
            RxEdit::DeleteEntry(RxEntryDelete { uuid, permanent })
        });
    }

    #[with_executor]
    pub(super) fn get_group(&self, group_uuid: QString) {
        match Uuid::from_str(&group_uuid.to_string()) {
            Ok(group_uuid) => {
                actix::spawn(self.actor_ref().send(GetGroup { group_uuid }));
            }
            Err(err) => self.errorReceived(err.to_string()),
        }
    }

    pub(super) fn save_group(
        &self,
        group_uuid: QString,
        values: QVariantMap,
        credential: QString,
    ) {
        let values = edit_values_from_map(values);
        let edit = Uuid::from_str(&group_uuid.to_string())
            .map_err(|err| err.to_string())
            .and_then(|uuid| {
                RxGroupEdit::from_values_with_files(uuid, &values, &self.edit_files.borrow())
                    .map_err(|err| err.to_string())
            });
        match edit {
            Ok(edit) => {
                self.change_entry(group_uuid, credential, |_| RxEdit::UpdateGroup(edit))
            }
            Err(message) => self.entrySaveFailed(QString::from(message), false),
        }
    }

    #[with_executor]
    pub(super) fn get_new_group(&self, group_uuid: QString, parent_uuid: QString) {
        let parse = |uuid: QString| Uuid::from_str(&uuid.to_string());
        match (parse(group_uuid), parse(parent_uuid)) {
            (Ok(group_uuid), Ok(parent_uuid)) => {
                actix::spawn(self.actor_ref().send(GetNewGroup {
                    group_uuid,
                    parent_uuid,
                }));
            }
            (Err(err), _) | (_, Err(err)) => self.errorReceived(err.to_string()),
        }
    }

    #[with_executor]
    pub(super) fn get_move_targets(&self, item_uuid: QString) {
        match Uuid::from_str(&item_uuid.to_string()) {
            Ok(item_uuid) => {
                actix::spawn(self.actor_ref().send(GetMoveTargets { item_uuid }));
            }
            Err(err) => self.errorReceived(err.to_string()),
        }
    }

    pub(super) fn move_item(
        &self,
        uuid: QString,
        target_uuid: QString,
        credential: QString,
        group: bool,
    ) {
        match Uuid::from_str(&target_uuid.to_string()) {
            Ok(to) => self.change_entry(uuid, credential, |uuid| {
                let change = RxMove { uuid, to };
                if group {
                    RxEdit::MoveGroup(change)
                } else {
                    RxEdit::MoveEntry(change)
                }
            }),
            Err(err) => self.entrySaveFailed(QString::from(err.to_string()), false),
        }
    }

    pub(super) fn restore_group(&self, group_uuid: QString, credential: QString) {
        self.change_entry(group_uuid, credential, |uuid| {
            RxEdit::RestoreGroup(RxGroupRestore { uuid })
        });
    }

    pub(super) fn delete_group(
        &self,
        group_uuid: QString,
        permanent: bool,
        credential: QString,
    ) {
        self.change_entry(group_uuid, credential, |uuid| {
            RxEdit::DeleteGroup(RxGroupDelete { uuid, permanent })
        });
    }

    pub(super) fn restore_entry(&self, entry_uuid: QString, credential: QString) {
        self.change_entry(entry_uuid, credential, |uuid| {
            RxEdit::RestoreEntry(RxEntryRestore { uuid })
        });
    }

    #[with_executor]
    pub(super) fn save_entry(
        &self,
        entry_uuid: QString,
        values: QVariantMap,
        credential: QString,
    ) {
        let problems = entry_edit_problems(values.clone());
        if problems.len() > 0 {
            self.entryEditInvalid(problems);
            return;
        }
        match save_entry_message(&entry_uuid, values, &credential, &self.edit_files.borrow()) {
            Ok(message) => {
                actix::spawn(self.actor_ref().send(message));
            }
            Err(message) => self.entrySaveFailed(QString::from(message), false),
        }
    }

    pub(super) fn save_draft(&self, entry_uuid: QString, values: QVariantMap) {
        let files = self.edit_files.borrow();
        match save_entry_message(&entry_uuid, values, &QString::default(), &files) {
            Ok(message) => self.actor_ref().do_send(SaveDraft(message.edit)),
            Err(err) => warn!("Could not keep the unsaved changes: {err}"),
        }
    }

    pub(super) fn discard_draft(&self, entry_uuid: QString) {
        self.clear_edit_files();
        match Uuid::from_str(&entry_uuid.to_string()) {
            Ok(uuid) => self.actor_ref().do_send(DiscardDraft(uuid)),
            Err(err) => warn!("Could not discard the unsaved changes: {err}"),
        }
    }
}

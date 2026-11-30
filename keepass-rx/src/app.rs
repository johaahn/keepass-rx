use actix::Addr;
use anyhow::{Result, anyhow};
use libsodium_rs::utils::{SecureVec, vec_utils};
use qmeta_async::with_executor;
use qmetaobject::{QObject, QObjectBox};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::crypto::{EncryptedValue, MasterKey};
use crate::gui::actor::KeepassRxActor;
use crate::gui::settings::SettingsBridge;
use crate::rx::RxDatabase;
use crate::rx::RxSearchType;
use crate::rx::virtual_hierarchy::VirtualHierarchyType;

/// Hackity hack hack hack. Instead of having a running actor system
/// via qmeta_async and using Actix's registry, we'll just keep a
/// public global. Yes very good design.
#[derive(Debug)]
pub struct RxActors {
    pub(crate) gui_actor: Addr<KeepassRxActor>,
}

impl RxActors {
    pub fn set_app_actor(actor: Addr<KeepassRxActor>) {
        ACTORS
            .set(RxActors { gui_actor: actor })
            .expect("Actor addresses already set");
    }

    pub fn app_actor() -> Option<&'static Addr<KeepassRxActor>> {
        ACTORS.get().map(|actors| &actors.gui_actor)
    }
}

pub static ACTORS: OnceLock<RxActors> = OnceLock::new();

#[allow(dead_code)]
pub struct KeepassRxApp {
    pub(crate) app_state: Rc<QObjectBox<AppState>>,
    pub(crate) settings_bridge: Rc<QObjectBox<SettingsBridge>>,
}

#[derive(Clone)]
pub enum KeyFile {
    Unencrypted(Vec<u8>),
    Encrypted(EncryptedValue),
}

impl KeyFile {
    pub fn is_unencrypted(&self) -> bool {
        match self {
            KeyFile::Unencrypted(_) => true,
            _ => false,
        }
    }

    pub fn encrypt(self, master_key: &MasterKey) -> Result<KeyFile> {
        match self {
            KeyFile::Encrypted(_) => Ok(self),
            KeyFile::Unencrypted(bytes) => {
                let id = KEY_FILE_COUNTER.fetch_add(1, Ordering::SeqCst);
                let mut bytes_buf = vec_utils::secure_vec::<u8>(bytes.len())?;
                bytes_buf.copy_from_slice(bytes.as_slice());
                Ok(KeyFile::Encrypted(EncryptedValue::new(
                    master_key, id, bytes_buf,
                )?))
            }
        }
    }

    pub fn bytes_unencrypted(&self) -> Option<SecureVec<u8>> {
        match self {
            KeyFile::Unencrypted(bytes) => {
                let mut bytes_buf = vec_utils::secure_vec::<u8>(bytes.len()).ok()?;
                bytes_buf.copy_from_slice(bytes.as_slice());
                Some(bytes_buf)
            }
            _ => None,
        }
    }

    pub fn bytes(&self, master_key: &MasterKey) -> Result<SecureVec<u8>> {
        let value = match self {
            KeyFile::Unencrypted(bytes) => {
                let mut bytes_buf = vec_utils::secure_vec::<u8>(bytes.len())?;
                bytes_buf.copy_from_slice(bytes.as_slice());
                bytes_buf
            }
            KeyFile::Encrypted(value) => value.expose(master_key)?,
        };

        Ok(value)
    }
}

impl Zeroize for KeyFile {
    fn zeroize(&mut self) {
        match self {
            KeyFile::Unencrypted(bytes) => bytes.zeroize(),
            KeyFile::Encrypted(value) => value.zeroize(),
        }
    }
}

impl Default for KeyFile {
    fn default() -> Self {
        KeyFile::Unencrypted(vec![])
    }
}

static KEY_FILE_COUNTER: AtomicU64 = AtomicU64::new(1);

type ViewCallback = Box<dyn FnOnce(&VirtualHierarchyType)>;
type QueuedFills = Rc<RefCell<Vec<(Rc<VirtualHierarchyType>, ViewCallback)>>>;

#[derive(QObject, Default)]
#[allow(dead_code)]
pub struct AppState {
    base: qt_base_class!(trait QObject),
    settings: Option<Rc<QObjectBox<SettingsBridge>>>,

    deferred_views: RefCell<Vec<ViewCallback>>,
    queued_fills: QueuedFills,

    current_view: Option<Rc<VirtualHierarchyType>>,
    curr_db: Option<Rc<Zeroizing<RxDatabase>>>,

    master_key: Option<MasterKey>,
    db_key: Option<KeyFile>,
}

impl AppState {
    #[with_executor]
    pub fn new(settings: &Rc<QObjectBox<SettingsBridge>>) -> Self {
        Self {
            settings: Some(settings.clone()),
            ..Default::default()
        }
    }

    pub fn master_key(&self) -> Option<&MasterKey> {
        self.master_key.as_ref()
    }

    pub fn set_master_key(&mut self, master_key: Option<MasterKey>) {
        self.master_key = master_key;
    }

    #[allow(dead_code)]
    pub fn db_key(&self) -> Option<KeyFile> {
        self.db_key.clone()
    }

    pub fn db_key_ref(&self) -> Option<&KeyFile> {
        self.db_key.as_ref()
    }

    pub fn search_type(&self) -> RxSearchType {
        self.settings
            .as_ref()
            .expect("SettingsBridge unavailable")
            .pinned()
            .borrow()
            .get_search_type()
    }

    /// Whether a list of a container leaves an item out, because it is in
    /// the recycle bin and the bin is not shown.
    pub fn hides_item(&self, container: Uuid, item: Uuid) -> bool {
        let shown = self
            .settings
            .as_ref()
            .expect("SettingsBridge unavailable")
            .pinned()
            .borrow()
            .get_show_recycle_bin();
        !shown
            && self
                .curr_db_ref()
                .is_ok_and(|db| db.hidden_in(container, item))
    }

    pub fn set_search_type(&mut self, search_type: RxSearchType) {
        self.settings
            .as_mut()
            .expect("SettingsBridge unavailable")
            .pinned()
            .borrow_mut()
            .set_search_type(search_type)
    }

    pub fn set_db_key(&mut self, key: Option<KeyFile>) {
        self.db_key = key;
    }

    pub fn take_db_key(&mut self) -> Option<KeyFile> {
        self.db_key.take()
    }

    #[allow(dead_code)]
    pub fn curr_view(&self) -> Option<Rc<VirtualHierarchyType>> {
        self.current_view.clone()
    }

    pub fn curr_view_ref(&self) -> Option<&VirtualHierarchyType> {
        self.current_view.as_deref()
    }

    #[allow(dead_code)]
    pub fn curr_db(&self) -> Result<Rc<Zeroizing<RxDatabase>>> {
        let db = self.curr_db.clone().ok_or(anyhow!("No database set"))?;
        Ok(db)
    }

    pub fn curr_db_ref(&self) -> Result<&Zeroizing<RxDatabase>> {
        let db = self.curr_db.as_deref().ok_or(anyhow!("No database set"))?;
        Ok(db)
    }

    pub fn take_db(&mut self) -> Result<Zeroizing<RxDatabase>> {
        let db = self
            .curr_db
            .take()
            .ok_or(anyhow!("Unable to take ownership of database"))?;

        let db = Rc::try_unwrap(db)
            .map_err(|_| anyhow!("Database Rc still has lingering references"))?;
        Ok(db)
    }

    pub fn set_db(&mut self, db: Zeroizing<RxDatabase>) {
        self.curr_db.replace(Rc::new(db));
    }

    pub fn set_curr_view(&mut self, view: VirtualHierarchyType) {
        let view = Rc::new(view);
        for cb in self.deferred_views.take() {
            self.queue_fill(view.clone(), cb);
        }

        self.current_view.replace(view);
    }

    pub fn deferred_with_view(&self, cb: impl FnOnce(&VirtualHierarchyType) + 'static) {
        // Calling the callback from within AppState means we have the
        // RefCells that AppState is encapsulated in potentially
        // panic. Spawn the closure on actix, this ensures the borrow
        // of self will have ended.
        if let Some(view) = self.curr_view() {
            self.queue_fill(view, Box::new(cb));
        } else {
            self.deferred_views.borrow_mut().push(Box::new(cb));
        }
    }

    fn queue_fill(&self, view: Rc<VirtualHierarchyType>, cb: ViewCallback) {
        let mut queued = self.queued_fills.borrow_mut();
        let first = queued.is_empty();
        queued.push((view, cb));
        if first {
            let queued_fills = self.queued_fills.clone();
            actix::spawn(async move {
                for (view, cb) in queued_fills.take() {
                    cb(view.as_ref());
                }
            });
        }
    }
}

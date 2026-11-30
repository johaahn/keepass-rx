//! Qt 5.6 has no `qml_register_enum`, so Sailfish uses singletons.

#[cfg(feature = "sailfish")]
use qmetaobject::{QSingletonInit, prelude::*};

use crate::rx::RxEdit;

#[derive(Clone, Copy, Debug, PartialEq, Eq, QEnum)]
#[repr(i32)]
pub enum RxStagedKind {
    Update,
    Delete,
    DeletePermanently,
    Restore,
}

impl From<&RxEdit> for RxStagedKind {
    fn from(edit: &RxEdit) -> Self {
        match edit {
            RxEdit::UpdateEntry(_) | RxEdit::UpdateGroup(_) => Self::Update,
            RxEdit::MoveEntry(_) | RxEdit::MoveGroup(_) => Self::Update,
            RxEdit::DeleteEntry(delete) if delete.permanent => Self::DeletePermanently,
            RxEdit::DeleteGroup(delete) if delete.permanent => Self::DeletePermanently,
            RxEdit::DeleteEntry(_) | RxEdit::DeleteGroup(_) => Self::Delete,
            RxEdit::RestoreEntry(_) | RxEdit::RestoreGroup(_) => Self::Restore,
        }
    }
}

#[cfg(feature = "sailfish")]
#[derive(QObject)]
#[allow(non_snake_case)]
pub struct RxStagedKindEnum {
    base: qt_base_class!(trait QObject),
    update: qt_property!(i32; CONST),
    delete: qt_property!(i32; CONST),
    deletePermanently: qt_property!(i32; CONST),
    restore: qt_property!(i32; CONST),
}

#[cfg(feature = "sailfish")]
impl Default for RxStagedKindEnum {
    fn default() -> Self {
        Self {
            base: Default::default(),
            update: RxStagedKind::Update as i32,
            delete: RxStagedKind::Delete as i32,
            deletePermanently: RxStagedKind::DeletePermanently as i32,
            restore: RxStagedKind::Restore as i32,
        }
    }
}

#[cfg(feature = "sailfish")]
impl QSingletonInit for RxStagedKindEnum {
    fn init(&mut self) {}
}

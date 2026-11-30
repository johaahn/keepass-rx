//! The icons the icon page offers.

use std::cell::RefCell;

use actor_macro::observing_model;
use qmetaobject::{SimpleListModel, prelude::*};
use uuid::Uuid;

use crate::app::AppState;
use crate::rx::builtin_icon_files;
use crate::rx::virtual_hierarchy::VirtualHierarchyType;

#[derive(Clone, Default, SimpleListItem)]
#[allow(non_snake_case)]
pub struct RxUiIcon {
    pub kind: QString,
    pub iconId: QString,
    pub path: QString,
}

impl RxUiIcon {
    fn builtin((id, file): (usize, &str)) -> Self {
        Self {
            kind: "builtin".into(),
            iconId: id.to_string().into(),
            path: file.into(),
        }
    }

    fn custom((uuid, path): (Uuid, &str)) -> Self {
        Self {
            kind: "custom".into(),
            iconId: uuid.to_string().into(),
            path: path.into(),
        }
    }
}

#[observing_model]
#[derive(QObject, Default)]
#[allow(non_snake_case)]
pub struct RxUiIconChoices {
    base: qt_base_class!(trait QObject),

    builtinIcons: qt_property!(RefCell<SimpleListModel<RxUiIcon>>; CONST),
    customIcons: qt_property!(RefCell<SimpleListModel<RxUiIcon>>; CONST),
    load: qt_method!(
        fn load(&self) {
            self.load_icons();
        }
    ),
}

impl RxUiIconChoices {
    fn init_from_state(&mut self, _: &AppState) {}
    fn init_from_view(&mut self, _: &VirtualHierarchyType) {}

    fn load_icons(&self) {
        let builtin = builtin_icon_files().enumerate().map(RxUiIcon::builtin);
        self.builtinIcons.borrow_mut().reset_data(builtin.collect());

        let Some(app_state) = self._app.as_pinned() else {
            return;
        };
        let app_state = app_state.borrow();
        if let Ok(db) = app_state.curr_db_ref() {
            let custom = db.custom_icons().map(RxUiIcon::custom);
            self.customIcons.borrow_mut().reset_data(custom.collect());
        }
    }
}

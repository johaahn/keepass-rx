//! The URL list of the entry being edited, as a model for the URL pages.

use std::collections::HashMap;

use qmetaobject::{
    QAbstractListModel, QByteArray, QModelIndex, QVariant, QVariantList, USER_ROLE, prelude::*,
};

use crate::rx::UrlRows;

const ROLE_ROW_ID: i32 = USER_ROLE;
const ROLE_URL: i32 = USER_ROLE + 1;
const ROLE_LABEL: i32 = USER_ROLE + 2;

#[derive(QObject, Default)]
#[allow(non_snake_case)]
pub struct RxUiUrlList {
    base: qt_base_class!(trait QAbstractListModel),
    rows: UrlRows,

    count: qt_property!(i32; READ row_count NOTIFY edited),
    edited: qt_signal!(),

    load: qt_method!(
        fn load(&mut self, urls: QVariantList) {
            let urls = urls.into_iter().map(|url| url.to_qstring().to_string());
            self.load_urls(urls);
        }
    ),
    urls: qt_method!(
        fn urls(&self) -> QVariantList {
            let rows = self.rows.iter();
            rows.map(|row| QVariant::from(QString::from(row.url.as_str())))
                .collect()
        }
    ),
    store: qt_method!(
        fn store(&mut self, row_id: i32, url: QString) {
            self.store_url(row_id, &url.to_string());
        }
    ),
    remove: qt_method!(
        fn remove(&mut self, row_id: i32) {
            self.remove_row(row_id);
        }
    ),
    moveRow: qt_method!(
        fn moveRow(&mut self, from: i32, to: i32) {
            self.move_to(from, to);
        }
    ),
}

impl RxUiUrlList {
    /// The label depends on the position, so every row is announced.
    fn announce(&mut self) {
        let rows = self.row_count();
        if rows > 0 {
            let (first, last) = (self.row_index(0), self.row_index(rows - 1));
            self.data_changed(first, last);
        }
        self.edited();
    }

    fn load_urls(&mut self, urls: impl Iterator<Item = String>) {
        self.begin_reset_model();
        self.rows = UrlRows::new(urls);
        self.end_reset_model();
        self.edited();
    }

    fn store_url(&mut self, row_id: i32, url: &str) {
        let url = url.trim();
        if url.is_empty() {
            return;
        }
        match self.rows.position(row_id) {
            Some(position) => self.rows.set(position, url),
            None => {
                let end = self.row_count();
                self.begin_insert_rows(end, end);
                self.rows.push(url);
                self.end_insert_rows();
            }
        }
        self.announce();
    }

    fn remove_row(&mut self, row_id: i32) {
        if let Some(position) = self.rows.position(row_id) {
            self.begin_remove_rows(position as i32, position as i32);
            self.rows.remove(position);
            self.end_remove_rows();
            self.announce();
        }
    }

    fn move_to(&mut self, from: i32, to: i32) {
        let rows = 0..self.row_count();
        if from == to || !rows.contains(&from) || !rows.contains(&to) {
            return;
        }
        let before = if to > from { to + 1 } else { to };
        let root = QModelIndex::default();
        self.begin_move_rows(root, from, from, root, before);
        self.rows.move_row(from as usize, to as usize);
        self.end_move_rows();
        self.announce();
    }
}

impl QAbstractListModel for RxUiUrlList {
    fn row_count(&self) -> i32 {
        self.rows.len() as i32
    }

    fn data(&self, index: QModelIndex, role: i32) -> QVariant {
        let Some(row) = self.rows.get(index.row() as usize) else {
            return QVariant::default();
        };
        match role {
            ROLE_ROW_ID => row.id.into(),
            ROLE_URL => QString::from(row.url.as_str()).into(),
            ROLE_LABEL => QString::from(UrlRows::label(index.row() as usize)).into(),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> HashMap<i32, QByteArray> {
        HashMap::from([
            (ROLE_ROW_ID, "rowId".into()),
            (ROLE_URL, "url".into()),
            (ROLE_LABEL, "label".into()),
        ])
    }
}

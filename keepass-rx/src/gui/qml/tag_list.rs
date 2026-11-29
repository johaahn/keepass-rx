//! The tags of the entry being edited, for the tags field.

use qmetaobject::{QVariantList, prelude::*};

use crate::rx::TagRows;

fn to_list(tags: &[String]) -> QVariantList {
    let tags = tags.iter();
    tags.map(|tag| QVariant::from(QString::from(tag.as_str())))
        .collect()
}

#[derive(QObject, Default)]
#[allow(non_snake_case)]
pub struct RxUiTagList {
    base: qt_base_class!(trait QObject),
    rows: TagRows,

    tags: qt_property!(QVariantList; READ tag_list NOTIFY tagsChanged),
    tagsChanged: qt_signal!(),
    suggestions: qt_property!(QVariantList; READ suggestion_list NOTIFY suggestionsChanged),
    suggestionsChanged: qt_signal!(),

    load: qt_method!(
        fn load(&mut self, tags: QString, known: QVariantList) {
            let known = known.into_iter().map(|tag| tag.to_qstring().to_string());
            self.rows = TagRows::new(&tags.to_string(), known.collect());
            self.announce();
        }
    ),
    line: qt_method!(
        fn line(&self) -> QString {
            QString::from(self.rows.line())
        }
    ),
    typed: qt_method!(
        fn typed(&mut self, text: QString) -> QString {
            self.type_text(&text.to_string())
        }
    ),
    commit: qt_method!(
        fn commit(&mut self) {
            self.rows.commit();
            self.announce();
        }
    ),
    choose: qt_method!(
        fn choose(&mut self, tag: QString) {
            self.rows.choose(&tag.to_string());
            self.announce();
        }
    ),
    remove: qt_method!(
        fn remove(&mut self, tag: QString) {
            self.rows.remove(&tag.to_string());
            self.announce();
        }
    ),
}

impl RxUiTagList {
    fn tag_list(&self) -> QVariantList {
        to_list(self.rows.tags())
    }

    fn suggestion_list(&self) -> QVariantList {
        to_list(&self.rows.suggestions())
    }

    fn type_text(&mut self, text: &str) -> QString {
        let count = self.rows.tags().len();
        let rest = QString::from(self.rows.type_text(text));
        if self.rows.tags().len() != count {
            self.tagsChanged();
        }
        self.suggestionsChanged();
        rest
    }

    fn announce(&mut self) {
        self.tagsChanged();
        self.suggestionsChanged();
    }
}

use std::mem::take;
use std::str::FromStr;

use actor_macro::observing_model;
use anyhow::anyhow;
use gettextrs::npgettext;
use log::warn;
use qmetaobject::{QMetaType, QObject, QPointer, QString};
use uuid::Uuid;

use crate::app::AppState;
use crate::rx::virtual_hierarchy::{RxViewFeature, VirtualHierarchy, VirtualHierarchyType};
use crate::rx::{RxContainedRef, RxEntry, RxGroup, RxSavedSearch, RxTag, RxTemplate};

#[derive(QEnum, Clone, Default, Copy, PartialEq, Eq)]
#[repr(C)]
pub enum RxItemType {
    #[default]
    Entry,
    Group,
    Template,
    Tag,
    SavedSearch,
}

fn entry_type_from_string(qval: &QString) -> RxItemType {
    match qval.to_string().as_str() {
        "Group" => RxItemType::Group,
        "Entry" => RxItemType::Entry,
        "Template" => RxItemType::Template,
        "Tag" => RxItemType::Tag,
        "SavedSearch" => RxItemType::SavedSearch,
        _ => panic!("Invalid entry type: {}", qval),
    }
}

fn entry_type_to_string(entry_type: &RxItemType) -> QString {
    match entry_type {
        RxItemType::Group => "Group",
        RxItemType::Entry => "Entry",
        RxItemType::Template => "Template",
        RxItemType::Tag => "Tag",
        RxItemType::SavedSearch => "SavedSearch",
    }
    .into()
}

impl QMetaType for RxItemType {
    const CONVERSION_FROM_STRING: Option<fn(&QString) -> Self> = Some(entry_type_from_string);
    const CONVERSION_TO_STRING: Option<fn(&Self) -> QString> = Some(entry_type_to_string);
}

/// Create translatable string for counting a list of entries.
fn entry_count<T>(entries: &[T]) -> QString {
    format!(
        "{} {}",
        entries.len(),
        npgettext(
            "Count of password entries in a group/folder in the main list.",
            "entry",
            "entries",
            // Convert to usize without panicking
            entries.len().try_into().ok().unwrap_or(0u32)
        )
    )
    .into()
}

fn entry_count_len(len: usize) -> QString {
    format!(
        "{} {}",
        len,
        npgettext(
            "Count of password entries in a group/folder in the main list.",
            "entry",
            "entries",
            // Convert to usize without panicking
            len.try_into().ok().unwrap_or(0u32)
        )
    )
    .into()
}

#[observing_model]
#[derive(QObject, Default)]
#[allow(dead_code, non_snake_case)]
pub struct RxListItem {
    pub(super) base: qt_base_class!(trait QObject),
    pub(super) itemType: qt_property!(RxItemType; NOTIFY itemChanged),

    pub(super) entryUuid: qt_property!(QString; NOTIFY itemChanged),
    pub(super) parentUuid: qt_property!(QString; NOTIFY itemChanged),
    pub(super) title: qt_property!(QString; NOTIFY itemChanged),
    pub(super) subtitle: qt_property!(QString; NOTIFY itemChanged),
    pub(super) notes: qt_property!(QString; NOTIFY itemChanged),
    pub(super) description: qt_property!(QString; NOTIFY itemChanged),
    pub(super) url: qt_property!(QString; NOTIFY itemChanged),
    pub(super) iconPath: qt_property!(QString; NOTIFY itemChanged),
    pub(super) iconBuiltin: qt_property!(bool; NOTIFY itemChanged),
    pub(super) attachmentCount: qt_property!(i32; NOTIFY itemChanged),

    // A "feature" that changes how the item is rendered. For example,
    // displaying a 2FA code.
    pub(super) feature: qt_property!(RxViewFeature; NOTIFY itemChanged),

    // Mostly for password entries. Does not really apply to groups.
    pub(super) hasUsername: qt_property!(bool; NOTIFY itemChanged),
    pub(super) hasPassword: qt_property!(bool; NOTIFY itemChanged),
    pub(super) hasURL: qt_property!(bool; NOTIFY itemChanged),
    pub(super) hasTOTP: qt_property!(bool; NOTIFY itemChanged),

    itemChanged: qt_signal!(),
    refresh: qt_method!(
        fn refresh(&mut self) {
            self.reinit();
        }
    ),
    pending_change: bool,
}

trait InitFrom<T> {
    fn init_from(&mut self, value: T);
}

macro_rules! set_value {
    ($self:ident.$field:ident, $value:expr) => {
        if $self.$field != $value {
            $self.$field = $value;
            $self.pending_change = true;
        }
    };
}

impl RxListItem {
    fn init_from_state(&mut self, _: &AppState) {}
    fn init_from_view(&mut self, view: &VirtualHierarchyType) {
        let mut loader = || -> anyhow::Result<()> {
            let uuid = Uuid::from_str(&self.entryUuid.to_string())?;

            // TODO maybe we should change this to not fire changed
            // events until the end, due to the feature being set or
            // not.
            self.init_from(
                view.get(uuid)
                    .ok_or_else(|| anyhow!("{uuid} is not in the view"))?,
            );

            // Only allow available feature of list item if the
            // current UI container has it enabled.
            if view.feature() != self.feature {
                // warn!("Disabling unavailable UI feature in current container");
                self.feature = RxViewFeature::None;
                self.pending_change = true;
            }
            Ok(())
        };

        if let Err(err) = loader() {
            warn!("Could not load a list item: {err}");
            return;
        }
        if take(&mut self.pending_change) {
            self.itemChanged();
        }
    }

    pub fn init_from_virtual_root(&mut self, root_name: &str) {
        set_value!(self.itemType, RxItemType::Group);
        set_value!(self.entryUuid, QString::from(Uuid::default().to_string()));
        set_value!(self.parentUuid, QString::default());
        set_value!(self.feature, RxViewFeature::None);
        set_value!(self.description, QString::default());

        set_value!(self.hasUsername, false);
        set_value!(self.hasPassword, false);
        set_value!(self.hasURL, false);
        set_value!(self.hasTOTP, false);

        set_value!(self.iconPath, QString::default());
        set_value!(self.iconBuiltin, false);
        set_value!(self.title, QString::from(root_name));
        set_value!(self.subtitle, QString::from(""));
    }
}

impl InitFrom<RxContainedRef<'_>> for RxListItem {
    fn init_from(&mut self, value: RxContainedRef<'_>) {
        match value {
            RxContainedRef::Entry(entry) => self.init_from(entry.as_ref().as_ref()),
            RxContainedRef::Group(group) => self.init_from(group.as_ref().as_ref()),
            RxContainedRef::Template(template) => self.init_from(template.as_ref().as_ref()),
            RxContainedRef::Tag(tag) => self.init_from(tag.as_ref()),
            RxContainedRef::SavedSearch(saved_search) => self.init_from(saved_search.as_ref()),
            RxContainedRef::VirtualRoot(root_name) => {
                self.init_from_virtual_root(root_name.as_ref())
            }
        }
    }
}

impl InitFrom<&RxTag> for RxListItem {
    fn init_from(&mut self, value: &RxTag) {
        set_value!(self.itemType, RxItemType::Tag);
        set_value!(self.entryUuid, QString::from(value.uuid.to_string()));
        set_value!(self.parentUuid, QString::default());
        set_value!(self.feature, RxViewFeature::None);

        set_value!(self.hasUsername, false);
        set_value!(self.hasPassword, false);
        set_value!(self.hasURL, false);
        set_value!(self.hasTOTP, false);

        set_value!(self.iconPath, QString::default());
        set_value!(self.iconBuiltin, false);
        set_value!(self.title, QString::from(value.name.as_ref()));
        set_value!(self.subtitle, QString::from("Tag"));
        set_value!(self.description, entry_count(&value.entry_uuids));
    }
}

impl InitFrom<&RxTemplate> for RxListItem {
    fn init_from(&mut self, value: &RxTemplate) {
        set_value!(self.itemType, RxItemType::Template);
        set_value!(self.entryUuid, QString::from(value.uuid.to_string()));
        set_value!(self.parentUuid, QString::default());
        set_value!(self.feature, RxViewFeature::None);

        set_value!(self.hasUsername, false);
        set_value!(self.hasPassword, false);
        set_value!(self.hasURL, false);
        set_value!(self.hasTOTP, false);

        set_value!(
            self.iconPath,
            value
                .icon
                .icon_path()
                .map(QString::from)
                .unwrap_or_default()
        );

        set_value!(self.iconBuiltin, value.icon.is_builtin());
        set_value!(self.title, QString::from(value.name.as_ref()));
        set_value!(self.subtitle, QString::from("Template"));
        set_value!(self.description, entry_count(&value.entry_uuids));
    }
}

impl InitFrom<&RxSavedSearch> for RxListItem {
    fn init_from(&mut self, value: &RxSavedSearch) {
        set_value!(self.itemType, RxItemType::SavedSearch);
        set_value!(self.entryUuid, QString::from(value.uuid.to_string()));
        set_value!(self.parentUuid, QString::default());
        set_value!(self.feature, RxViewFeature::None);

        set_value!(self.hasUsername, false);
        set_value!(self.hasPassword, false);
        set_value!(self.hasURL, false);
        set_value!(self.hasTOTP, false);

        set_value!(self.iconPath, QString::default());
        set_value!(self.iconBuiltin, false);
        set_value!(self.title, QString::from(value.name.as_ref()));
        set_value!(self.subtitle, QString::from("Saved Search"));
        set_value!(self.description, QString::from(value.query.as_ref()));
    }
}

impl InitFrom<&RxEntry> for RxListItem {
    fn init_from(&mut self, value: &RxEntry) {
        set_value!(self.itemType, RxItemType::Entry);
        set_value!(self.entryUuid, QString::from(value.uuid.to_string()));
        set_value!(
            self.parentUuid,
            QString::from(value.parent_group.to_string())
        );
        set_value!(
            self.feature,
            if value.has_otp() {
                RxViewFeature::DisplayTwoFactorAuth
            } else {
                RxViewFeature::None
            }
        );

        set_value!(self.hasUsername, value.username().is_some());
        set_value!(self.hasPassword, value.password().is_some());
        set_value!(self.hasURL, value.url().is_some());
        set_value!(self.hasTOTP, value.raw_otp_value().is_some());

        set_value!(
            self.iconPath,
            value
                .icon
                .icon_path()
                .map(QString::from)
                .unwrap_or_default()
        );

        set_value!(self.iconBuiltin, value.icon.is_builtin());

        set_value!(
            self.url,
            value
                .url()
                .and_then(|url| url.value())
                .map(|url| QString::from(url.as_str()))
                .unwrap_or_default()
        );

        set_value!(
            self.title,
            value
                .title()
                .and_then(|title| title.value().map(|t| t.to_string()))
                .unwrap_or_else(|| "(Untitled)".to_string())
                .into()
        );

        set_value!(
            self.subtitle,
            value
                .username()
                .and_then(|username| username.value().map(|u| u.to_string()))
                .unwrap_or_else(|| "".to_string())
                .into()
        );

        set_value!(
            self.description,
            QString::from(match value.password() {
                Some(_) => "••••••",
                _ => "",
            })
        );
    }
}

impl InitFrom<RxEntry> for RxListItem {
    fn init_from(&mut self, value: RxEntry) {
        self.init_from(&value);
    }
}

impl InitFrom<&RxGroup> for RxListItem {
    fn init_from(&mut self, value: &RxGroup) {
        set_value!(self.itemType, RxItemType::Group);
        set_value!(self.entryUuid, QString::from(value.uuid.to_string()));
        set_value!(self.feature, RxViewFeature::None);

        set_value!(
            self.parentUuid,
            value
                .parent
                .map(|parent| QString::from(parent.to_string()))
                .unwrap_or_default()
        );

        set_value!(self.title, QString::from(value.name.as_str()));
        set_value!(self.subtitle, QString::from("Group"));
        set_value!(self.notes, QString::from(value.notes_line()));
        set_value!(
            self.description,
            entry_count_len(value.entries.len() + value.subgroups.len())
        );

        set_value!(
            self.iconPath,
            value
                .icon
                .icon_path()
                .map(QString::from)
                .unwrap_or_default()
        );

        set_value!(self.iconBuiltin, value.icon.is_builtin());

        set_value!(self.hasUsername, false);
        set_value!(self.hasPassword, false);
        set_value!(self.hasURL, false);
        set_value!(self.hasTOTP, false);
    }
}

impl InitFrom<RxGroup> for RxListItem {
    fn init_from(&mut self, value: RxGroup) {
        self.init_from(&value);
    }
}

#[cfg(test)]
mod tests {
    use super::{InitFrom, RxItemType, RxListItem};
    use crate::rx::{RxGroup, RxIcon, RxSavedSearch};
    use uuid::Uuid;

    #[test]
    fn saved_search_item_description_uses_query() {
        let search = RxSavedSearch::new(
            "My Search".to_string(),
            "title:github user:jeff".to_string(),
            vec![Uuid::new_v4(), Uuid::new_v4()],
        );

        let mut item = RxListItem::default();
        item.init_from(&search);

        assert!(item.itemType == RxItemType::SavedSearch);
        assert_eq!(item.title.to_string(), "My Search");
        assert_eq!(item.subtitle.to_string(), "Saved Search");
        assert_eq!(item.description.to_string(), "title:github user:jeff");
    }

    #[test]
    fn group_item_has_the_notes_line_and_the_icon() {
        let mut group = RxGroup::default();
        group.notes = Some("one\ntwo".into());
        group.icon = RxIcon::Builtin(0);

        let mut item = RxListItem::default();
        item.init_from(&group);

        assert_eq!(item.notes.to_string(), "one");
        assert!(item.iconBuiltin);
        assert!(!item.iconPath.to_string().is_empty());
    }
}

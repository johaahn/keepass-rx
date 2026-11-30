use keepass::db::{Group, GroupMut, Icon};
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::icons::RxIcon;

#[derive(Zeroize, ZeroizeOnDrop, Default, Clone)]
pub struct RxGroup {
    #[zeroize(skip)]
    pub uuid: Uuid,

    /// The parent UUID will be None if this is the root group.
    #[zeroize(skip)]
    pub parent: Option<Uuid>,

    pub name: String,

    pub notes: Option<String>,

    #[zeroize(skip)]
    pub icon: RxIcon,

    #[zeroize(skip)]
    pub subgroups: Vec<Uuid>,

    #[zeroize(skip)]
    pub entries: Vec<Uuid>,
}

impl RxGroup {
    pub fn new<'db>(
        mut group: GroupMut<'db>,
        subgroups: Vec<Uuid>,
        entries: Vec<Uuid>,
        parent: Option<Uuid>,
    ) -> Self {
        let icon = match group.icon().cloned() {
            Some(Icon::BuiltIn(id)) => RxIcon::Builtin(id),
            Some(Icon::Custom(id)) => group
                .custom_icon_mut()
                .as_ref()
                .map(|icon| RxIcon::Image {
                    uuid: id.uuid(),
                    data: icon.data.clone(),
                })
                .unwrap_or(RxIcon::None),
            _ => RxIcon::None,
        };

        Self {
            uuid: group.id().uuid(),
            name: std::mem::take(&mut group.name),
            notes: group.notes.take(),
            subgroups: subgroups,
            entries: entries,
            parent: parent,
            icon: icon,
        }
    }

    /// The first line of the notes, or an empty string without notes.
    pub fn notes_line(&self) -> &str {
        let notes = self.notes.as_deref().unwrap_or_default();
        notes.trim().lines().next().unwrap_or_default().trim_end()
    }
}

#[derive(Zeroize, ZeroizeOnDrop, Default, Clone)]
pub struct RxTemplate {
    #[zeroize(skip)]
    pub uuid: Uuid,
    pub name: String, // from the template's entry title.

    #[zeroize(skip)]
    pub icon: RxIcon,

    #[zeroize(skip)]
    pub entry_uuids: Vec<Uuid>,
}

#[derive(Zeroize, ZeroizeOnDrop, Default, Clone)]
pub struct RxTag {
    #[zeroize(skip)]
    pub uuid: Uuid,
    pub name: String,
    #[zeroize(skip)]
    pub entry_uuids: Vec<Uuid>,
}

impl RxTag {
    pub fn new(name: String, entry_uuids: Vec<Uuid>) -> Self {
        Self {
            uuid: Uuid::new_v4(), // TODO check for collision?
            name: name,
            entry_uuids: entry_uuids,
        }
    }
}

#[derive(Zeroize, ZeroizeOnDrop, Default, Clone)]
pub struct RxSavedSearch {
    #[zeroize(skip)]
    pub uuid: Uuid,
    pub name: String,
    pub query: String,
    #[zeroize(skip)]
    pub entry_uuids: Vec<Uuid>,
}

impl RxSavedSearch {
    pub fn new(name: String, query: String, entry_uuids: Vec<Uuid>) -> Self {
        let stable_id = format!("{name}\n{query}");
        Self {
            uuid: Uuid::new_v5(&Uuid::NAMESPACE_OID, stable_id.as_bytes()),
            name,
            query,
            entry_uuids,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes_line(notes: Option<&str>) -> String {
        let mut group = RxGroup::default();
        group.notes = notes.map(str::to_string);
        group.notes_line().to_string()
    }

    #[test]
    fn only_the_first_line_of_the_notes_is_shown() {
        assert_eq!(notes_line(Some("one")), "one");
        assert_eq!(notes_line(Some("one \r\ntwo")), "one");
        assert_eq!(notes_line(Some("\n\n one\ntwo")), "one");
    }

    #[test]
    fn blank_notes_have_no_line() {
        assert_eq!(notes_line(None), "");
        assert_eq!(notes_line(Some("")), "");
        assert_eq!(notes_line(Some(" \n ")), "");
    }
}

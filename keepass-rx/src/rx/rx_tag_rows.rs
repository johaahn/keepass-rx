//! The tags of the entry being edited, and the known tags that fit what is
//! being typed.

use super::rx_edit_extras::parse_tags;
use super::rx_entry::RxEntry;

const MAX_SUGGESTIONS: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct TagRows {
    tags: Vec<String>,
    known: Vec<String>,
    typed: String,
}

/// Every tag the entries have, sorted without regard to case.
pub fn known_tags<'a>(entries: impl Iterator<Item = &'a RxEntry>) -> Vec<String> {
    let mut known: Vec<String> = entries.flat_map(|entry| entry.tags().to_vec()).collect();
    known.sort_by_cached_key(|tag| (tag.to_lowercase(), tag.clone()));
    known.dedup();
    known
}

impl TagRows {
    pub fn new(tags: &str, known: Vec<String>) -> Self {
        Self {
            tags: parse_tags(tags),
            known,
            typed: String::new(),
        }
    }

    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// The tags as one line, with the tag that is still being typed.
    pub fn line(&self) -> String {
        let mut all = self.clone();
        all.commit();
        all.tags.join(", ")
    }

    /// Adds every tag that a separator ends, and returns the unfinished rest.
    pub fn type_text(&mut self, text: &str) -> &str {
        self.typed = match text.rsplit_once([',', ';']) {
            Some((done, rest)) => {
                self.add(done);
                rest.trim_start().to_string()
            }
            None => text.to_string(),
        };
        &self.typed
    }

    pub fn commit(&mut self) {
        let typed = std::mem::take(&mut self.typed);
        self.add(&typed);
    }

    pub fn choose(&mut self, tag: &str) {
        self.typed.clear();
        self.add(tag);
    }

    pub fn remove(&mut self, tag: &str) {
        self.tags.retain(|t| t != tag);
    }

    /// The known tags that contain the typed text and are not on the entry.
    pub fn suggestions(&self) -> Vec<String> {
        let typed = self.typed.trim().to_lowercase();
        if typed.is_empty() {
            return Vec::new();
        }
        self.known
            .iter()
            .filter(|tag| !self.tags.contains(tag) && tag.to_lowercase().contains(&typed))
            .take(MAX_SUGGESTIONS)
            .cloned()
            .collect()
    }

    fn add(&mut self, text: &str) {
        for tag in parse_tags(text) {
            if !self.tags.contains(&tag) {
                self.tags.push(tag);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> TagRows {
        let known = ["Bank", "home", "work", "workshop"];
        TagRows::new("work, Alpha", known.map(String::from).to_vec())
    }

    #[test]
    fn a_separator_adds_the_tag_before_it() {
        let mut rows = rows();
        assert_eq!(rows.type_text("be"), "be");
        assert_eq!(rows.type_text("beta, gamma; de"), "de");
        assert_eq!(rows.tags(), ["work", "Alpha", "beta", "gamma"]);
    }

    #[test]
    fn a_repeated_or_blank_tag_is_not_added() {
        let mut rows = rows();
        assert_eq!(rows.type_text("work,"), "");
        assert_eq!(rows.type_text(" ,"), "");
        rows.type_text("  ");
        rows.commit();
        assert_eq!(rows.tags(), ["work", "Alpha"]);
    }

    #[test]
    fn the_line_has_the_tag_being_typed() {
        let mut rows = rows();
        rows.type_text(" two words ");
        assert_eq!(rows.line(), "work, Alpha, two words");
        assert_eq!(rows.tags(), ["work", "Alpha"]);
        rows.commit();
        assert_eq!(rows.tags(), ["work", "Alpha", "two words"]);
    }

    #[test]
    fn no_suggestions_are_left_once_the_tag_is_added() {
        let mut rows = rows();
        assert!(rows.suggestions().is_empty());
        rows.type_text("hom");
        assert_eq!(rows.suggestions(), ["home"]);
        rows.commit();
        assert!(rows.suggestions().is_empty());
        rows.type_text("ba");
        rows.choose("Bank");
        assert!(rows.suggestions().is_empty());
        rows.type_text("hom,");
        assert!(rows.suggestions().is_empty());
    }

    #[test]
    fn suggestions_match_the_text_and_skip_tags_in_use() {
        let mut rows = rows();
        rows.type_text("WORK");
        assert_eq!(rows.suggestions(), ["workshop"]);
        rows.choose("workshop");
        assert_eq!(rows.tags(), ["work", "Alpha", "workshop"]);
        rows.remove("work");
        rows.type_text("work");
        assert_eq!(rows.suggestions(), ["work"]);
    }
}

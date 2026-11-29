//! The rows of the URL page: their order, ids and labels.

use gettextrs::gettext;

#[derive(Clone, Debug, Default)]
pub struct UrlRow {
    pub id: i32,
    pub url: String,
}

/// Rows have ids because a delayed delete on Sailfish can run after other
/// rows have moved.
#[derive(Clone, Debug, Default)]
pub struct UrlRows {
    rows: Vec<UrlRow>,
    next_id: i32,
}

impl UrlRows {
    /// Blank URLs do not get a row.
    pub fn new(urls: impl Iterator<Item = String>) -> Self {
        let mut rows = Self::default();
        for url in urls.filter(|url| !url.trim().is_empty()) {
            rows.push(&url);
        }
        rows
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &UrlRow> {
        self.rows.iter()
    }

    pub fn get(&self, position: usize) -> Option<&UrlRow> {
        self.rows.get(position)
    }

    pub fn position(&self, id: i32) -> Option<usize> {
        self.rows.iter().position(|row| row.id == id)
    }

    pub fn push(&mut self, url: &str) {
        self.rows.push(UrlRow {
            id: self.next_id,
            url: url.to_string(),
        });
        self.next_id += 1;
    }

    pub fn set(&mut self, position: usize, url: &str) {
        if let Some(row) = self.rows.get_mut(position) {
            row.url = url.to_string();
        }
    }

    pub fn remove(&mut self, position: usize) {
        if position < self.rows.len() {
            self.rows.remove(position);
        }
    }

    pub fn move_row(&mut self, from: usize, to: usize) {
        if from < self.rows.len() && to < self.rows.len() {
            let row = self.rows.remove(from);
            self.rows.insert(to, row);
        }
    }

    pub fn label(position: usize) -> String {
        match position {
            0 => gettext("Primary URL"),
            _ => gettext("URL %1").replace("%1", &(position + 1).to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(urls: &[&str]) -> UrlRows {
        UrlRows::new(urls.iter().map(|url| url.to_string()))
    }

    fn texts(rows: &UrlRows) -> Vec<&str> {
        rows.iter().map(|row| row.url.as_str()).collect()
    }

    #[test]
    fn blank_urls_are_not_rows() {
        assert_eq!(texts(&rows(&["", "a", "  ", "b"])), ["a", "b"]);
    }

    #[test]
    fn rows_move_both_ways_within_the_list() {
        let mut rows = rows(&["a", "b", "c"]);
        rows.move_row(0, 2);
        assert_eq!(texts(&rows), ["b", "c", "a"]);
        rows.move_row(2, 1);
        assert_eq!(texts(&rows), ["b", "a", "c"]);
        rows.move_row(2, 3);
        assert_eq!(texts(&rows), ["b", "a", "c"]);
    }

    #[test]
    fn ids_follow_rows_that_moved() {
        let mut rows = rows(&["a", "b", "c"]);
        rows.move_row(2, 0);
        for id in [0, 1] {
            rows.remove(rows.position(id).unwrap());
        }
        assert_eq!(texts(&rows), ["c"]);
        assert_eq!(rows.position(0), None);
        rows.push("d");
        assert_eq!(rows.position(3), Some(1));
    }
}

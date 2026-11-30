//! Tags and expiry of an entry.

use chrono::{DateTime, NaiveDateTime};
use keepass::db::{Entry, EntryMut, History};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RxExpiryEdit {
    pub expires: bool,
    /// Unix seconds, UTC.
    pub time: i64,
}

impl RxExpiryEdit {
    pub fn parse(expires: bool, time: &str) -> Option<Self> {
        let time = DateTime::parse_from_rfc3339(time).ok()?.timestamp();
        Some(Self { expires, time })
    }

    fn naive_time(&self) -> Option<NaiveDateTime> {
        DateTime::from_timestamp(self.time, 0).map(|time| time.naive_utc())
    }
}

pub fn expiry_text(time: NaiveDateTime) -> String {
    time.and_utc().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Splits a line of tags on commas and semicolons, trims them and drops
/// blanks and repeats.
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in text.split([',', ';']).map(str::trim) {
        if !tag.is_empty() && !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_string());
        }
    }
    tags
}

pub(crate) fn apply_tags(entry: &mut Entry, tags: &[String]) {
    if entry.tags != tags {
        entry.tags = tags.to_vec();
    }
}

pub(crate) fn apply_expiry(entry: &mut Entry, expiry: &RxExpiryEdit) {
    if entry.times.expires.unwrap_or(false) != expiry.expires {
        entry.times.expires = Some(expiry.expires);
    }
    if let Some(time) = expiry.naive_time()
        && expiry.expires
        && entry.times.expiry != time
    {
        entry.times.expiry = time;
    }
}

pub(crate) fn expiry_matches(entry: &Entry, expiry: &RxExpiryEdit) -> bool {
    entry.times.expires.unwrap_or(false) == expiry.expires
        && (!expiry.expires || expiry.naive_time() == Some(entry.times.expiry))
}

pub(super) fn trim_history(entry: &mut EntryMut<'_>, history_max: Option<usize>) {
    let history = entry.history.take().unwrap_or_default();
    let mut items = history.get_entries().clone();
    if !items.is_empty() {
        items.rotate_left(1);
    }
    if let Some(max) = history_max
        && items.len() > max
    {
        items.drain(..items.len() - max);
    }
    let mut rebuilt = History::default();
    for item in items.into_iter().rev() {
        rebuilt.add_entry(item);
    }
    entry.history = Some(rebuilt);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_trimmed_and_unique() {
        assert_eq!(parse_tags(" alpha, beta,,alpha ;gamma"), vec![
            "alpha", "beta", "gamma"
        ]);
        assert!(parse_tags(" , ").is_empty());
    }

    #[test]
    fn expiry_parses_utc_and_offsets() {
        let utc = RxExpiryEdit::parse(true, "2030-06-15T12:30:00.000Z").unwrap();
        let offset = RxExpiryEdit::parse(true, "2030-06-15T14:30:00+02:00").unwrap();
        assert_eq!(utc, offset);
        assert_eq!(
            expiry_text(utc.naive_time().unwrap()),
            "2030-06-15T12:30:00Z"
        );
        assert!(RxExpiryEdit::parse(true, "tomorrow").is_none());
    }
}

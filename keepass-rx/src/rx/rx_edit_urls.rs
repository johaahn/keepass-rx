//! Additional URLs in the KeePassXC layout: the first URL is the standard
//! `URL` field, the others are `KP2A_URL`, `KP2A_URL_1`, `KP2A_URL_2` and so
//! on. KeePassXC and Keepass2Android read every field with that prefix.

use keepass::db::{Entry, Value};

use crate::crypto::constant_time_eq;
use crate::crypto::locking::SecretText;

const URL_KEY: &str = "KP2A_URL";

fn url_key_position(name: &str) -> Option<usize> {
    if name == URL_KEY {
        return Some(0);
    }
    let number = name.strip_prefix("KP2A_URL_")?;
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

pub(crate) fn url_key(position: usize) -> String {
    match position {
        0 => URL_KEY.to_string(),
        n => format!("{URL_KEY}_{n}"),
    }
}

/// The names of the additional URL fields on an entry, in display order.
pub(crate) fn ordered_url_keys<'a>(names: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut keys: Vec<(usize, &String)> = names
        .filter_map(|name| url_key_position(name).map(|position| (position, name)))
        .collect();
    keys.sort();
    keys.into_iter().map(|(_, name)| name.clone()).collect()
}

/// Trims the URLs, drops blank ones and moves the first other URL into the
/// primary field when the primary field is blank. Without a URL list the
/// primary URL is used as it is.
pub(crate) fn split_urls(
    primary: &SecretText,
    extras: Option<&[SecretText]>,
) -> (SecretText, Option<Vec<SecretText>>) {
    let Some(extras) = extras else {
        return (primary.clone(), None);
    };
    let mut urls = std::iter::once(primary)
        .chain(extras)
        .map(|url| SecretText::from(url.trim()))
        .filter(|url| !url.is_empty());
    let first = urls.next().unwrap_or_default();
    (first, Some(urls.collect()))
}

fn holds_urls(entry: &Entry, keys: &[String], urls: &[SecretText]) -> bool {
    keys.len() == urls.len()
        && keys.iter().zip(urls).all(|(key, url)| {
            entry
                .fields
                .get(key)
                .is_some_and(|value| constant_time_eq(value.get(), url))
        })
}

/// Writes the additional URLs. An unchanged list leaves every field and its
/// name as it is.
pub(crate) fn apply_urls(entry: &mut Entry, urls: &[SecretText]) {
    let keys = ordered_url_keys(entry.fields.keys());
    if holds_urls(entry, &keys, urls) {
        return;
    }
    let protection: Vec<bool> = keys
        .iter()
        .filter_map(|key| entry.fields.remove(key))
        .map(|value| value.is_protected())
        .collect();
    for (position, url) in urls.iter().enumerate() {
        let text = url.to_string();
        let value = if protection.get(position).copied().unwrap_or(false) {
            Value::protected(text)
        } else {
            Value::unprotected(text)
        };
        entry.fields.insert(url_key(position), value);
    }
}

pub(crate) fn urls_match(entry: &Entry, urls: &[SecretText]) -> bool {
    holds_urls(entry, &ordered_url_keys(entry.fields.keys()), urls)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(value: &str) -> SecretText {
        SecretText::from(value)
    }

    #[test]
    fn keys_sort_by_number() {
        let names = ["KP2A_URL_10", "KP2A_URL_2", "KP2A_URL", "KP2A_URL_x", "URL"]
            .map(String::from);
        assert_eq!(
            ordered_url_keys(names.iter()),
            vec!["KP2A_URL", "KP2A_URL_2", "KP2A_URL_10"]
        );
    }

    #[test]
    fn blank_primary_takes_the_first_other_url() {
        let (primary, extras) = split_urls(&s(" "), Some(&[s(""), s(" b "), s("c")]));
        assert_eq!(&*primary, "b");
        assert_eq!(extras.unwrap(), vec![s("c")]);
    }

    #[test]
    fn without_a_list_the_primary_is_kept_as_is() {
        let (primary, extras) = split_urls(&s(" a "), None);
        assert_eq!(&*primary, " a ");
        assert!(extras.is_none());
    }
}

//! English wording the messages of every crate share: a count with its noun,
//! a list told by its only item, or by how many and the first, and a text
//! begun by a capital.

use std::fmt::Display;

use crate::num;

/// `count` and `noun`, plural unless there is one: `1 note`, `3 notes`.
#[must_use]
pub fn count_label<N: Display + PartialEq + From<u8> + Copy>(count: N, noun: &str) -> String {
    if count == N::from(1) { format!("1 {noun}") } else { format!("{count} {noun}s") }
}

/// A length in measures, which may be a fraction: `1 measure`, `0.75 measures`.
#[must_use]
pub fn measures_label(length_measures: f64) -> String {
    if length_measures == 1.0 { "1 measure".to_owned() } else { format!("{} measures", num::text(length_measures)) }
}

/// A list of things that went wrong, `noun` each: `None` when there is
/// none, the only one itself, else how many and the first
/// (`3 problems, first: …`).
#[must_use]
pub fn first_of<T: Display>(items: &[T], noun: &str) -> Option<String> {
    match items {
        [] => None,
        [only] => Some(only.to_string()),
        [first, ..] => Some(format!("{}, first: {first}", count_label(items.len(), noun))),
    }
}

/// `text` with its first character in capitals: `Master volume`.
#[must_use]
pub fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_is_plural_unless_one() {
        assert_eq!(
            (count_label(0, "note"), count_label(1, "note"), count_label(2, "note")),
            ("0 notes".to_owned(), "1 note".to_owned(), "2 notes".to_owned())
        );
    }

    #[test]
    fn a_list_is_told_by_its_only_item_or_by_its_count_and_first() {
        assert_eq!(first_of::<&str>(&[], "problem"), None);
        assert_eq!(first_of(&["a"], "problem").as_deref(), Some("a"));
        assert_eq!(first_of(&["a", "b"], "problem").as_deref(), Some("2 problems, first: a"));
    }

    #[test]
    fn a_text_is_capitalized_by_its_first_character() {
        assert_eq!(
            (capitalized("master volume"), capitalized("élan"), capitalized("")),
            ("Master volume".to_owned(), "Élan".to_owned(), String::new())
        );
    }
}

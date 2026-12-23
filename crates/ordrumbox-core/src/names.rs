//! How names are kept and compared: a track's name, and the names a pattern,
//! a song, a kit or a style is found by, count trimmed and in any case; and
//! how a name taken is made free.

use std::iter;

/// `name` as track names are kept and names are compared: trimmed, in capitals.
#[must_use]
pub fn normalize_name(name: &str) -> String {
    name.trim().to_uppercase()
}

/// Whether `a` and `b` are the same name once trimmed, in any case.
#[must_use]
pub fn same_name(a: &str, b: &str) -> bool {
    normalize_name(a) == normalize_name(b)
}

/// `base`, `base 2`, `base 3`…
pub fn numbered(base: &str) -> impl Iterator<Item = String> {
    iter::once(base.to_owned()).chain((2..).map(move |n| format!("{base} {n}")))
}

/// `name` without the number [`numbered`] ends it with, if it has one.
#[must_use]
pub fn without_number(name: &str) -> &str {
    let is_number = |end: &str| !end.is_empty() && end.bytes().all(|b| b.is_ascii_digit());
    name.rsplit_once(' ').filter(|(_, end)| is_number(end)).map_or(name, |(base, _)| base)
}

/// The first of `names` that `is_taken` refuses not; empty when `names` ends
/// before one (each caller gives an endless list).
pub fn first_free(mut names: impl Iterator<Item = String>, is_taken: impl Fn(&str) -> bool) -> String {
    names.find(|name| !is_taken(name)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_compare_trimmed_in_any_case() {
        assert_eq!(normalize_name("  Kick \t"), "KICK");
        assert_eq!(normalize_name("hi tom"), "HI TOM");
        assert!(same_name("kick ", " KICK"));
        assert!(same_name("Bossa nova", "BOSSA NOVA"));
        assert!(!same_name("KICK", "KICK2"));
    }
}

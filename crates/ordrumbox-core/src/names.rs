//! How names are kept and compared: a track's name, and the names a pattern,
//! a song, a kit or a style is found by, count trimmed and in any case.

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

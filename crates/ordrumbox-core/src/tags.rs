//! What a pattern's tags mean: a tag is a style (rock, funk, reggae…),
//! which groups the patterns and teaches the styles, or a feature (a bass,
//! chords, a polyrhythm), which only describes the pattern.

/// The tags that say what a pattern has, not the style it is in.
pub const FEATURE_TAGS: [&str; 13] = [
    "bass",
    "chords",
    "lead",
    "pad",
    "synth",
    "organ",
    "strings",
    "brass",
    "piano",
    "clavinet",
    "arpeggio",
    "polyrhythm",
    "polymeter",
];

/// Whether `tag` is a feature, not a style (any case, around spaces).
#[must_use]
pub fn is_feature(tag: &str) -> bool {
    let tag = tag.trim();
    FEATURE_TAGS.iter().any(|feature| feature.eq_ignore_ascii_case(tag))
}

/// `tags` as they are kept: trimmed, in lower case, without empty ones or
/// repeats, in their order.
#[must_use]
pub fn normalize<S: AsRef<str>>(tags: &[S]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for tag in tags.iter().map(|tag| tag.as_ref().trim().to_lowercase()) {
        if !tag.is_empty() && !kept.contains(&tag) {
            kept.push(tag);
        }
    }
    kept
}

/// The tags written in `text`, separated by commas: `funk, bass`.
#[must_use]
pub fn parse(text: &str) -> Vec<String> {
    normalize(&text.split(',').collect::<Vec<_>>())
}

/// `tags` written as [`parse`] reads them back.
#[must_use]
pub fn to_text(tags: &[String]) -> String {
    tags.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_are_told_from_styles() {
        assert!(is_feature("bass") && is_feature(" Synth ") && is_feature("polyrhythm"));
        assert!(!is_feature("funk") && !is_feature("reggae") && !is_feature(""));
    }

    #[test]
    fn tags_read_back_as_written() {
        let tags = parse(" Funk, bass,,funk , Chords ");
        assert_eq!(tags, ["funk", "bass", "chords"]);
        assert_eq!(to_text(&tags), "funk, bass, chords");
        assert_eq!(parse(&to_text(&tags)), tags);
        assert!(parse(" , ").is_empty());
    }
}

//! What a message says of an edit made: its undo step, named as the menu
//! names it (`Add track KICK`), told as done (`added track KICK`), in the
//! lower case of the other messages.

/// The verbs an undo step starts with, and the edit told as done.
const VERBS: &[(&str, &str)] = &[
    ("Add", "added"),
    ("Clear", "cleared"),
    ("Compact", "compacted"),
    ("Convert", "converted"),
    ("Copy", "copied"),
    ("Delete", "deleted"),
    ("Duplicate", "duplicated"),
    ("Edit", "edited"),
    ("Generate", "generated"),
    ("Humanize", "humanized"),
    ("Import", "imported"),
    ("Insert", "inserted"),
    ("Load", "loaded"),
    ("Move", "moved"),
    ("Paste", "pasted"),
    ("Quantize", "quantized"),
    ("Remove", "removed"),
    ("Rename", "renamed"),
    ("Repeat", "repeated"),
    ("Swap", "swapped"),
    ("Update", "updated"),
];

/// The undo step `description` told as done: `Add track KICK` is
/// `added track KICK`, `Set BPM → 121` is `set BPM → 121`.
#[must_use]
pub fn done(description: &str) -> String {
    let (verb, rest) = description.split_once(' ').unwrap_or((description, ""));
    let past = VERBS.iter().find(|(name, _)| *name == verb).map(|(_, past)| *past);
    match (past, rest) {
        (None, _) => lowered(description),
        (Some(past), "") => past.to_owned(),
        (Some(past), rest) => format!("{past} {rest}"),
    }
}

/// `description` begun by a small letter, unless its first word is written in
/// capitals (`KICK Volume lane 4 rows tall`).
#[must_use]
pub fn lowered(description: &str) -> String {
    let mut chars = description.chars();
    let Some(first) = chars.next() else { return String::new() };
    if chars.clone().next().is_some_and(char::is_uppercase) {
        return description.to_owned();
    }
    first.to_lowercase().chain(chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_is_told_as_done_in_small_letters() {
        for (step, told) in [
            ("Add track KICK 2", "added track KICK 2"),
            ("Set BPM → 121", "set BPM → 121"),
            ("Clear mute on KICK", "cleared mute on KICK"),
            ("Auto on", "auto on"),
            ("KICK Volume lane 4 rows tall", "KICK Volume lane 4 rows tall"),
            ("\"Verse\" 2 measures long", "\"Verse\" 2 measures long"),
        ] {
            assert_eq!(done(step), told);
        }
        assert_eq!(lowered("Add track KICK 2"), "add track KICK 2", "undone: what is undone");
    }
}

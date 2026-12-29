//! Short texts the session's modules put in menus and toasts.

use ordrumbox_core::wording::count_label;

/// `beat 2.3`: a cursor position.
pub fn beat_label(beat: i32, step: i32) -> String {
    format!("beat {}.{}", beat + 1, step + 1)
}

/// The help line at the foot of a modal: `Up/Down: move`, its own keys as
/// `(keys, what they do)`, then `Esc: leave` (without applying anything).
pub fn modal_help(keys: &[(&str, &str)]) -> String {
    let own = keys.iter().map(|(key, action)| format!("{key}: {action}"));
    std::iter::once("Up/Down: move".to_owned())
        .chain(own)
        .chain(["Esc: leave".to_owned()])
        .collect::<Vec<_>>()
        .join("   ")
}

/// The help line of a dialog of settings, whose ENTER does `run`.
pub fn settings_help(run: &str) -> String {
    modal_help(&[("Left/Right", "change"), ("Space", "list"), ("Enter", run)])
}

/// What an edit of a zone did: `copied 3 notes — tracks 1-2, beats 1-2`,
/// `deleted 3 notes — …`, with `zone` saying where.
pub fn zone_message(done: ZoneEdit, count: usize, zone: &str) -> String {
    format!("{} {} — {zone}", done.verb(), count_label(count, "note"))
}

/// What a paste or a move placed: `pasted 3 notes`, or what was left out
/// and why (`left_out`: `past the pattern`).
pub fn placed_message(done: ZoneEdit, placed: usize, dropped: usize, left_out: &str) -> String {
    match dropped {
        0 => format!("{} {}", done.verb(), count_label(placed, "note")),
        dropped => format!("{} {}, {dropped} {left_out} left out", done.verb(), count_label(placed, "note")),
    }
}

/// An edit of the notes of a zone, as its message says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneEdit {
    Copied,
    Deleted,
    Pasted,
    Moved,
}

impl ZoneEdit {
    const fn verb(self) -> &'static str {
        match self {
            Self::Copied => "copied",
            Self::Deleted => "deleted",
            Self::Pasted => "pasted",
            Self::Moved => "moved",
        }
    }
}

/// A style's name in the menus: a learned one says from how many patterns.
pub fn style_label(style: &ordrumbox_core::Style) -> String {
    match style.learned {
        Some((patterns, measures)) => format!("{} (learned: {patterns} patterns, {measures} measures)", style.name),
        None => style.name.clone(),
    }
}

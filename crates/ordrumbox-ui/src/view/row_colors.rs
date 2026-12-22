//! The colours of a row of the pattern grid: in the flat look, those of the
//! scheme, the focused row tinted; in the cartoon look, the list's part in
//! the track's colour and its steps a pale tint of it, every other beat
//! paler, so the notes stand out; under dark ink.

use crate::canvas::Rgb;
use crate::theme::{self, Look, WHITE};

/// How far to white the empty steps of a cartoon row go, those of the
/// focused row less far, every other beat's further; how far the gaps
/// between its steps go, and its switches.
const STEP_LIGHT: f64 = 0.74;
const FOCUSED_STEP_LIGHT: f64 = 0.6;
const BEAT_LIGHT: f64 = 0.84;
const GAP_LIGHT: f64 = 0.5;
const SWITCH_LIGHT: f64 = 0.45;
/// How much of the flat focused row's tint its steps take.
const FOCUS_TINT: f64 = 0.6;

/// The ground of row `index`, behind its name and its steps; `None` when it
/// is the window's.
pub(super) fn band(index: usize, focused: bool) -> Option<Rgb> {
    match theme::look() {
        Look::Flat => focused.then(theme::selected_row),
        Look::Cartoon => Some(theme::mix(theme::track(index), WHITE, GAP_LIGHT)),
    }
}

/// The ground of the list's part of row `index`, when it is not the band's.
pub(super) fn list(index: usize) -> Option<Rgb> {
    (theme::look() == Look::Cartoon).then(|| theme::track(index))
}

/// The marks of the parameters a note locks.
pub(super) fn lock_mark() -> Rgb {
    match theme::look() {
        Look::Flat => WHITE,
        Look::Cartoon => theme::ink(),
    }
}

/// An empty step of row `index`, step `in_beat` of beat `beat`.
pub(super) fn step(index: usize, (beat, in_beat): (i64, i64), focused: bool) -> Rgb {
    match theme::look() {
        Look::Flat => {
            let base = if in_beat == 0 { theme::cell_beat() } else { theme::cell() };
            if focused { theme::mix(base, theme::selected_row(), FOCUS_TINT) } else { base }
        }
        Look::Cartoon => {
            let light = match (focused, beat % 2 == 0) {
                (true, _) => FOCUSED_STEP_LIGHT,
                (false, true) => BEAT_LIGHT,
                (false, false) => STEP_LIGHT,
            };
            theme::mix(theme::track(index), WHITE, light)
        }
    }
}

/// A switch box of row `index` that is off, and its letter.
pub(super) fn switch_off(index: usize) -> (Rgb, Rgb) {
    match theme::look() {
        Look::Flat => (theme::line(), theme::muted()),
        Look::Cartoon => (theme::mix(theme::track(index), WHITE, SWITCH_LIGHT), theme::ink()),
    }
}

/// A name in `flat`, or in ink on a cartoon row.
pub(super) fn name(flat: Rgb) -> Rgb {
    match theme::look() {
        Look::Flat => flat,
        Look::Cartoon => theme::ink(),
    }
}

/// The mark of an effect of row `index` that is on or off.
pub(super) fn fx_mark(index: usize, on: bool) -> Rgb {
    match (theme::look(), on) {
        (Look::Flat, true) => theme::LIVE,
        (Look::Flat, false) => theme::line(),
        (Look::Cartoon, true) => theme::ink(),
        (Look::Cartoon, false) => switch_off(index).0,
    }
}

/// The level stripe of row `index`: lit, and its back.
pub(super) fn level(index: usize) -> (Rgb, Rgb) {
    /// How much of the window's ground the flat back takes.
    const BACK_SHARE: f64 = 0.75;
    let track = theme::track(index);
    match theme::look() {
        Look::Flat => (track, theme::mix(track, theme::bg(), BACK_SHARE)),
        Look::Cartoon => (theme::ink(), theme::mix(track, WHITE, SWITCH_LIGHT)),
    }
}

//! The colours of a row of the pattern grid: in the flat look, those of the
//! scheme, the focused row tinted; in the cartoon look, the list's part in
//! the track's colour and its steps a pale tint of it, every other beat
//! paler, so the notes stand out; under dark ink.

use crate::theme::{self, Look, Rgb, WHITE};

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

/// The ground of a row in `color`, behind its name and its steps; `None` when it
/// is the window's.
pub(super) fn band(color: Rgb, focused: bool) -> Option<Rgb> {
    match theme::look() {
        Look::Flat => focused.then(theme::selected_row),
        Look::Cartoon => Some(theme::mix(color, WHITE, GAP_LIGHT)),
    }
}

/// The ground of the list's part of a row in `color`, when it is not the band's.
pub(super) fn list(color: Rgb) -> Option<Rgb> {
    (theme::look() == Look::Cartoon).then_some(color)
}

/// The marks of the parameters a note locks.
pub(super) fn lock_mark() -> Rgb {
    match theme::look() {
        Look::Flat => WHITE,
        Look::Cartoon => theme::ink(),
    }
}

/// An empty step of a row in `color`, step `in_beat` of beat `beat`.
pub(super) fn step(color: Rgb, (beat, in_beat): (i64, i64), focused: bool) -> Rgb {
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
            theme::mix(color, WHITE, light)
        }
    }
}

/// A switch box of a row in `color` that is off, and its letter.
pub(super) fn switch_off(color: Rgb) -> (Rgb, Rgb) {
    match theme::look() {
        Look::Flat => (theme::line(), theme::muted()),
        Look::Cartoon => (theme::mix(color, WHITE, SWITCH_LIGHT), theme::ink()),
    }
}

/// A name in `flat`, or in ink on a cartoon row.
pub(super) fn name(flat: Rgb) -> Rgb {
    match theme::look() {
        Look::Flat => flat,
        Look::Cartoon => theme::ink(),
    }
}

/// The mark of an effect of a row in `color` that is on or off.
pub(super) fn fx_mark(color: Rgb, on: bool) -> Rgb {
    match (theme::look(), on) {
        (Look::Flat, true) => theme::LIVE,
        (Look::Flat, false) => theme::line(),
        (Look::Cartoon, true) => theme::ink(),
        (Look::Cartoon, false) => switch_off(color).0,
    }
}

/// The level stripe of a row in `color`: lit, and its back.
pub(super) fn level(color: Rgb) -> (Rgb, Rgb) {
    /// How much of the window's ground the flat back takes.
    const BACK_SHARE: f64 = 0.75;
    match theme::look() {
        Look::Flat => (color, theme::mix(color, theme::bg(), BACK_SHARE)),
        // As the mixer's meters.
        Look::Cartoon => (theme::LIVE, theme::screen()),
    }
}

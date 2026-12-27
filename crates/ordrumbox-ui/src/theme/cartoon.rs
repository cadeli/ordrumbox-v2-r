//! The colours of the cartoon look (`Look::Cartoon`): a pastel ground per
//! view, white cards or cards in a vivid colour, a colour per track and dark
//! ink on all of them. In the flat look each role here gives the scheme's own
//! colour.

use std::cell::Cell;

use super::family::Family;
use super::{BLACK, Look, Rgb, WHITE, look, mix, scheme, shade};

/// The view whose pastel the window's ground takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Grid,
    PianoRoll,
    Synth,
    Kit,
    Mixer,
    Song,
    Orbit,
    Stage,
}

impl Ground {
    #[cfg(test)]
    pub(super) const ALL: [Self; 8] =
        [Self::Grid, Self::PianoRoll, Self::Synth, Self::Kit, Self::Mixer, Self::Song, Self::Orbit, Self::Stage];

    pub(super) const fn color(self) -> Rgb {
        match self {
            Self::Grid => 0x00FF_C2DD,
            Self::PianoRoll => 0x008F_E6F0,
            Self::Synth => 0x00A8_F0CF,
            Self::Kit => 0x00D6_F06A,
            Self::Mixer => 0x00E2_CFFF,
            Self::Song => 0x009A_D6FF,
            Self::Orbit => 0x00FF_D9A8,
            Self::Stage => 0x00FF_DE6B,
        }
    }
}

// audit: allow(globals): as the scheme in use (`theme.rs`), one value for a whole frame.
thread_local! {
    static GROUND: Cell<Ground> = const { Cell::new(Ground::Grid) };
}

/// Take the ground of the view drawn, for the frame.
pub fn set_ground(ground: Ground) {
    GROUND.with(|current| current.set(ground));
}

/// The ground set by [`set_ground`].
pub(super) fn ground() -> Ground {
    GROUND.with(Cell::get)
}

/// `flat` in the flat look, `cartoon` in the cartoon one.
fn by_look(flat: Rgb, cartoon: Rgb) -> Rgb {
    match look() {
        Look::Flat => flat,
        Look::Cartoon => cartoon,
    }
}

pub const RED: Rgb = 0x00FF_4B3E;
pub const ORANGE: Rgb = 0x00FF_9A1F;
pub const YELLOW: Rgb = 0x00FF_D21F;
const LIME: Rgb = 0x00B7_E23B;
/// The transport while stopped, and a colour of the controls.
pub const GREEN: Rgb = 0x001F_B86A;
pub const CYAN: Rgb = 0x0012_B5C9;
pub const BLUE: Rgb = 0x004A_85FF;
pub const VIOLET: Rgb = 0x0094_75FF;
pub const PURPLE: Rgb = 0x00CE_55E0;
pub const PINK: Rgb = 0x00FF_6FB5;

/// The colours of the controls: they tell one from another and mark no
/// state, so none is an accent.
pub const HUES: [Rgb; 7] = [RED, ORANGE, YELLOW, GREEN, CYAN, BLUE, PINK];

/// The colour of bar `index` of the `count` of a spectrum, unlit bars aside:
/// `flat`, or a rainbow from the lowest to the highest.
pub fn spectrum_bar(index: usize, count: usize, flat: Rgb) -> Rgb {
    by_look(flat, HUES[(index * HUES.len() / count.max(1)).min(HUES.len() - 1)])
}

/// The peak held over a bar of a spectrum.
pub fn spectrum_peak() -> Rgb {
    by_look(super::ACCENT, WHITE)
}

/// The colour of the control labelled `label`, the same wherever that label
/// is: that of its family of parameters, or, for a label of none, one a sum
/// over its letters picks.
pub fn hue(label: &str) -> Rgb {
    if let Some(family) = Family::of(label) {
        return match family {
            Family::Level => ORANGE,
            Family::Tone => YELLOW,
            Family::Time => BLUE,
            Family::Pitch => GREEN,
            Family::Space => CYAN,
            Family::Character => PINK,
        };
    }
    let sum = label.bytes().fold(0usize, |sum, b| sum.wrapping_mul(31).wrapping_add(usize::from(b)));
    HUES[sum % HUES.len()]
}

/// The tracks' colours, and that of what is drawn on each (the face of its character).
pub(super) const ROWS: [(Rgb, Rgb); 10] = [
    (RED, 0x00FF_E14D),
    (ORANGE, 0x007A_35C8),
    (YELLOW, 0x00F0_246E),
    (LIME, 0x000B_6B4F),
    (GREEN, 0x00FF_F07A),
    (CYAN, 0x000B_2E8A),
    (BLUE, 0x00FF_C2DD),
    (VIOLET, 0x007C_F5C4),
    (PURPLE, 0x00FF_E14D),
    (PINK, 0x008A_0F3C),
];

/// The colour of track `index`, round again after the last.
pub(super) fn row(index: usize) -> Rgb {
    ROWS[index % ROWS.len()].0
}

/// What is drawn on the colour of track `index` (its character's face, a
/// repeat on a step being played): `flat`, or the one of its row.
pub fn row_note(index: usize, flat: Rgb) -> Rgb {
    by_look(flat, ROWS[index % ROWS.len()].1)
}

/// A plain note of track `index` in the grid: `flat`, or the track's own
/// colour, which its pale steps leave to the notes.
pub fn row_step_note(index: usize, flat: Rgb) -> Rgb {
    by_look(flat, row(index))
}

/// The colours of the pitch classes, from C: the white keys', and each black
/// key's, that of the white key under it, darker.
const PITCHES: [Rgb; 7] = [RED, ORANGE, YELLOW, LIME, GREEN, BLUE, PURPLE];
/// The place among the white keys of each pitch class, and whether it is a black key.
const KEYS: [(usize, bool); 12] = [
    (0, false),
    (0, true),
    (1, false),
    (1, true),
    (2, false),
    (3, false),
    (3, true),
    (4, false),
    (4, true),
    (5, false),
    (5, true),
    (6, false),
];
/// How far a black key's colour goes towards the ink.
const SHARP_DARK: f64 = 0.2;

/// The colour of the notes of MIDI key `key` in the piano roll: that of its
/// name, the same in every octave.
pub fn pitch(key: i32) -> Rgb {
    let (white_key, is_sharp) = KEYS[key.rem_euclid(12) as usize];
    let color = PITCHES[white_key];
    if is_sharp { mix(color, ink(), SHARP_DARK) } else { color }
}

/// The colour of the synth editor's card or strip `group`; `None` for a
/// white one.
pub fn synth_card(group: &str) -> Option<Rgb> {
    Some(match group {
        "vco1" => RED,
        "vco2" | "pitchEnv" | "pitchEnvelope" => ORANGE,
        "vco3" | "envelope" => YELLOW,
        "noise" => BLUE,
        "filter" => PURPLE,
        "filterEnv" => CYAN,
        "modEnvelope" | "lfo" | "lfo2" => LIME,
        "voice" | "unison" | "fm" | "sub" | "phase" => PINK,
        "master" => GREEN,
        _ => return None,
    })
}

/// A card of the cartoon look that is switched off.
pub const CARD_OFF: Rgb = 0x00DD_D2EC;

/// The outlines of the cartoon controls, and the text on their colours.
pub fn ink() -> Rgb {
    shade()
}

/// How far an accent goes towards the ink to read on a pastel or on white.
const DARKENED: f64 = 0.55;

/// `accent` as a text or a thin line on a panel or on the window: itself on
/// a dark scheme, darkened on the cartoon's light one.
pub fn on_ground(accent: Rgb) -> Rgb {
    by_look(accent, mix(accent, ink(), DARKENED))
}

/// Text on a control lit in an accent: `flat`, or the ink.
pub fn on_accent(flat: Rgb) -> Rgb {
    by_look(flat, ink())
}

/// The ring of what is selected: white on a dark scheme, ink on the light one.
pub fn selection() -> Rgb {
    by_look(WHITE, ink())
}

/// The grid lines and the unlit segments of a plot, on [`super::screen`].
pub fn screen_grid() -> Rgb {
    by_look(scheme().panel_2, mix(shade(), WHITE, 0.14))
}

/// What covers the part of a waveform that is not played.
pub fn screen_veil() -> Rgb {
    by_look(scheme().panel, mix(shade(), BLACK, 0.3))
}

/// The ground of a tooltip: dark, or white under the cartoon's ink.
pub fn tooltip() -> Rgb {
    by_look(shade(), scheme().panel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{
        ACCENT, ALERT, ARMED, CARTOON, CHANCE, FOCUS, GENERATED, LIVE, VALUE, bg, contrast, panel, set_scheme, text,
        track,
    };

    const ACCENTS: [Rgb; 8] = [ACCENT, FOCUS, LIVE, VALUE, ARMED, CHANCE, GENERATED, ALERT];

    #[test]
    fn a_control_keeps_its_colour_which_is_no_accent() {
        assert!(HUES.iter().all(|h| !ACCENTS.contains(h)));
        assert_eq!(hue("Volume"), hue("Volume"));
    }

    #[test]
    fn each_family_has_a_colour_of_its_own() {
        let labels = ["Volume", "Cutoff", "Attack", "Pitch", "Pan", "Drive"];
        for (i, a) in labels.iter().enumerate() {
            assert!(labels[i + 1..].iter().all(|b| hue(a) != hue(b)), "{a}");
        }
        assert_eq!(hue("Gain"), hue("Volume"));
    }

    #[test]
    fn the_ink_and_the_darkened_accents_read_on_every_ground() {
        assert!(set_scheme(CARTOON));
        assert_eq!(look(), Look::Cartoon);
        for ground in Ground::ALL {
            set_ground(ground);
            assert_eq!(bg(), ground.color());
            assert!(contrast(scheme().muted, bg()) >= 4.5, "labels on {ground:?}");
            for accent in ACCENTS {
                assert!(contrast(on_ground(accent), bg()) >= 3.0, "{accent:06X} on {ground:?}");
            }
        }
        assert!(contrast(scheme().disabled, panel()) >= 3.0);
        for color in ROWS.iter().map(|(row, _)| *row).chain(HUES).chain([CARD_OFF]) {
            assert!(contrast(text(), color) >= 4.5, "text on {color:06X}");
            assert!(contrast(scheme().muted, color) >= 3.0, "labels on {color:06X}");
        }
        for key in 60..72 {
            assert!(contrast(ink(), pitch(key)) >= 3.0, "the outline of key {key}");
            assert_eq!(pitch(key), pitch(key - 24), "the same in every octave");
        }
        for (row, note) in ROWS {
            assert!(contrast(row, note) >= 1.8, "a note {note:06X} on its row {row:06X}");
        }
    }

    #[test]
    fn the_flat_look_keeps_the_scheme_s_colours() {
        assert!(set_scheme(1));
        set_ground(Ground::Song);
        assert_eq!(bg(), scheme().bg);
        assert_eq!(on_ground(LIVE), LIVE);
        assert_eq!(selection(), WHITE);
        assert_eq!(row_note(3, LIVE), LIVE);
        assert_ne!(track(0), row(0));
    }
}

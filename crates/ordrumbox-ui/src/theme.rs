//! The app's colours: a ground (the window, panels a step lighter, lines,
//! text) taken from the colour scheme in use, and seven neon accents shared
//! by every scheme. The views reach them only through the roles below
//! ([`ACCENT`], [`FOCUS`], [`LIVE`], [`VALUE`], [`ARMED`], [`CHANCE`],
//! [`GENERATED`], [`TAKEN_BACK`], [`ALERT`]), each the same in every view;
//! orange is the colour of what the user did not set by hand ([`ARMED`],
//! [`GENERATED`], [`TAKEN_BACK`]). Tracks have colours
//! of their own, softer than the accents ([`track`]). Labels are muted,
//! values and the controls that hold them are plain text colour: an accent
//! marks a state, not a number; but the cartoon look ([`Look::Cartoon`])
//! gives each control a colour by its label ([`hue`]), each view a ground of
//! its own and each track a row of its colour (`theme/cartoon.rs`). Flat colours, no glow and no gradient, the
//! hardware look of `panel/hardware.rs` included; but a note of the grid and
//! of the piano roll is shaded light to dark (`note_look.rs`), the piano
//! roll's glows while it plays, and the demo browser's buttons and tiles fade
//! into the panel.

use std::cell::Cell;

pub mod cartoon;
pub mod family;
mod move_color;
mod track_color;
pub use cartoon::{
    CARD_OFF, GREEN, Ground, hue, ink, on_accent, on_ground, screen_grid, screen_veil, selection, set_ground,
    spectrum_bar, spectrum_peak, synth_card, tooltip,
};
pub use move_color::{STUTTER, trigger_color};
pub use track_color::TrackColor;

/// A pixel colour, `0x00RRGGBB` (the softbuffer format).
pub type Rgb = u32;

/// A colour made channel by channel (red, green, blue) by `channel` from
/// those of `a` and `b`, each 0–255; the one rule of every colour mix.
#[must_use]
pub fn per_channel(a: Rgb, b: Rgb, channel: impl Fn(u32, u32) -> u32) -> Rgb {
    [16, 8, 0]
        .into_iter()
        .fold(0, |rgb, shift| rgb | (channel((a >> shift) & 0xff, (b >> shift) & 0xff) & 0xff) << shift)
}

// ─── Schemes ─────────────────────────────────────────────────────────────────

/// How the controls are drawn, and the font of the larger text (`font.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Look {
    /// Flat, thin and of one colour (`panel/hardware.rs`, `panel/draw.rs`).
    Flat,
    /// Outlined and colourful (`panel/cartoon.rs`), the DJ beside them.
    Cartoon,
}

/// The ground and text colours of a colour scheme; the accents are shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scheme {
    /// Its number in `settings.json` (`colorScheme`), kept when a scheme is removed.
    pub number: usize,
    /// Its name, as the UI shows it.
    pub name: &'static str,
    pub look: Look,
    /// Whether a knob's arc takes the colour of its parameter's family
    /// ([`knob_arc`]), rather than [`control`]'s.
    pub has_tinted_knobs: bool,
    /// The window.
    pub bg: Rgb,
    /// Panels (the track editor, the menu bar, cards), and a step lighter.
    pub panel: Rgb,
    pub panel_2: Rgb,
    /// An empty step, and the first step of a beat.
    pub cell: Rgb,
    pub cell_beat: Rgb,
    /// Lines, borders, a control's track.
    pub line: Rgb,
    /// Behind plots (waveforms, spectrum, scope).
    pub screen: Rgb,
    /// The frame around a panel over the window.
    pub shade: Rgb,
    /// The row of the selection (the track, the list item).
    pub selected_row: Rgb,
    /// A highlighted menu item or list row.
    pub highlight: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub disabled: Rgb,
}

impl Scheme {
    /// A knob's arc and a slider's lit part in this scheme ([`control`]).
    #[must_use]
    pub fn control(&self) -> Rgb {
        mix(self.text, self.panel, 0.25)
    }
}

/// The colour schemes, in the order Shift + C cycles them: indigo (a
/// saturated ground), graphite, a neutral one, high contrast, for low vision
/// and bright rooms, and cartoon, the one whose controls have a look of its
/// own and the default of a new installation ([`DEFAULT_SCHEME`]). Their
/// numbers have gaps: 2 to 5 were schemes removed since.
pub const SCHEMES: [Scheme; 4] = [
    Scheme {
        number: 1,
        name: "Indigo",
        look: Look::Flat,
        has_tinted_knobs: true,
        bg: 0x0010_112F,
        panel: 0x001B_1E4B,
        panel_2: 0x0022_265C,
        cell: 0x0026_2B66,
        cell_beat: 0x0031_3878,
        line: 0x003A_3F86,
        screen: 0x000B_0C24,
        shade: 0x000B_0C24,
        selected_row: 0x003A_1F55,
        highlight: 0x0033_3A8A,
        text: 0x00E8_E9FF,
        muted: 0x008A_8FC7,
        disabled: 0x0055_5A99,
    },
    // Neutral graphite: a ground without a hue, so the accents are the only colours.
    Scheme {
        number: 6,
        name: "Graphite",
        look: Look::Flat,
        has_tinted_knobs: true,
        bg: 0x000E_0F11,
        panel: 0x001A_1B1F,
        panel_2: 0x0024_262B,
        cell: 0x0027_292F,
        cell_beat: 0x0032_353C,
        line: 0x003C_3F47,
        screen: 0x000A_0A0C,
        shade: 0x0005_0506,
        selected_row: 0x002B_3040,
        highlight: 0x0038_3D4A,
        text: 0x00EC_EEF2,
        muted: 0x008C_919C,
        disabled: 0x0050_545C,
    },
    // High contrast: white text on black, labels nearly as bright, borders
    // and steps that stand out; at least 7:1 for every text on every ground
    // (WCAG AAA), 4.5:1 for what is greyed out and for a button's label on
    // the line colour that fills it, 3:1 for borders (a test checks it).
    Scheme {
        number: 7,
        name: "High contrast",
        look: Look::Flat,
        has_tinted_knobs: false,
        bg: 0x0000_0000,
        panel: 0x000A_0A0A,
        panel_2: 0x0014_1414,
        cell: 0x0024_2424,
        cell_beat: 0x003C_3C3C,
        line: 0x0076_7676,
        screen: 0x0000_0000,
        shade: 0x0000_0000,
        selected_row: 0x0038_2C66,
        highlight: 0x0038_3838,
        text: 0x00FF_FFFF,
        muted: 0x00D6_D6D6,
        disabled: 0x00B4_B4B4,
    },
    // White cards and dark ink on a pastel ground, the grid's here: each view has its own (`Ground`).
    Scheme {
        number: 8,
        name: "Cartoon",
        look: Look::Cartoon,
        has_tinted_knobs: false,
        bg: Ground::Grid.color(),
        panel: 0x00FF_FFFF,
        panel_2: 0x00E6_DAF7,
        cell: 0x00EF_E6FA,
        cell_beat: 0x00DB_C9F5,
        line: 0x00C4_AEE4,
        screen: 0x002A_0F45,
        shade: 0x001B_0830,
        selected_row: 0x00FF_EDA0,
        highlight: 0x00FF_A6D2,
        text: 0x001B_0830,
        muted: 0x004A_2670,
        disabled: 0x0084_6CA6,
    },
];

/// The colour scheme a new installation starts in: the last, Cartoon.
pub const DEFAULT_SCHEME: usize = SCHEMES[SCHEMES.len() - 1].number;

// audit: allow(globals): the scheme in use is one value for every view, read
// where it draws; passing it to each draw function would touch all of them.
thread_local! {
    /// The index in [`SCHEMES`] of the scheme in use. The UI draws on one
    /// thread; each test thread has its own, starting on [`DEFAULT_SCHEME`].
    static CURRENT: Cell<usize> = const { Cell::new(SCHEMES.len() - 1) };
}

/// The scheme in use.
pub fn scheme() -> &'static Scheme {
    &SCHEMES[CURRENT.with(Cell::get)]
}

/// The number of the scheme in use.
pub fn scheme_number() -> usize {
    scheme().number
}

/// Use scheme `number`; false, and nothing changed, when there is no such
/// scheme.
#[must_use]
pub fn set_scheme(number: usize) -> bool {
    let index = SCHEMES.iter().position(|s| s.number == number);
    if let Some(index) = index {
        CURRENT.with(|current| current.set(index));
    }
    index.is_some()
}

/// The number of the scheme after scheme `number`, round again; the first
/// when there is no such scheme.
pub fn next_scheme(number: usize) -> usize {
    let index = SCHEMES.iter().position(|s| s.number == number).map_or(0, |i| (i + 1) % SCHEMES.len());
    SCHEMES[index].number
}

/// The numbers of the schemes, as a message lists them ("1, 6, 7, 8").
pub fn scheme_numbers() -> String {
    SCHEMES.iter().map(|s| s.number.to_string()).collect::<Vec<_>>().join(", ")
}

/// The number of the cartoon scheme, the last, for the tests that draw in it.
#[cfg(test)]
pub const CARTOON: usize = SCHEMES[SCHEMES.len() - 1].number;

/// How the scheme in use draws the controls.
pub fn look() -> Look {
    scheme().look
}

// ─── Ground and text, from the scheme in use ─────────────────────────────────

/// The window's ground: the scheme's, or the pastel of the view drawn.
pub fn bg() -> Rgb {
    match look() {
        Look::Flat => scheme().bg,
        Look::Cartoon => cartoon::ground().color(),
    }
}
pub fn panel() -> Rgb {
    scheme().panel
}
pub fn panel_2() -> Rgb {
    scheme().panel_2
}
pub fn cell() -> Rgb {
    scheme().cell
}
pub fn cell_beat() -> Rgb {
    scheme().cell_beat
}
pub fn line() -> Rgb {
    scheme().line
}
pub fn screen() -> Rgb {
    scheme().screen
}
pub fn shade() -> Rgb {
    scheme().shade
}
pub fn selected_row() -> Rgb {
    scheme().selected_row
}
pub fn highlight() -> Rgb {
    scheme().highlight
}
pub fn text() -> Rgb {
    scheme().text
}
pub fn muted() -> Rgb {
    scheme().muted
}
pub fn disabled() -> Rgb {
    scheme().disabled
}
/// A toast's ground: the scheme's highlight lifted towards the text, so a
/// toast stands out from the panels under it in every scheme.
pub fn toast() -> Rgb {
    match look() {
        Look::Flat => mix(highlight(), text(), 0.15),
        Look::Cartoon => highlight(),
    }
}
/// A toast's edge: the muted text colour, brighter than its ground.
pub fn toast_edge() -> Rgb {
    muted()
}
/// A knob's arc and a slider's lit part: the text colour, a step towards
/// the panel, so a value reads before its control.
pub fn control() -> Rgb {
    scheme().control()
}

/// The arc of the knob labelled `label`: in the flat look, the track colour
/// its parameter's family takes (level peach, tone gold, time sky, pitch
/// mint, space lavender, character orchid) where the scheme tints its
/// knobs, else [`control`]; in the cartoon look, [`hue`].
pub fn knob_arc(label: &str) -> Rgb {
    use family::Family;
    match look() {
        Look::Cartoon => hue(label),
        Look::Flat if !scheme().has_tinted_knobs => control(),
        Look::Flat => match Family::of(label) {
            Some(Family::Level) => PEACH,
            Some(Family::Tone) => GOLD,
            Some(Family::Time) => SKY,
            Some(Family::Pitch) => MINT,
            Some(Family::Space) => LAVENDER,
            Some(Family::Character) => ORCHID,
            None => control(),
        },
    }
}

// ─── Shared ──────────────────────────────────────────────────────────────────

pub const WHITE: Rgb = 0x00FF_FFFF;
/// Black, which colours are mixed towards to darken them.
pub const BLACK: Rgb = 0x0000_0000;

// ─── Accents ─────────────────────────────────────────────────────────────────

const PINK: Rgb = 0x00FF_4FA3;
const CYAN: Rgb = 0x0038_D9F5;
const LIME: Rgb = 0x00B8_F23A;
const YELLOW: Rgb = 0x00FF_D23F;
const VIOLET: Rgb = 0x009B_7BFF;
const ORANGE: Rgb = 0x00FF_8A3D;
const RED: Rgb = 0x00FF_5C6C;

// ─── Roles ───────────────────────────────────────────────────────────────────

/// The app itself: the logo, titles, the header's edge, the view shown,
/// where a dragged item lands. The track, sample or pattern shown in a list
/// has a ring instead ([`selection`]).
pub const ACCENT: Rgb = PINK;
/// Keyboard focus: the grid cursor, the focused control, a text caret.
pub const FOCUS: Rgb = CYAN;
/// The zone drawn with Shift+drag, and how much its shade covers (of 255).
pub const ZONE: Rgb = FOCUS;
pub const ZONE_OPACITY: u8 = 56;
/// What sounds: the transport playing, a switch that is on, the playhead,
/// the beat heard, the pattern next in line, the scope, a plain note.
pub const LIVE: Rgb = LIME;
/// What is on or chosen: a switch that is on, a solo, loop marks, a fixed
/// trig condition. Values themselves are text colour ([`control`]). Where
/// the user is (the active tab, view or mode) is not this yellow: it is the
/// selected ground with an [`ACCENT`] frame round it.
pub const VALUE: Rgb = YELLOW;
/// What waits for its moment: a Perform trigger waiting for its beat or its loop,
/// drawn hollow, then filled in [`LIVE`] green once it is heard.
pub const ARMED: Rgb = ORANGE;
/// What varies by itself: a note's probability or cycle, a random trig
/// condition, an LFO, a track in auto mode.
pub const CHANCE: Rgb = VIOLET;
/// The hits a note makes by itself: retriggers, euclidean pulses.
pub const GENERATED: Rgb = ORANGE;
/// A control taken back from its automation lane, and that lane: the lane
/// plays no more until it is re-enabled, as a DAW marks it.
pub const TAKEN_BACK: Rgb = ORANGE;
/// Problems and mutes (a mute from the MIDI controls is dimmed).
pub const ALERT: Rgb = RED;

/// How many colours the tracks and what comes in turn have.
const TURNS: usize = 10;
/// The track colours of the flat look: softer than the accents and none of
/// them, so a track is never taken for a state (a track pink like a title, say).
const TRACKS: [Rgb; TURNS] = [SKY, PEACH, MINT, LAVENDER, GOLD, ORCHID, TEAL, OLIVE, BRICK, STEEL];
const SKY: Rgb = 0x005A_B8FF;
const PEACH: Rgb = 0x00FF_A86B;
const MINT: Rgb = 0x005E_DCA8;
const LAVENDER: Rgb = 0x00A4_8CFF;
const GOLD: Rgb = 0x00E8_C25A;
const ORCHID: Rgb = 0x00E3_9AC8;
const TEAL: Rgb = 0x003F_A7B5;
const OLIVE: Rgb = 0x00B4_BF62;
const BRICK: Rgb = 0x00D9_8878;
const STEEL: Rgb = 0x0093_A5C4;

/// The colour of the `index`th of things only their order tells apart (a
/// song's patterns, the demos' styles, the tries), round again after the
/// last. A track has its instrument's ([`TrackColor`]).
pub fn in_turn(index: usize) -> Rgb {
    match look() {
        Look::Flat => TRACKS[index % TRACKS.len()],
        Look::Cartoon => cartoon::ROWS[index % TURNS].0,
    }
}

/// `from` blended towards `to` by `amount` (0–1), per channel.
pub fn mix(from: Rgb, to: Rgb, amount: f64) -> Rgb {
    let amount = amount.clamp(0.0, 1.0);
    per_channel(from, to, |a, b| (f64::from(a) + (f64::from(b) - f64::from(a)) * amount).round() as u32)
}

/// A note of colour `color` at `velocity` (0–1): from 35 % of the way to
/// full, over an empty step; always full in the cartoon look, whose rows
/// have a colour of their own.
pub fn note(color: Rgb, velocity: f64) -> Rgb {
    match look() {
        Look::Flat => mix(cell(), color, 0.35 + 0.65 * velocity.clamp(0.0, 1.0)),
        Look::Cartoon => color,
    }
}

/// The WCAG contrast ratio of `a` over `b`, 1 to 21 (the tests check the
/// schemes with it).
#[cfg(test)]
#[must_use]
pub(crate) fn contrast(a: Rgb, b: Rgb) -> f64 {
    let luminance = |c: Rgb| {
        let channel = |shift: u32| {
            let v = f64::from((c >> shift) & 0xFF) / 255.0;
            if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_colours_cycle_and_notes_follow_velocity() {
        assert!(set_scheme(1), "the flat look keeps the scheme's colours");
        assert_eq!(in_turn(0), SKY);
        assert_eq!(in_turn(TURNS), SKY);
        assert_ne!(in_turn(1), in_turn(2));
        assert_eq!(note(PINK, 1.0), PINK);
        assert_eq!(mix(0x000000, 0xFF8040, 0.5), 0x804020);
        assert_ne!(note(PINK, 0.0), cell());
    }

    #[test]
    fn the_high_contrast_scheme_reads_everywhere() {
        let high = SCHEMES.iter().find(|s| s.name == "High contrast").expect("the scheme");
        let grounds = [high.bg, high.panel, high.panel_2, high.cell, high.cell_beat, high.selected_row, high.highlight];
        for ground in grounds {
            assert!(contrast(high.text, ground) >= 7.0, "text on {ground:06X}");
            assert!(contrast(high.muted, ground) >= 7.0, "labels on {ground:06X}");
            assert!(contrast(high.disabled, ground) >= 4.5, "greyed out on {ground:06X}");
        }
        assert!(contrast(high.line, high.panel) >= 3.0, "borders stand out (WCAG non-text)");
        assert!(contrast(high.text, high.line) >= 4.5, "a button's label on its ground (lines fill buttons)");
        assert!(contrast(high.cell_beat, high.cell) >= 1.3, "a beat's first step stands out");
        for accent in [ACCENT, FOCUS, LIVE, VALUE, ARMED, CHANCE, GENERATED, ALERT] {
            assert!(contrast(accent, high.bg) >= 4.5, "accent {accent:06X} on the window");
        }
    }

    #[test]
    fn where_you_are_is_not_what_is_on_or_armed() {
        // Navigation (ACCENT line), a switch that is on (VALUE), a trigger armed (ARMED) and heard (LIVE).
        let roles = [ACCENT, VALUE, ARMED, LIVE];
        for (i, a) in roles.iter().enumerate() {
            assert!(roles[i + 1..].iter().all(|b| a != b), "{a:06X} has one meaning");
        }
        for scheme in SCHEMES {
            assert!(contrast(scheme.text, scheme.selected_row) >= 4.5, "{}: a label on the active tab", scheme.name);
            if scheme.look == Look::Flat {
                assert!(contrast(ACCENT, scheme.selected_row) >= 3.0, "{}: the frame round it", scheme.name);
                assert!(contrast(ARMED, scheme.bg) >= 3.0, "{}: a hollow armed trigger", scheme.name);
            }
        }
    }

    #[test]
    fn track_colours_are_not_accents() {
        let accents = [ACCENT, FOCUS, LIVE, VALUE, ARMED, CHANCE, GENERATED, ALERT];
        assert!(TRACKS.iter().all(|t| !accents.contains(t)));
    }

    #[test]
    fn schemes_cycle_and_change_the_ground_only() {
        assert_eq!(scheme_number(), DEFAULT_SCHEME);
        assert_eq!(DEFAULT_SCHEME, CARTOON, "Cartoon is the default scheme");
        assert_eq!(scheme().look, Look::Cartoon);
        assert_eq!(next_scheme(1), 6);
        assert_eq!(next_scheme(CARTOON), 1);
        assert_eq!(next_scheme(3), 1, "a removed scheme goes to the first");
        let first = bg();
        assert!(set_scheme(6));
        assert_eq!(scheme_number(), 6);
        assert_ne!(bg(), first);
        assert!(!set_scheme(0));
        assert!(!set_scheme(3), "removed");
        assert!(!set_scheme(9));
        assert_eq!(scheme_number(), 6);
        assert!(set_scheme(DEFAULT_SCHEME));
        assert_eq!(bg(), first);
    }
}

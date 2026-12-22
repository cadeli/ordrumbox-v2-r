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

use crate::canvas::{Rgb, per_channel};

pub mod cartoon;
pub use cartoon::{
    CARD_OFF, GREEN, Ground, hue, ink, on_accent, on_ground, row_note, screen_grid, screen_veil, selection, set_ground,
    spectrum_bar, spectrum_peak, synth_card, tooltip,
};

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
    /// Its name, as the UI shows it.
    pub name: &'static str,
    pub look: Look,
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

/// The colour schemes, numbered from 1 as in `settings.json`
/// (`colorScheme`): indigo, amber, deep sea, crimson and toxic
/// (saturated grounds), graphite,
/// a neutral one, high contrast, for low vision and bright rooms, and
/// cartoon, the one whose controls have a look of their own.
pub const SCHEMES: [Scheme; 8] = [
    Scheme {
        name: "Indigo",
        look: Look::Flat,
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
    // Amber on warm brown, a retro terminal.
    Scheme {
        name: "Amber",
        look: Look::Flat,
        bg: 0x0018_1004,
        panel: 0x0026_190A,
        panel_2: 0x0030_200C,
        cell: 0x0038_260E,
        cell_beat: 0x0047_3112,
        line: 0x0066_441A,
        screen: 0x0014_0D03,
        shade: 0x0012_0B03,
        selected_row: 0x004A_2414,
        highlight: 0x005C_3E14,
        text: 0x00FF_EDC8,
        muted: 0x00C0_9660,
        disabled: 0x0070_5434,
    },
    // Electric blue on deep navy.
    Scheme {
        name: "Deep sea",
        look: Look::Flat,
        bg: 0x0004_0C1E,
        panel: 0x000B_1836,
        panel_2: 0x0010_2045,
        cell: 0x0014_2852,
        cell_beat: 0x001A_3366,
        line: 0x0026_4A94,
        screen: 0x0003_0A18,
        shade: 0x0003_070F,
        selected_row: 0x0028_1E58,
        highlight: 0x0020_3C84,
        text: 0x00DB_E9FF,
        muted: 0x0080_A0D8,
        disabled: 0x0040_5A8E,
    },
    // Blood red: a saturated crimson ground, rose text.
    Scheme {
        name: "Crimson",
        look: Look::Flat,
        bg: 0x001C_0006,
        panel: 0x0036_040F,
        panel_2: 0x0046_0816,
        cell: 0x0052_0C1C,
        cell_beat: 0x0068_1226,
        line: 0x008C_1E36,
        screen: 0x0014_0004,
        shade: 0x000E_0003,
        selected_row: 0x0060_1048,
        highlight: 0x0078_1A30,
        text: 0x00FF_E0E6,
        muted: 0x00E0_8A9C,
        disabled: 0x0080_3A4C,
    },
    // Acid green on black, a radioactive terminal.
    Scheme {
        name: "Toxic",
        look: Look::Flat,
        bg: 0x0001_0C01,
        panel: 0x0006_1C06,
        panel_2: 0x000A_280A,
        cell: 0x000E_330E,
        cell_beat: 0x0014_4614,
        line: 0x0020_6A1C,
        screen: 0x0000_0800,
        shade: 0x0000_0500,
        selected_row: 0x0010_3C3C,
        highlight: 0x001A_5218,
        text: 0x00D8_FFC8,
        muted: 0x007C_C46A,
        disabled: 0x0036_6A2E,
    },
    // Neutral graphite: a ground without a hue, so the accents are the only colours.
    Scheme {
        name: "Graphite",
        look: Look::Flat,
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
        name: "High contrast",
        look: Look::Flat,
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
        name: "Cartoon",
        look: Look::Cartoon,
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

// audit: allow(globals): the scheme in use is one value for every view, read
// where it draws; passing it to each draw function would touch all of them.
thread_local! {
    /// The index in [`SCHEMES`] of the scheme in use. The UI draws on one
    /// thread; each test thread has its own.
    static CURRENT: Cell<usize> = const { Cell::new(0) };
}

/// The scheme in use.
pub fn scheme() -> &'static Scheme {
    &SCHEMES[CURRENT.with(Cell::get)]
}

/// The number (from 1) of the scheme in use.
pub fn scheme_number() -> usize {
    CURRENT.with(Cell::get) + 1
}

/// Use scheme `number` (from 1); false, and nothing changed, when there is
/// no such scheme.
#[must_use]
pub fn set_scheme(number: usize) -> bool {
    let valid = (1..=SCHEMES.len()).contains(&number);
    if valid {
        CURRENT.with(|current| current.set(number - 1));
    }
    valid
}

/// The number of the scheme after `number`, round again.
pub fn next_scheme(number: usize) -> usize {
    number % SCHEMES.len() + 1
}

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

/// The app itself: the logo, titles, the header's edge, the selected item
/// of a list, where a dragged item lands.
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

/// The track colours: softer than the accents and none of them, so a track
/// is never taken for a state (the first track pink like a title, say).
const TRACKS: [Rgb; 6] = [SKY, PEACH, MINT, LAVENDER, GOLD, ORCHID];
const SKY: Rgb = 0x005A_B8FF;
const PEACH: Rgb = 0x00FF_A86B;
const MINT: Rgb = 0x005E_DCA8;
const LAVENDER: Rgb = 0x00A4_8CFF;
const GOLD: Rgb = 0x00E8_C25A;
const ORCHID: Rgb = 0x00E3_9AC8;

/// The colour of track `index` (its stripe, its velocity bars, its notes in
/// the piano roll): sky, peach, mint, lavender, gold, orchid, round again;
/// in the cartoon look, that of its row.
pub fn track(index: usize) -> Rgb {
    match look() {
        Look::Flat => TRACKS[index % TRACKS.len()],
        Look::Cartoon => cartoon::row(index),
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
        assert_eq!(track(0), SKY);
        assert_eq!(track(6), SKY);
        assert_ne!(track(1), track(2));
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
        assert_eq!(scheme_number(), 1);
        assert_eq!(next_scheme(1), 2);
        assert_eq!(next_scheme(SCHEMES.len()), 1);
        let first = bg();
        assert!(set_scheme(2));
        assert_eq!(scheme_number(), 2);
        assert_ne!(bg(), first);
        assert!(!set_scheme(0));
        assert!(!set_scheme(SCHEMES.len() + 1));
        assert_eq!(scheme_number(), 2);
        assert!(set_scheme(1));
        assert_eq!(bg(), first);
    }
}

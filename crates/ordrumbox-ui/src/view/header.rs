//! Where the header's controls sit: from the window's margin, a strip of
//! metal with the orDrumbox logo, small, then a row of cards in the note
//! editor's hardware look — the transport, the
//! pattern, the spectrum of the sound playing, the kit and the views (the pattern's
//! generation and what plays live are in the live bar at the window's foot,
//! `live_bar.rs`, laid out by the same [`Cards`]). A card holds two rows of
//! buttons and lists, then its knobs or spins; it keeps its place and its size
//! whatever it shows (the song mode, no pattern).

use super::layout::grid_columns;
use crate::canvas::text_width;
use crate::frame::{HEADER_CONTROLS_HEIGHT, content_top, margin};
use crate::image::LOGO;
use crate::panel::ViewButton;
use crate::panel::hardware::{CARD_HEAD, CARD_PAD, card_content_top, column_width};
use crate::rect::Rect;
use crate::scale::Scale;
use ordrumbox_core::Macro;

/// The macros: their macro and label, short as BPM's (their help gives the
/// whole name). Energy and complexity are knobs of the generation card,
/// variation a slider of the live bar.
pub const MACROS: [(Macro, &str); 3] =
    [(Macro::Energy, "Energy"), (Macro::Complexity, "Complex"), (Macro::Variation, "VARIATION")];

/// The badge before the title of every card that acts on the song (in the
/// song view): the song list in the pattern card's place, the arrangement. A card never changes its domain without it.
pub const SONG_BADGE: &str = "SONG";
/// The badge at the right end of the pattern card's band while the pattern
/// shown waits for the one playing to end its loop, `beats_left` beats from
/// now. A state, never a title; as wide whatever is left.
#[must_use]
pub fn waiting_badge(beats_left: i32) -> String {
    format!("NEXT {beats_left:>2}")
}
/// The title of the spectrum's card.
pub const SPECTRUM_TITLE: &str = "SPECTRUM";
/// The spectrum's narrowest bars (at scale 1), three pixels a band
/// (`spectrum_bars.rs`). Its card takes the width the others leave, so the
/// header fills the window ([`header_controls`]).
const SPECTRUM_MIN_W: i32 = 96;

/// A badge's padding round its word, across and down, and the space after
/// it (at scale 1).
const BADGE_PAD_X: i32 = 3;
const BADGE_PAD_Y: i32 = 1;
const BADGE_GAP: i32 = 4;

/// The chip of a badge whose `word` starts at `x`, on a title band whose
/// text is at `y`.
#[must_use]
pub fn badge_chip(x: i32, y: i32, word: &str, s: Scale) -> Rect {
    let (pad_x, pad_y) = (BADGE_PAD_X * s, BADGE_PAD_Y * s);
    Rect::new(x - pad_x, y - pad_y, text_width(word, s) + 2 * pad_x, 8 * s + 2 * pad_y)
}

/// How far the text after a badge whose `word` starts at `x` begins.
#[must_use]
pub fn after_badge(x: i32, word: &str, s: Scale) -> i32 {
    x + text_width(word, s) + (BADGE_PAD_X + BADGE_GAP) * s
}

/// Where the word of a badge at the right end of a band starts: its chip's
/// right edge at `right`.
#[must_use]
pub fn right_badge_x(right: i32, word: &str, s: Scale) -> i32 {
    right - BADGE_PAD_X * s - text_width(word, s)
}

/// The header's cards, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderCard {
    Transport,
    Pattern,
    Spectrum,
    Kit,
    View,
}

impl HeaderCard {
    pub const ALL: [Self; 5] = [Self::Transport, Self::Pattern, Self::Spectrum, Self::Kit, Self::View];

    /// The title in its band.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Transport => "PLAY",
            Self::Pattern => "PATTERN",
            Self::Spectrum => SPECTRUM_TITLE,
            Self::Kit => "KIT",
            Self::View => "VIEW",
        }
    }
}

/// The space between the metal's edge and the cards (at scale 1).
pub(super) const METAL_PAD: i32 = 4;
/// The logo's height, before the PLAY card (at scale 1): it fills the room
/// left of the grid's steps, where that card starts.
const LOGO_HEIGHT: i32 = 29;
/// How opaque the logo is drawn (0–255): faded into the metal.
pub const LOGO_OPACITY: u8 = 150;
const CARD_GAP: i32 = 6;
pub(super) const COLUMN_GAP: i32 = 6;
pub(super) const CONTROL_GAP: i32 = 4;
/// A row of buttons or lists: its height, and where the two rows start
/// under the title band (at scale 1).
pub(super) const ROW_H: i32 = 20;
const ROW_TOPS: [i32; 2] = [2, 2 + ROW_H + CONTROL_GAP];
/// A knob's height, with its label and value under it, and its narrowest
/// column (at scale 1).
const KNOB_H: i32 = 48;
const KNOB_W: i32 = 40;
/// The macro knobs' narrowest column: their labels are short, their values two digits.
pub(super) const MACRO_KNOB_W: i32 = 36;
/// The groove amount knob's label.
pub const GROOVE_AMOUNT_LABEL: &str = "Groove";

/// The PLAY card's live controls in its title band, after the title: PANIC,
/// the metronome, tap tempo. Their height, where the first starts, and their
/// widths (at scale 1). They stay put whatever the mode badge says.
const BAND_CONTROL_H: i32 = 12;
const BAND_CONTROLS_X: i32 = 34;
const PANIC_W: i32 = 32;
const METRONOME_W: i32 = 32;
const TAP_W: i32 = 22;

/// Where the header's controls are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeaderControls {
    /// The metal behind the cards.
    pub metal: Rect,
    /// The orDrumbox logo, on the metal before the PLAY card, centred on it.
    pub logo: Rect,
    /// The cards, as [`HeaderCard::ALL`] lists them.
    pub cards: [Rect; HeaderCard::ALL.len()],
    /// The mode switch: the pattern, the song.
    pub mode: [Rect; 2],
    pub play: Rect,
    /// REC beside PLAY: records the notes played, in song mode the mixer's
    /// moves into the song's automation.
    pub record: Rect,
    /// In the PLAY card's band, after its title: PANIC (every sound cut now),
    /// the metronome, tap tempo. The same rects in every view and mode.
    pub panic: Rect,
    pub metronome: Rect,
    pub tap: Rect,
    /// The master volume, the mixer's value, beside the tempo.
    pub master: Rect,
    pub bpm: Rect,
    pub pattern: Rect,
    pub beats: Rect,
    /// Previous, next, new, duplicate, and the form of the name, description and tags.
    pub pattern_buttons: [Rect; 5],
    pub kit: Rect,
    /// Every track on a synth sound, every track back on auto-assign, a
    /// random sample on every track.
    pub kit_buttons: [Rect; 3],
    /// The view buttons, as [`ViewButton::ALL`] lists them.
    pub views: [Rect; ViewButton::ALL.len()],
    /// The view card's last column: the track editor (F2) over the note
    /// editor (F7), the panels shown beside or under the view.
    pub track_editor: Rect,
    pub note_editor: Rect,
}

/// The right edge of the metal under cards ending with `last`.
pub(super) fn metal_right(last: Rect, s: Scale) -> i32 {
    last.right() + METAL_PAD * s
}

/// Lays out the cards left to right, a column at a time.
pub(super) struct Cards {
    s: Scale,
    x: i32,
    top: i32,
    /// The left edge of the card being laid out.
    card_x: i32,
    cards: Vec<Rect>,
}

impl Cards {
    /// No card yet; the first starts at `x`, every card's top at `top`.
    pub(super) const fn new(s: Scale, x: i32, top: i32) -> Self {
        Self { s, x, top, card_x: x, cards: Vec::new() }
    }

    /// The cards laid out, left to right: the `N` the layout closed.
    #[expect(clippy::expect_used, reason = "each layout closes the cards it names; the tests lay them out")]
    pub(super) fn finish<const N: usize>(self) -> [Rect; N] {
        self.cards.try_into().expect("as many cards as the layout closed")
    }

    /// Where the next column starts.
    pub(super) const fn x(&self) -> i32 {
        self.x
    }

    /// The top of row `line` (0 or 1) of controls.
    pub(super) fn row_y(&self, line: usize) -> i32 {
        card_content_top(self.top, self.s) + ROW_TOPS[line.min(1)] * self.s
    }

    /// A column whose controls end at `right`.
    pub(super) fn end_column(&mut self, right: i32) {
        self.x = right + COLUMN_GAP * self.s;
    }

    pub(super) fn open(&mut self) {
        self.card_x = self.x;
        self.x += CARD_PAD * self.s;
    }

    pub(super) fn close(&mut self) {
        // The last column's gap is the card's padding.
        self.x += (CARD_PAD - COLUMN_GAP) * self.s;
        self.cards.push(Rect::new(self.card_x, self.top, self.x - self.card_x, card_height(self.s)));
        self.x += CARD_GAP * self.s;
    }

    /// A row of controls `widths` wide (at scale 1) at the column's left,
    /// on row `line` (0 or 1).
    fn row<const N: usize>(&self, line: usize, widths: [i32; N]) -> [Rect; N] {
        let s = self.s;
        let y = self.row_y(line);
        let mut x = self.x;
        widths.map(|w| {
            let rect = Rect::new(x, y, w * s, ROW_H * s);
            x += (w + CONTROL_GAP) * s;
            rect
        })
    }

    /// A column of two rows of controls; the column is as wide as the wider.
    pub(super) fn rows<const A: usize, const B: usize>(
        &mut self,
        top: [i32; A],
        bottom: [i32; B],
    ) -> ([Rect; A], [Rect; B]) {
        let (top, bottom) = (self.row(0, top), self.row(1, bottom));
        let right = top.iter().chain(&bottom).map(|r| r.right()).max().unwrap_or(self.x);
        self.end_column(right);
        (top, bottom)
    }

    /// A knob's column, `min_w` wide at least (at scale 1), and as wide as its label.
    pub(super) fn knob(&mut self, label: &str, min_w: i32) -> Rect {
        let s = self.s;
        let w = column_width(min_w, label, s);
        let rect = Rect::new(self.x, card_content_top(self.top, self.s), w, KNOB_H * s);
        self.x += w + COLUMN_GAP * s;
        rect
    }
}

/// A card's height: its title band, its controls, its padding.
pub(super) fn card_height(scale: Scale) -> i32 {
    (HEADER_CONTROLS_HEIGHT - 2 * METAL_PAD) * scale
}

/// The logo, left on the header's metal whose top-left is `(metal_x, top)`,
/// centred down the cards.
fn logo_rect(metal_x: i32, top: i32, s: Scale) -> Rect {
    let logo_h = LOGO_HEIGHT * s;
    let logo_y = top + METAL_PAD * s + (card_height(s) - logo_h) / 2;
    Rect::new(metal_x + METAL_PAD * s, logo_y, LOGO.width_for(logo_h), logo_h)
}

/// PANIC, the metronome and TAP, side by side on the title band of the
/// `transport` card.
fn band_controls(transport: Rect, s: Scale) -> [Rect; 3] {
    let band_y = transport.y + (CARD_HEAD - BAND_CONTROL_H) / 2 * s;
    let mut band_x = transport.x + BAND_CONTROLS_X * s;
    [PANIC_W, METRONOME_W, TAP_W].map(|width| {
        let rect = Rect::new(band_x, band_y, width * s, BAND_CONTROL_H * s);
        band_x += (width + CONTROL_GAP) * s;
        rect
    })
}

/// The header's controls across a `width` wide window at `scale`: the
/// spectrum's card takes the width to spare, so the last card ends at the
/// right margin whatever the views under it show. A window too narrow gets
/// the smallest header ([`HeaderControls::width`]).
#[must_use]
pub fn header_controls(width: i32, scale: Scale) -> HeaderControls {
    let spectrum_w = SPECTRUM_MIN_W * scale;
    let smallest = lay_out(spectrum_w, scale);
    let spare = width - smallest.width(scale);
    if spare > 0 { lay_out(spectrum_w + spare, scale) } else { smallest }
}

/// The header's controls with spectrum bars `spectrum_w` pixels wide.
fn lay_out(spectrum_w: i32, s: Scale) -> HeaderControls {
    let top = content_top(s);
    let metal_x = margin(s);
    let logo = logo_rect(metal_x, top, s);
    // The PLAY card starts where the grid's steps do, under it.
    let (_, _, x) = grid_columns(metal_x, s);
    let mut c = Cards::new(s, x, top + METAL_PAD * s);

    c.open();
    // PLAY twice as wide as REC, to stand out; both as wide as the mode switch.
    let (mode, [play, record]) = c.rows([36, 36], [48, 24]);
    let bpm = c.knob("BPM", KNOB_W);
    let master = c.knob("MASTER", KNOB_W);
    c.close();

    c.open();
    // The previous and next patterns, one click each, then NEW and DUP under
    // the list; INFO under the beats.
    let ([pattern, beats], pattern_buttons) = c.rows([104, 68], [20, 20, 36, 36, 48]);
    c.close();

    c.open();
    // The spectrum's bars, drawn under the band.
    c.end_column(c.x() + spectrum_w);
    c.close();

    c.open();
    // The kit list over the sound assignment of Shift+H, J and K.
    let ([kit], kit_buttons) = c.rows([136], [40, 44, 44]);
    c.close();

    c.open();
    // The views on the left, the panels beside them on the
    // last: the track editor over the note editor.
    let ([grid, orbit, roll, synth, track_editor], [mixer, stage, kit_view, song, note_editor]) =
        c.rows([36, 40, 36, 40, 40], [36, 40, 36, 40, 40]);
    c.close();

    let cards: [Rect; HeaderCard::ALL.len()] = c.finish();
    let right = metal_right(cards[cards.len() - 1], s);
    let metal = Rect::new(metal_x, top, right - metal_x, HEADER_CONTROLS_HEIGHT * s);
    let transport = cards[HeaderCard::Transport as usize];
    let [panic, metronome, tap] = band_controls(transport, s);
    HeaderControls {
        metal,
        logo,
        cards,
        mode,
        play,
        record,
        panic,
        metronome,
        tap,
        master,
        bpm,
        pattern,
        beats,
        pattern_buttons,
        kit,
        kit_buttons,
        views: ViewButton::ALL.map(|view| match view {
            ViewButton::Grid => grid,
            ViewButton::Orbit => orbit,
            ViewButton::PianoRoll => roll,
            ViewButton::Song => song,
            ViewButton::Synth => synth,
            ViewButton::Mixer => mixer,
            ViewButton::Stage => stage,
            ViewButton::Kit => kit_view,
        }),
        track_editor,
        note_editor,
    }
}

impl HeaderControls {
    /// The song list of the song mode, in the place of the pattern
    /// list and the beats.
    #[must_use]
    pub fn song(&self) -> Rect {
        Rect::new(self.pattern.x, self.pattern.y, self.beats.right() - self.pattern.x, self.pattern.h)
    }

    /// Where the title of `card` starts: `pad` into the card.
    #[must_use]
    pub fn title_x(&self, card: HeaderCard, pad: i32) -> i32 {
        self.card(card).x + pad
    }

    /// The card `card`.
    #[must_use]
    pub fn card(&self, card: HeaderCard) -> Rect {
        self.cards[card as usize]
    }

    /// The spectrum's bars in their card, under its title band.
    #[must_use]
    pub fn spectrum(&self, s: Scale) -> Rect {
        let card = self.card(HeaderCard::Spectrum);
        let top = card_content_top(card.y, s);
        let bottom = card.bottom() - CARD_PAD * s;
        Rect::new(card.x + CARD_PAD * s, top, (card.w - 2 * CARD_PAD * s).max(0), (bottom - top).max(0))
    }

    /// The window's width the header needs: up to the metal's right edge and
    /// the margin.
    #[must_use]
    pub fn width(&self, scale: Scale) -> i32 {
        self.metal.right() + margin(scale)
    }
}

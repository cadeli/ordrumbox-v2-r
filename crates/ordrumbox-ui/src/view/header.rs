//! Where the header's controls sit: from the window's margin, a strip of
//! metal with a row of cards in the note editor's hardware look — the transport, the
//! pattern, its generation, quantize, clear and groove, what plays live (Evolve, Perform
//! and its twelve triggers), the kit and the views. A card holds
//! two rows of buttons and lists, then its knobs or spins; it keeps its place
//! and its size whatever it shows (the song mode, no pattern).

use crate::canvas::text_width;
use crate::frame::{HEADER_CONTROLS_HEIGHT, content_top, margin};
use crate::panel::hardware::CARD_HEAD;
use crate::panel::{Rect, ViewButton};
use crate::scale::Scale;
use ordrumbox_core::{Macro, Trigger};

/// The header's macro knobs: their macro and label, short as BPM's (their
/// help gives the whole name).
pub const MACROS: [(Macro, &str); 3] = [(Macro::Energy, "NRG"), (Macro::Complexity, "CPLX"), (Macro::Variation, "VAR")];

/// The badge before the title of every card that acts on the song (in the
/// song view): the song list in the pattern card's place, the spectrum, the
/// arrangement. A card never changes its domain without it.
pub const SONG_BADGE: &str = "SONG";
/// The badge at the right end of the pattern card's band while the pattern
/// shown waits for the one playing to end its loop. A state, never a title.
pub const WAITING_BADGE: &str = "NEXT";
/// The live card's title in the song view, where it holds the arrangement's
/// buttons.
pub const ARRANGE_TITLE: &str = "ARRANGE";

/// The title of the card that takes the place of the generation card in the
/// song view, where they have nothing to act on.
pub const SPECTRUM_TITLE: &str = "SPECTRUM";

/// The mode switch's labels: what the window edits and plays. The one
/// chosen is also the badge at the right end of the PLAY card's band: what
/// PLAY, Space, BPM and REC act on, whatever the view.
pub const MODES: [&str; 2] = ["PATT", "SONG"];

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
    Generate,
    Live,
    Kit,
    View,
}

impl HeaderCard {
    pub const ALL: [Self; 6] = [Self::Transport, Self::Pattern, Self::Generate, Self::Live, Self::Kit, Self::View];

    /// The title in its band.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Transport => "PLAY",
            Self::Pattern => "PATTERN",
            Self::Generate => "GENERATE",
            Self::Live => "LIVE",
            Self::Kit => "KIT",
            Self::View => "VIEW",
        }
    }
}

/// The live card's switches, both in its title band: an LED, its size and
/// the space before its label (at scale 1). Perform's is left of the title,
/// Evolve's at the band's right end, its label at its right.
const LED_SIZE: i32 = 10;
const LED_GAP: i32 = 4;
pub const EVOLVE_LABEL: &str = "EVOLVE";

/// Perform's triggers in the live card, by rows: those with a key first
/// (Shift+F5–F9), then the moves over the notes.
pub const TRIGGER_ROWS: [[Trigger; 4]; 3] = [
    [Trigger::Fill, Trigger::Drop, Trigger::Sweep, Trigger::Echo],
    [Trigger::Swap, Trigger::Repeat, Trigger::Half, Trigger::Percs],
    [Trigger::Octave, Trigger::Double, Trigger::Shuffle, Trigger::Reverse],
];
/// A trigger's height, the space between two rows of them (three rows fill
/// the card under its band) and around its label (at scale 1).
const TRIGGER_H: i32 = 14;
const TRIGGER_ROW_GAP: i32 = 3;
const TRIGGER_PAD: i32 = 10;

/// The space between the metal's edge and the cards (at scale 1).
const METAL_PAD: i32 = 4;
/// The space inside a card around its controls, between two cards, between
/// two columns of a card and two controls of a row (at scale 1).
const CARD_PAD: i32 = 6;
const CARD_GAP: i32 = 6;
const COLUMN_GAP: i32 = 6;
const CONTROL_GAP: i32 = 4;
/// The space under a card's title band (at scale 1).
const HEAD_GAP: i32 = 4;
/// A row of buttons or lists: its height, and where the two rows start
/// under the title band (at scale 1).
const ROW_H: i32 = 20;
const ROW_TOPS: [i32; 2] = [2, 2 + ROW_H + CONTROL_GAP];
/// A knob's height, with its label and value under it, and its narrowest
/// column (at scale 1).
const KNOB_H: i32 = 48;
const KNOB_W: i32 = 40;
/// The macro knobs' narrowest column: their labels are short, their values two digits.
const MACRO_KNOB_W: i32 = 36;
/// The groove amount knob's label, short as the macros'.
pub const GROOVE_AMOUNT_LABEL: &str = "GRV";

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
    /// The cards, as [`HeaderCard::ALL`] lists them.
    pub cards: [Rect; HeaderCard::ALL.len()],
    /// The mode switch: the pattern, the song.
    pub mode: [Rect; 2],
    pub play: Rect,
    /// REC beside PLAY: records the notes played, in song mode the mixer's
    /// moves into the song's automation.
    pub record: Rect,
    /// In the PLAY card's band, after its title: PANIC (every voice cut now),
    /// the metronome, tap tempo. The same rects in every view and mode.
    pub panic: Rect,
    pub metronome: Rect,
    pub tap: Rect,
    /// The master volume, the mixer's value, beside the tempo.
    pub master: Rect,
    pub bpm: Rect,
    pub pattern: Rect,
    pub beats: Rect,
    /// New, duplicate, and the form of the name, description and tags.
    pub pattern_buttons: [Rect; 5],
    /// The generation: the style list, ♫; drums, bass, chords; the scale
    /// and the key; quantize over clear (humanize and compact are in the
    /// Edit menu); the pattern's groove list and its amount knob.
    pub style: Rect,
    pub generate: Rect,
    pub parts: [Rect; 3],
    pub scale: Rect,
    pub key: Rect,
    pub edit_buttons: [Rect; 2],
    pub groove: Rect,
    pub groove_amount: Rect,
    /// The macros, as [`MACROS`] lists them: energy and complexity in the
    /// generation card, variation in the live card.
    pub macros: [Rect; 3],
    /// The live card's LEDs, on or off, in its title band: Perform left of
    /// LIVE; Evolve at the band's right end, its label at its right.
    pub evolve: Rect,
    pub perform: Rect,
    /// Perform's triggers, as [`TRIGGER_ROWS`] lists them.
    pub triggers: [[Rect; 4]; 3],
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

/// Lays out the cards left to right, a column at a time.
struct Cards {
    s: Scale,
    x: i32,
    top: i32,
    /// The left edge of the card being laid out.
    card_x: i32,
    cards: Vec<Rect>,
}

impl Cards {
    fn open(&mut self) {
        self.card_x = self.x;
        self.x += CARD_PAD * self.s;
    }

    fn close(&mut self) {
        // The last column's gap is the card's padding.
        self.x += (CARD_PAD - COLUMN_GAP) * self.s;
        self.cards.push(Rect::new(self.card_x, self.top, self.x - self.card_x, card_height(self.s)));
        self.x += CARD_GAP * self.s;
    }

    /// Where a card's controls start: under its title band.
    fn content_top(&self) -> i32 {
        self.top + (CARD_HEAD + HEAD_GAP) * self.s
    }

    /// A row of controls `widths` wide (at scale 1) at the column's left,
    /// on row `line` (0 or 1).
    fn row<const N: usize>(&self, line: usize, widths: [i32; N]) -> [Rect; N] {
        let s = self.s;
        let y = self.content_top() + ROW_TOPS[line.min(1)] * s;
        let mut x = self.x;
        widths.map(|w| {
            let rect = Rect::new(x, y, w * s, ROW_H * s);
            x += (w + CONTROL_GAP) * s;
            rect
        })
    }

    /// A column of two rows of controls; the column is as wide as the wider.
    fn rows<const A: usize, const B: usize>(&mut self, top: [i32; A], bottom: [i32; B]) -> ([Rect; A], [Rect; B]) {
        let (top, bottom) = (self.row(0, top), self.row(1, bottom));
        let right = top.iter().chain(&bottom).map(|r| r.x + r.w).max().unwrap_or(self.x);
        self.x = right + COLUMN_GAP * self.s;
        (top, bottom)
    }

    /// Perform's triggers, three rows of small buttons filling the card's
    /// height, each column as wide as its longest label.
    fn triggers(&mut self) -> [[Rect; 4]; 3] {
        let s = self.s;
        let widths: [i32; 4] = std::array::from_fn(|col| {
            let widest = TRIGGER_ROWS.iter().map(|row| text_width(row[col].label(), s)).max().unwrap_or(0);
            widest + TRIGGER_PAD * s
        });
        let mut x = self.x;
        let lefts = widths.map(|w| {
            let left = x;
            x += w + CONTROL_GAP * s;
            left
        });
        self.x = x + (COLUMN_GAP - CONTROL_GAP) * s;
        let mut y = self.content_top();
        TRIGGER_ROWS.map(|_| {
            let top = y;
            y += (TRIGGER_H + TRIGGER_ROW_GAP) * s;
            std::array::from_fn(|col| Rect::new(lefts[col], top, widths[col], TRIGGER_H * s))
        })
    }

    /// A knob's column, `min_w` wide at least (at scale 1), and as wide as its label.
    fn knob(&mut self, label: &str, min_w: i32) -> Rect {
        let s = self.s;
        let w = (min_w * s).max(text_width(label, s) + 4 * s);
        let rect = Rect::new(self.x, self.content_top(), w, KNOB_H * s);
        self.x += w + COLUMN_GAP * s;
        rect
    }
}

/// A card's height: its title band, its controls, its padding.
fn card_height(scale: Scale) -> i32 {
    (HEADER_CONTROLS_HEIGHT - 2 * METAL_PAD) * scale
}

/// Where the label of the live card's LED `led` starts.
#[must_use]
pub fn led_label_x(led: Rect, s: Scale) -> i32 {
    led.x + led.w + LED_GAP * s
}

/// The header's controls at `scale`.
#[must_use]
pub fn header_controls(scale: Scale) -> HeaderControls {
    let s = scale;
    let top = content_top(s);
    let metal_x = margin(s);
    let x = metal_x + METAL_PAD * s;
    let mut c = Cards { s, x, top: top + METAL_PAD * s, card_x: x, cards: Vec::new() };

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
    let ([style, generate], parts) = c.rows([124, 20], [46, 46, 48]);
    let ([scale_spin], [key]) = c.rows([86], [86]);
    let ([quantize], [clear]) = c.rows([48], [48]);
    // The groove list over nothing: its knob is beside it, as the macros'.
    let ([groove], []) = c.rows([86], []);
    let groove_amount = c.knob(GROOVE_AMOUNT_LABEL, MACRO_KNOB_W);
    let [(_, energy), (_, complexity), (_, variation)] = MACROS;
    let (energy, complexity) = (c.knob(energy, MACRO_KNOB_W), c.knob(complexity, MACRO_KNOB_W));
    c.close();

    c.open();
    let variation = c.knob(variation, MACRO_KNOB_W);
    let triggers = c.triggers();
    c.close();

    c.open();
    // The kit list over the sound assignment of Shift+H, J and K.
    let ([kit], kit_buttons) = c.rows([136], [44, 48, 36]);
    c.close();

    c.open();
    // The views on the first three columns, the panels beside them on the
    // last: the track editor over the note editor.
    let ([grid, roll, synth, track_editor], [mixer, kit_view, song, note_editor]) =
        c.rows([36, 36, 40, 40], [36, 36, 40, 40]);
    c.close();

    let cards: [Rect; HeaderCard::ALL.len()] = std::array::from_fn(|i| c.cards.get(i).copied().unwrap_or_default());
    let last = cards[cards.len() - 1];
    let right = last.x + last.w + METAL_PAD * s;
    let metal = Rect::new(metal_x, top, right - metal_x, HEADER_CONTROLS_HEIGHT * s);
    let live = cards[HeaderCard::Live as usize];
    let band_led = |x| Rect::new(x, live.y + (CARD_HEAD - LED_SIZE) / 2 * s, LED_SIZE * s, LED_SIZE * s);
    let perform = band_led(live.x + CARD_PAD * s);
    let evolve = band_led(live.x + live.w - CARD_PAD * s - text_width(EVOLVE_LABEL, s) - (LED_SIZE + LED_GAP) * s);
    let transport = cards[HeaderCard::Transport as usize];
    let band_y = transport.y + (CARD_HEAD - BAND_CONTROL_H) / 2 * s;
    let mut band_x = transport.x + BAND_CONTROLS_X * s;
    let mut band = |width: i32| {
        let rect = Rect::new(band_x, band_y, width * s, BAND_CONTROL_H * s);
        band_x += (width + CONTROL_GAP) * s;
        rect
    };
    let (panic, metronome, tap) = (band(PANIC_W), band(METRONOME_W), band(TAP_W));
    HeaderControls {
        metal,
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
        edit_buttons: [quantize, clear],
        style,
        generate,
        parts,
        scale: scale_spin,
        key,
        groove,
        groove_amount,
        macros: [energy, complexity, variation],
        evolve,
        perform,
        triggers,
        kit,
        kit_buttons,
        views: [grid, roll, song, synth, mixer, kit_view],
        track_editor,
        note_editor,
    }
}

impl HeaderControls {
    /// The song list of the song mode, in the place of the pattern
    /// list and the beats.
    #[must_use]
    pub fn song(&self) -> Rect {
        Rect::new(self.pattern.x, self.pattern.y, self.beats.x + self.beats.w - self.pattern.x, self.pattern.h)
    }

    /// Where the title of `card` starts: `pad` into the card, or right of
    /// the Perform LED in the live card's band (in every mode, so that it
    /// never moves).
    #[must_use]
    pub fn title_x(&self, card: Option<HeaderCard>, pad: i32, s: Scale) -> i32 {
        match card {
            Some(HeaderCard::Live) => led_label_x(self.perform, s),
            Some(card) => self.card(card).x + pad,
            None => self.spectrum_card().x + pad,
        }
    }

    /// The card `card`.
    #[must_use]
    pub fn card(&self, card: HeaderCard) -> Rect {
        self.cards[card as usize]
    }

    /// The song mode's spectrum card: the generation card's place.
    #[must_use]
    pub fn spectrum_card(&self) -> Rect {
        self.card(HeaderCard::Generate)
    }

    /// The spectrum's bars in their card, under its title band.
    #[must_use]
    pub fn spectrum(&self, s: Scale) -> Rect {
        let card = self.spectrum_card();
        let top = card.y + (CARD_HEAD + HEAD_GAP) * s;
        let bottom = card.y + card.h - CARD_PAD * s;
        Rect::new(card.x + CARD_PAD * s, top, (card.w - 2 * CARD_PAD * s).max(0), (bottom - top).max(0))
    }

    /// The window's width the header needs: up to the metal's right edge and
    /// the margin.
    #[must_use]
    pub fn width(&self, scale: Scale) -> i32 {
        self.metal.x + self.metal.w + margin(scale)
    }
}

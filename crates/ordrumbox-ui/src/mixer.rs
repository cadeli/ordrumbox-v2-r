//! The mixer, a main view as the grid is: a strip for each track (its
//! name, its equalizer, its echo and reverb sends, its pan, mute and solo, an LED per
//! effect of the track editor's FX tab, its fader and level meter), then
//! the shared echo and reverb returns, then the master bus (a card for each of its stages, then its fader and
//! meter). The spectrum runs under them all, low: the height goes to the faders.
//! The track strips that do not fit scroll sideways, along a scroll bar
//! under them; the returns and the master keep their place at the right.
//!
//! It wears the synth editor's hardware look, as the note editor does: each
//! strip a card on the metal, its name in the card's title band.
//!
//! [`MixerLayout`] places everything; the controls are panel items, the
//! metal, the strips' cards, the meters and the spectrum are drawn here.

use crate::canvas::Canvas;
use crate::control::{Format, Spec};
use crate::editors::{FX_COUNT, GAIN_STEP_DB};
use crate::output::{self, STAGES};
use crate::panel::fill_rounded;
use crate::panel::hardware::{self, CARD_HEAD, card_title_y};
use crate::panel::scroll_thumb;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;
use crate::theme::Rgb;
use ordrumbox_core::Track;
use ordrumbox_core::num::{db_to_gain, gain_to_db};
use ordrumbox_core::track::EQ_GAIN_DB_RANGE;
use ordrumbox_dsp::MasterSettings;

/// Width of a strip, and the gap between two, at scale 1; the narrowest a
/// track's gets when that makes them all fit.
const STRIP_WIDTH: i32 = 60;
const MIN_TRACK_WIDTH: i32 = 54;
const STRIP_GAP: i32 = 4;
/// The gap between the tracks, the returns and the master.
const SECTION_GAP: i32 = 14;
/// A strip's name row, at its top.
const NAME_HEIGHT: i32 = 18;
/// A knob of a strip, and the rows of them under the name.
const KNOB_HEIGHT: i32 = 50;
const KNOB_ROWS: i32 = TRACK_KNOBS.len() as i32;
/// The row of the mute and solo buttons and of the effects' LEDs, under the knobs.
const BUTTONS_HEIGHT: i32 = 34;
/// The mute and solo buttons' top in their row, and the gap to the LEDs.
const BUTTONS_TOP: i32 = 4;
const LED_GAP: i32 = 5;
/// The mute and solo buttons.
const BUTTON_SIZE: (i32, i32) = (24, 16);
/// An LED of an effect, under the mute and solo buttons (the LED is a disc as high).
const FX_LED_SIZE: (i32, i32) = (8, 6);
/// The row of the track strips' scroll bar, under them, and the bar's thickness in it.
const SCROLL_HEIGHT: i32 = 18;
const SCROLL_BAR: i32 = 12;
/// The shortest thumb of the scroll bar.
const MIN_THUMB: i32 = 16;
/// The master's columns: its controls three abreast, its fader under the last.
const MASTER_COLUMNS: i32 = 3;
/// A meter beside a fader.
const METER_WIDTH: i32 = 6;
/// The bare metal left of, over and right of the strips, at the region's edges.
const EDGE_MARGIN: i32 = 6;
/// The line of a fader's value, under it.
const VALUE_LINE: i32 = 10;
/// A stage's switch at the left of its card's title band, and where its title starts.
const POWER_WIDTH: i32 = 14;
const POWER_INSET: i32 = 3;
const STAGE_TITLE_X: i32 = 18;
/// The gap over the spectrum, at the foot of the mixer.
const SPECTRUM_GAP: i32 = 4;
/// The spectrum's row, its lowest, and the shortest fader before it gives way.
const SPECTRUM_HEIGHT: i32 = 84;
const MIN_SPECTRUM_HEIGHT: i32 = 60;
const MIN_FADER_HEIGHT: i32 = 60;
/// The margin around the spectrum's graph, inside the metal at the foot.
const SPECTRUM_MARGIN: i32 = 4;
/// The quietest level a meter shows, dB.
const METER_FLOOR_DB: f64 = -48.0;

/// A knob of a track strip: the track's setting it turns, its label, its
/// range, how it shows its value, and how it reads the track.
#[derive(Debug, Clone, Copy)]
pub struct TrackKnob {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) spec: Spec,
    pub(crate) format: Format,
    pub(crate) value: fn(&Track) -> f64,
}

impl TrackKnob {
    /// The gain of a band of the equalizer.
    const fn eq(key: &'static str, label: &'static str, value: fn(&Track) -> f64) -> Self {
        let spec = Spec::knob(EQ_GAIN_DB_RANGE.0, EQ_GAIN_DB_RANGE.1, GAIN_STEP_DB, 0.0);
        Self { key, label, spec, format: Format::SignedDecibels, value }
    }

    /// A send.
    const fn send(key: &'static str, label: &'static str, value: fn(&Track) -> f64) -> Self {
        Self { key, label, spec: Spec::knob(0.0, 1.0, 0.01, 0.0).percent(), format: Format::Percent, value }
    }
}

/// The knob rows of a track strip: its equalizer, its sends, then its pan.
pub const TRACK_KNOBS: [TrackKnob; 6] = [
    TrackKnob::eq("eqHighDb", "EQ High", |t| t.eq_high_db),
    TrackKnob::eq("eqMidDb", "EQ Mid", |t| t.eq_mid_db),
    TrackKnob::eq("eqLowDb", "EQ Low", |t| t.eq_low_db),
    TrackKnob::send("echoSend", "Echo", |t| t.echo_send),
    TrackKnob::send("reverbSend", "Reverb", |t| t.reverb_send),
    TrackKnob {
        key: "pan",
        label: "Pan",
        spec: Spec::knob(-1.0, 1.0, 0.01, 0.0).percent(),
        format: Format::Pan,
        value: |t| t.pan,
    },
];

impl TrackKnob {
    /// The knob of track setting `key`.
    #[must_use]
    pub fn of(key: &str) -> Option<&'static Self> {
        TRACK_KNOBS.iter().find(|knob| knob.key == key)
    }
}

/// Where a track strip's parts are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackStrip {
    /// The track it shows.
    pub(crate) track: usize,
    pub(crate) back: Rect,
    pub(crate) name: Rect,
    /// The knobs, in the order of [`TRACK_KNOBS`].
    pub(crate) knobs: [Rect; TRACK_KNOBS.len()],
    pub(crate) mute: Rect,
    pub(crate) solo: Rect,
    /// An LED per effect, in the order of `editors::FX_DEFS`.
    pub(crate) fx: [Rect; FX_COUNT],
    pub(crate) fader: Rect,
    pub(crate) meter: Rect,
}

/// Where a return's strip parts are: its knobs, then its level fader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnStrip {
    pub(crate) back: Rect,
    pub(crate) name: Rect,
    pub(crate) knobs: Vec<Rect>,
    pub(crate) fader: Rect,
}

/// Where the parts of a stage of the master are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageCard {
    pub(crate) back: Rect,
    pub(crate) power: Rect,
    pub(crate) name: Rect,
    /// Its knobs, in the order of its `output::Stage::params`.
    pub(crate) knobs: Vec<Rect>,
}

/// Where the master's parts are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterStrip {
    /// All of it, down to the strips' foot.
    pub(crate) area: Rect,
    /// A card per stage, in the order of [`output::STAGES`].
    pub(crate) stages: [StageCard; STAGES.len()],
    /// The card of its fader.
    pub(crate) back: Rect,
    pub(crate) name: Rect,
    pub(crate) fader: Rect,
    pub(crate) meter: Rect,
}

/// Where everything of the mixer is, in the main editor's region.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerLayout {
    scale: Scale,
    /// The track strips shown, from the first one scrolled to.
    pub(crate) tracks: Vec<TrackStrip>,
    /// How many track strips fit across.
    pub(crate) fits: usize,
    /// The track strips' scroll bar, under them (drawn when they do not all fit).
    pub(crate) scroll_bar: Rect,
    /// The first track strip shown, and the tracks.
    first: usize,
    track_count: usize,
    /// The echo's strip, then the reverb's.
    pub(crate) returns: [ReturnStrip; 2],
    pub(crate) master: MasterStrip,
    /// The master's spectrum, under every strip.
    pub(crate) spectrum: Rect,
}

impl MixerLayout {
    /// The mixer in `region`, for `track_count` tracks, the strips from `first` on.
    pub fn new(region: Rect, track_count: usize, first: usize, scale: Scale) -> Self {
        let s = scale;
        let edge = EDGE_MARGIN * s;
        let area = Rect::new(region.x + edge, region.y + edge, (region.w - 2 * edge).max(0), (region.h - edge).max(0));
        let (strip_w, gap, section_gap) = (STRIP_WIDTH * s, STRIP_GAP * s, SECTION_GAP * s);
        let area_bottom = area.bottom();
        let spectrum_top = area_bottom - spectrum_height(area.h, s);
        let strips_bottom = spectrum_top - SPECTRUM_GAP * s - SCROLL_HEIGHT * s;
        let fader_h = fader_height(area.y, strips_bottom, s);
        // From the right: the master, the reverb, the echo, then the tracks in what is left.
        let master_w = MASTER_COLUMNS * strip_w;
        let right = area.right();
        let master_x = right - master_w;
        let reverb_x = master_x - section_gap - strip_w;
        let echo_x = reverb_x - gap - strip_w;
        let tracks_right = echo_x - section_gap;
        let track_w = track_width((tracks_right - area.x).max(0), track_count, s);
        let fits = usize::try_from((tracks_right - area.x + gap) / (track_w + gap)).unwrap_or(0).max(1);
        let first = first.min(track_count.saturating_sub(fits));
        let tracks = (first..track_count)
            .take(fits)
            .enumerate()
            .map(|(i, track)| {
                let x = area.x + i as i32 * (track_w + gap);
                track_strip(track, Rect::new(x, area.y, track_w, strips_bottom - area.y), fader_h, s)
            })
            .collect();
        let scroll_bar = Rect::new(
            area.x,
            strips_bottom + (SCROLL_HEIGHT - SCROLL_BAR) * s / 2,
            (tracks_right - area.x).max(0),
            SCROLL_BAR * s,
        );
        let [echo, reverb] = output::return_controls();
        let returns = [(echo_x, echo), (reverb_x, reverb)].map(|(x, controls)| {
            // Its knobs, its level on the fader.
            let knob_count = controls.len().saturating_sub(1);
            return_strip(Rect::new(x, area.y, strip_w, strips_bottom - area.y), knob_count, fader_h, s)
        });
        let master = master_strip(Rect::new(master_x, area.y, master_w, strips_bottom - area.y), fader_h, s);
        let spectrum = Rect::new(
            area.x + SPECTRUM_MARGIN * s,
            spectrum_top + SPECTRUM_MARGIN * s,
            (right - area.x - 2 * SPECTRUM_MARGIN * s).max(0),
            (area_bottom - spectrum_top - 2 * SPECTRUM_MARGIN * s).max(0),
        );
        Self { scale, tracks, fits, scroll_bar, first, track_count, returns, master, spectrum }
    }

    /// More track strips than fit: the scroll bar is there.
    #[must_use]
    pub const fn scrolls(&self) -> bool {
        self.track_count > self.fits
    }

    /// Start and length of the scroll bar's thumb, across.
    #[must_use]
    pub fn thumb(&self) -> (i32, i32) {
        scroll_thumb::thumb(self.track(), self.first, self.fits, self.track_count, MIN_THUMB * self.scale)
    }

    /// The first track strip that puts the thumb centred on `x`.
    #[must_use]
    pub fn first_at(&self, x: i32) -> usize {
        scroll_thumb::first_at(self.track(), x, self.fits, self.track_count, MIN_THUMB * self.scale)
    }

    fn track(&self) -> (i32, i32) {
        (self.scroll_bar.x, self.scroll_bar.w)
    }
}

/// The top of knob row `row` of a strip whose top is `top`.
fn knob_row(top: i32, row: i32, s: Scale) -> i32 {
    top + NAME_HEIGHT * s + row * KNOB_HEIGHT * s
}

/// The top of a strip's fader, under its knob rows and the buttons' row.
fn fader_top(top: i32, s: Scale) -> i32 {
    knob_row(top, KNOB_ROWS, s) + (BUTTONS_HEIGHT + 4) * s
}

/// The width of a track's strip in `room` for `track_count` of them: a little
/// narrower than the others when that makes them all fit.
fn track_width(room: i32, track_count: usize, s: Scale) -> i32 {
    let (full, gap) = (STRIP_WIDTH * s, STRIP_GAP * s);
    let shared =
        i32::try_from(track_count).ok().filter(|&count| count > 0).map_or(full, |count| (room + gap) / count - gap);
    if shared >= MIN_TRACK_WIDTH * s { shared.min(full) } else { full }
}

/// The height of the spectrum's row in a region `area_h` tall: low, and lower
/// still where the strips would have too short a fader.
fn spectrum_height(area_h: i32, s: Scale) -> i32 {
    let strips = fader_top(0, s) + (SPECTRUM_GAP + SCROLL_HEIGHT + 4 + VALUE_LINE + MIN_FADER_HEIGHT) * s;
    (area_h - strips).clamp(MIN_SPECTRUM_HEIGHT * s, SPECTRUM_HEIGHT * s)
}

/// The height every fader shares: what the strips leave under their knob rows.
fn fader_height(top: i32, strips_bottom: i32, s: Scale) -> i32 {
    (strips_bottom - (4 + VALUE_LINE) * s - fader_top(top, s)).max(24 * s)
}

/// The fader of a strip whose top is `top`, under its knob rows, `w` wide at
/// `x`, and `h` tall, over its value's line.
fn fader_rect(x: i32, w: i32, top: i32, h: i32, s: Scale) -> Rect {
    Rect::new(x, fader_top(top, s), w, h)
}

/// The line of the value of `fader`, under it.
#[must_use]
pub fn value_line(fader: Rect, s: Scale) -> Rect {
    Rect::new(fader.x, fader.bottom(), fader.w, VALUE_LINE * s)
}

/// The name of a strip in `back`, in its card's title band.
fn name_rect(back: Rect, s: Scale) -> Rect {
    Rect::new(back.x + 4 * s, card_title_y(back.y, s), back.w - 8 * s, 10 * s)
}

/// Knob row `row` of a column `w` wide at `x`, of a strip whose top is `top`.
fn knob_rect(x: i32, w: i32, top: i32, row: i32, s: Scale) -> Rect {
    Rect::new(x + 2 * s, knob_row(top, row, s), w - 4 * s, KNOB_HEIGHT * s - 2 * s)
}

/// The width of a fader in a column `w` wide, its meter beside it.
fn fader_beside_meter(w: i32, s: Scale) -> i32 {
    w - 4 * s - (METER_WIDTH + 6) * s
}

/// The meter beside a fader.
fn meter_rect(fader: Rect, s: Scale) -> Rect {
    let (top, h) = crate::panel::fader_bar(fader, s);
    Rect::new(fader.right(), top, METER_WIDTH * s, h)
}

fn track_strip(track: usize, back: Rect, fader_h: i32, s: Scale) -> TrackStrip {
    let knob = |row: i32| knob_rect(back.x, back.w, back.y, row, s);
    let (bw, bh) = (BUTTON_SIZE.0 * s, BUTTON_SIZE.1 * s);
    let buttons_y = knob_row(back.y, KNOB_ROWS, s) + BUTTONS_TOP * s;
    let fader = fader_rect(back.x + 2 * s, fader_beside_meter(back.w, s), back.y, fader_h, s);
    // The LEDs in a row, under the buttons.
    let (led_w, led_h) = ((FX_LED_SIZE.0 * s).min(back.w / FX_COUNT as i32), FX_LED_SIZE.1 * s);
    let leds_x = back.x + (back.w - FX_COUNT as i32 * led_w) / 2;
    let leds_y = buttons_y + bh + LED_GAP * s;
    TrackStrip {
        track,
        back,
        name: name_rect(back, s),
        knobs: std::array::from_fn(|row| knob(row as i32)),
        mute: Rect::new(back.x + back.w / 2 - bw - s.px(), buttons_y, bw, bh),
        solo: Rect::new(back.x + back.w / 2 + s.px(), buttons_y, bw, bh),
        fx: std::array::from_fn(|i| Rect::new(leds_x + i as i32 * led_w, leds_y, led_w, led_h)),
        fader,
        meter: meter_rect(fader, s),
    }
}

fn return_strip(back: Rect, knob_count: usize, fader_h: i32, s: Scale) -> ReturnStrip {
    let knobs = (0..knob_count as i32).map(|row| knob_rect(back.x, back.w, back.y, row, s)).collect();
    ReturnStrip {
        back,
        name: name_rect(back, s),
        knobs,
        fader: fader_rect(back.x + 2 * s, back.w - 4 * s, back.y, fader_h, s),
    }
}

/// The card of a stage over `back`, its `knob_count` knobs as many abreast as
/// it holds columns of a strip's width, in the middle.
fn stage_card(back: Rect, knob_count: usize, s: Scale) -> StageCard {
    let column = STRIP_WIDTH * s;
    let columns = (back.w / column).min(i32::try_from(knob_count).unwrap_or(i32::MAX)).max(1);
    let left = back.x + (back.w - columns * column) / 2;
    let name = name_rect(back, s);
    let title_x = back.x + STAGE_TITLE_X * s;
    StageCard {
        back,
        power: Rect::new(back.x + POWER_INSET * s, back.y + s.px(), POWER_WIDTH * s, CARD_HEAD * s),
        name: Rect::new(title_x, name.y, (name.right() - title_x).max(0), name.h),
        knobs: (0..knob_count as i32)
            .map(|i| knob_rect(left + i % columns * column, column, back.y, i / columns, s))
            .collect(),
    }
}

/// The master in `area`: the compressor's card across it, the low cut's and
/// the presence's abreast, then the tape's over the limiter's, beside the
/// fader's, the fader in line with the others under the last column.
fn master_strip(area: Rect, fader_h: i32, s: Scale) -> MasterStrip {
    let (column, gap) = (STRIP_WIDTH * s, STRIP_GAP * s);
    let card_height = |rows: i32| (NAME_HEIGHT + rows * KNOB_HEIGHT) * s;
    let (tall, short) = (card_height(3), card_height(1));
    let half = (area.w - gap) / 2;
    let beside_fader = area.w - column - gap;
    let pair_top = area.y + tall + gap;
    let fader_card_top = pair_top + short + gap;
    let backs = [
        Rect::new(area.x, area.y, area.w, tall),
        Rect::new(area.x, pair_top, half, short),
        Rect::new(area.right() - half, pair_top, half, short),
        Rect::new(area.x, fader_card_top, beside_fader, short),
        Rect::new(area.x, fader_card_top + short + gap, beside_fader, short),
    ];
    let back = Rect::new(area.right() - column, fader_card_top, column, (area.bottom() - fader_card_top).max(0));
    let fader = fader_rect(back.x + 2 * s, fader_beside_meter(column, s), area.y, fader_h, s);
    MasterStrip {
        area,
        stages: std::array::from_fn(|i| stage_card(backs[i], STAGES[i].params.len(), s)),
        back,
        name: name_rect(back, s),
        fader,
        meter: meter_rect(fader, s),
    }
}

/// What the mixer draws besides its controls.
#[derive(Debug)]
pub struct MixerView<'a> {
    /// The colour of each track (by track index).
    pub colors: &'a [Rgb],
    /// The level of each track, linear peak (by track index).
    pub levels: &'a [f32],
    /// The track the track editor edits: its strip is lit.
    pub edited: Option<usize>,
    pub master: MasterView<'a>,
}

/// What the master's strip shows.
#[derive(Debug, Clone, Copy)]
pub struct MasterView<'a> {
    pub settings: MasterSettings,
    /// Its level, linear peak.
    pub level: f32,
    /// The spectrum's bytes, one a bin.
    pub spectrum: &'a [u8],
}

/// The corners of the ring round the strip of the track edited (at scale 1).
const RING_RADIUS: i32 = 4;
const METER: Rgb = theme::LIVE;
const METER_HOT: Rgb = theme::ALERT;
/// A meter turns hot over this level, dB.
const METER_HOT_DB: f64 = -3.0;

/// The metal over `metal`, the strips' cards (the edited track's marked in its
/// band, the master's stages dark while they are off), the meters and the spectrum.
pub fn draw(canvas: &mut Canvas, view: &MixerView<'_>, layout: &MixerLayout, metal: Rect) {
    let s = layout.scale;
    hardware::draw_metal(canvas, metal);
    let card = |canvas: &mut Canvas, r: Rect| hardware::draw_card(canvas, r, Some(CARD_HEAD * s), false, s);
    for strip in &layout.tracks {
        let back = strip.back;
        let is_edited = view.edited == Some(strip.track);
        if is_edited {
            fill_rounded(canvas, back, theme::selection(), RING_RADIUS * s);
        }
        let color = view.colors.get(strip.track).copied().unwrap_or_else(theme::panel);
        let ring = if is_edited { 2 * s.px() } else { 0 };
        let head = Some(CARD_HEAD * s - ring);
        hardware::draw_colored_card(canvas, back.inset(ring), color, head, false, s);
        draw_meter(canvas, strip.meter, view.levels.get(strip.track).copied().unwrap_or(0.0));
    }
    for strip in &layout.returns {
        card(canvas, strip.back);
    }
    card(canvas, layout.master.back);
    for (stage, place) in STAGES.iter().zip(&layout.master.stages) {
        hardware::draw_card(canvas, place.back, Some(CARD_HEAD * s), !stage.is_on(&view.master.settings), s);
    }
    if layout.scrolls() {
        scroll_thumb::draw_across(canvas, layout.scroll_bar, layout.thumb(), s);
    }
    let MasterView { level, spectrum, .. } = &view.master;
    draw_meter(canvas, layout.master.meter, *level);
    if layout.spectrum.h > 8 * s {
        output::draw_spectrum(canvas, spectrum, layout.spectrum, s);
    }
}

/// A meter: lit from its foot up to `level` (linear peak) on a dB scale, hot near the top.
pub(crate) fn draw_meter(canvas: &mut Canvas, r: Rect, level: f32) {
    canvas.fill(r, theme::screen());
    let fraction = meter_fraction(f64::from(level));
    let lit = (fraction * f64::from(r.h)) as i32;
    if lit <= 0 {
        return;
    }
    let hot = (meter_fraction(db_to_gain(METER_HOT_DB)) * f64::from(r.h)) as i32;
    canvas.fill_rect(r.x, r.bottom() - lit, r.w, lit, METER);
    if lit > hot {
        canvas.fill_rect(r.x, r.bottom() - lit, r.w, lit - hot, METER_HOT);
    }
}

/// Where a linear peak `level` sits on a meter, 0 at [`METER_FLOOR_DB`] and under, 1 at 0 dB and over.
fn meter_fraction(level: f64) -> f64 {
    if level <= 0.0 {
        return 0.0;
    }
    (1.0 - gain_to_db(level) / METER_FLOOR_DB).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The region in the smallest window.
    const AREA: Rect = Rect::new(8, 40, 760, crate::view::TRACK_EDITOR_HEIGHT);

    #[test]
    fn the_strips_sit_side_by_side_and_inside_the_region() {
        let layout = MixerLayout::new(AREA, 20, 0, Scale::ONE);
        assert!(layout.fits >= 4, "{}", layout.fits);
        assert_eq!(layout.tracks.len(), layout.fits);
        let backs: Vec<Rect> = layout
            .tracks
            .iter()
            .map(|t| t.back)
            .chain(layout.returns.iter().map(|r| r.back))
            .chain([layout.master.area])
            .collect();
        assert!(backs.windows(2).all(|w| w[0].x + w[0].w <= w[1].x), "no strip over another");
        assert!(backs.iter().all(|b| b.x >= AREA.x && b.right() <= AREA.right() && b.bottom() <= AREA.bottom()));
        // Every fader starts at the same height, and is as tall as the master's.
        let faders: Vec<i32> =
            layout.tracks.iter().map(|t| t.fader.y).chain(layout.returns.iter().map(|r| r.fader.y)).collect();
        assert!(faders.iter().all(|&y| y == faders[0]));
        let heights: Vec<i32> = layout
            .tracks
            .iter()
            .map(|t| t.fader.h)
            .chain(layout.returns.iter().map(|r| r.fader.h))
            .chain([layout.master.fader.h])
            .collect();
        assert!(heights.iter().all(|&h| h == heights[0]), "one height for every fader: {heights:?}");
        // No room left under any fader, the master's in line with the others.
        for area in [AREA, Rect::new(8, 40, 900, 720), Rect::new(8, 40, 900, 721)] {
            let layout = MixerLayout::new(area, 20, 0, Scale::ONE);
            let strip = layout.tracks[0];
            assert_eq!(strip.back.bottom() - value_line(strip.fader, Scale::ONE).bottom(), 4, "{area:?}");
            assert_eq!((layout.master.fader.y, layout.master.fader.h), (strip.fader.y, strip.fader.h));
        }
        assert_eq!(layout.tracks[0].knobs[0].y, layout.returns[0].knobs[0].y);
        for strip in &layout.tracks {
            let [first, .., last] = strip.fx;
            assert!(strip.fx.windows(2).all(|w| w[0].x + w[0].w <= w[1].x && w[0].y == w[1].y), "a row of LEDs");
            assert!(first.x >= strip.back.x && last.right() <= strip.back.right(), "{strip:?}");
            assert!(strip.knobs.iter().all(|k| k.bottom() <= strip.mute.y), "the buttons under the knobs");
            assert!(first.y >= strip.mute.bottom() && first.bottom() < strip.fader.y, "{strip:?}");
        }
        assert_eq!(layout.returns[0].knobs.len(), 4, "time, feedback, tone, to reverb");
        assert_eq!(layout.returns[1].knobs.len(), 3, "size, damping, spring");
        let m = &layout.master;
        let spectrum = layout.spectrum;
        assert!(spectrum.h > 60, "{spectrum:?}");
        assert!(m.fader.h > spectrum.h, "the height is the faders': {m:?}");
        // The graph, inset on all four sides, under every strip and the scroll row.
        let margin = SPECTRUM_MARGIN;
        assert_eq!(spectrum.x, AREA.x + EDGE_MARGIN + margin, "a margin at the left");
        assert_eq!(spectrum.right(), AREA.right() - EDGE_MARGIN - margin, "and at the right");
        assert_eq!(spectrum.bottom(), AREA.bottom() - margin);
        let bar = layout.scroll_bar;
        assert!(backs.iter().all(|b| b.bottom() <= bar.y) && bar.bottom() <= spectrum.y);
        assert_eq!(
            (bar.x, bar.right()),
            (AREA.x + EDGE_MARGIN, layout.returns[0].back.x - SECTION_GAP),
            "under the track strips"
        );
        assert!(m.meter.right() <= m.back.right() && m.fader.y > m.name.bottom(), "{m:?}");
        assert!(backs.iter().all(|b| b.y == AREA.y + EDGE_MARGIN), "a margin over the strips");
        assert_eq!(m.back.right(), AREA.right() - EDGE_MARGIN);
        let cards: Vec<Rect> = m.stages.iter().map(|stage| stage.back).chain([m.back]).collect();
        for (i, card) in cards.iter().enumerate() {
            assert!(card.x >= m.area.x && card.right() <= m.area.right() && card.bottom() <= m.area.bottom(), "{m:?}");
            let is_apart = |other: &Rect| {
                card.right() <= other.x
                    || other.right() <= card.x
                    || card.bottom() <= other.y
                    || other.bottom() <= card.y
            };
            assert!(cards[i + 1..].iter().all(is_apart), "no card over another: {m:?}");
        }
        for (stage, place) in STAGES.iter().zip(&m.stages) {
            assert_eq!(place.knobs.len(), stage.params.len());
            let is_inside = |k: &Rect| {
                k.y >= place.power.bottom() && k.bottom() <= place.back.bottom() && k.right() <= place.back.right()
            };
            assert!(place.knobs.iter().all(is_inside), "{}: {place:?}", stage.title);
            assert!(crate::canvas::text_width(stage.title, Scale::ONE) <= place.name.w, "{} fits", stage.title);
        }
    }

    #[test]
    fn the_returns_and_the_master_keep_their_place_whatever_is_scrolled() {
        let few = MixerLayout::new(AREA, 2, 0, Scale::ONE);
        let many = MixerLayout::new(AREA, 40, 7, Scale::ONE);
        assert_eq!(few.returns, many.returns);
        assert_eq!(few.master, many.master);
        assert_eq!(few.scroll_bar, many.scroll_bar);
        assert!(!few.scrolls() && many.scrolls());
        assert_eq!(many.tracks[0].track, 7);
        assert_eq!(many.tracks[0].back, few.tracks[0].back, "the first strip shown is where the first is");
        // Scrolled past the end: the last strips fill the row.
        let end = MixerLayout::new(AREA, 10, 9, Scale::ONE);
        assert_eq!(end.tracks.last().map(|t| t.track), Some(9));
        assert_eq!(end.tracks.len(), end.fits.min(10));
    }

    #[test]
    fn strips_a_little_narrower_hold_one_track_more() {
        // The mixer of the smallest window with the track editor folded: ten tracks need it.
        let area = Rect { w: 942, ..AREA };
        let nine = MixerLayout::new(area, 9, 0, Scale::ONE);
        let ten = MixerLayout::new(area, 10, 0, Scale::ONE);
        assert_eq!((nine.scrolls(), ten.scrolls()), (false, false));
        assert!(ten.tracks[0].back.w < nine.tracks[0].back.w);
        assert_eq!((nine.returns, nine.master), (ten.returns, ten.master));
        assert!(MixerLayout::new(area, 20, 0, Scale::ONE).scrolls());
    }

    #[test]
    fn a_meter_shows_its_level_on_a_db_scale() {
        assert_eq!(meter_fraction(0.0), 0.0);
        assert_eq!(meter_fraction(1.0), 1.0);
        assert_eq!(meter_fraction(2.0), 1.0);
        assert!((meter_fraction(10f64.powf(-24.0 / 20.0)) - 0.5).abs() < 1e-9);
        assert_eq!(meter_fraction(1e-4), 0.0, "under the floor");
    }

    #[test]
    fn draws_at_any_size() {
        for (w, h) in [(1, 1), (60, 40), (900, 520)] {
            let mut pixels = vec![0; w * h];
            let mut canvas = Canvas::new(&mut pixels, w, h);
            let layout = MixerLayout::new(Rect::new(0, 0, w as i32, h as i32), 12, 3, Scale::ONE);
            let master = MasterView { settings: MasterSettings::default(), level: 0.9, spectrum: &[128; 256] };
            let view = MixerView { colors: &[theme::LIVE; 12], levels: &[0.5; 12], edited: Some(4), master };
            draw(&mut canvas, &view, &layout, Rect::new(0, 0, w as i32, h as i32));
        }
    }
}

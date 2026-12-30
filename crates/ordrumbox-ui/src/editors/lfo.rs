//! The LFOs of a track as their controls show them: what one plays, its
//! curve and its knobs, and the LFO tab, a list of those that are on.

use ordrumbox_core::json::Object;
use ordrumbox_core::lfo::{self, SYNC_RATES, WAVE_NAMES, Wave};
use ordrumbox_core::song::BEATS_PER_MEASURE;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{DelayType, Track, num};
use ordrumbox_engine::kit::DEFAULT_DECAY_MS;

use super::TrackView;
use super::layout::{Rows, default_of, value_spec};
use super::tables::{DECAY_KEY, LANES, LFO_TARGETS, LfoTarget, lfo_unit};
use super::values::number;
use crate::control::{Format, Spec};
use crate::panel::{Id, Item, Kind, LfoParam};
use crate::rect::Rect;
use crate::theme;

/// An LFO's phase knob.
const LFO_PHASE: Spec = Spec::knob(0.0, 1.0, 0.01, 0.0).percent();
/// The rates that last whole measures, the first of [`SYNC_RATES`].
pub const MEASURE_RATES: usize = 5;
/// The points of a curve, and the cycles of a random one, which holds a
/// value each.
const CURVE_POINTS: usize = 97;
const RANDOM_CYCLES: f64 = 8.0;

/// A row of the LFO tab and the gap under it, its head line's (at scale 1).
const LIST_ROW_H: i32 = 26;
const LIST_GAP: i32 = 3;
const HEAD_H: i32 = 16;
/// Where a row's curve and its rate start, and how wide they are; the widths
/// of its EDIT button and of the + ADD LFO one (at scale 1).
const CURVE: (i32, i32) = (128, 78);
const RATE_X: i32 = 214;
const EDIT_W: i32 = 36;
const ADD_W: i32 = 70;

/// The LFO of a target on a track; off, the one its LED turns on.
#[derive(Debug)]
pub struct LfoView<'a> {
    track: &'a Track,
    target: &'static LfoTarget,
    index: u8,
    lfo: Object,
    is_on: bool,
}

impl<'a> LfoView<'a> {
    /// The LFO of target `index` of [`LFO_TARGETS`] on `track`.
    #[must_use]
    pub fn new(track: &'a Track, index: u8) -> Option<Self> {
        let target = super::lfo_target(index)?;
        let own = track.field(target.lfo_key).and_then(|v| v.as_object().cloned());
        let is_on = own.is_some();
        Some(Self { track, target, index, lfo: own.unwrap_or_else(|| target.new_lfo()), is_on })
    }

    /// Whether the track has it.
    #[must_use]
    pub const fn is_on(&self) -> bool {
        self.is_on
    }

    /// The LFO, to change.
    #[must_use]
    pub fn into_object(self) -> Object {
        self.lfo
    }

    /// What the track plays for `value` of the LFO: added to its setting, or in its place.
    fn played(&self, value: f64) -> f64 {
        let own = if self.target.is_added { number(self.track, self.target.prop.key) } else { 0.0 };
        (own + value).clamp(self.target.prop.min, self.target.prop.max)
    }

    /// The setting the track plays at transport tick `tick`.
    #[must_use]
    pub fn value_at(&self, tick: f64) -> f64 {
        self.played(lfo::value(&self.lfo, tick))
    }

    /// The transport ticks one of its cycles lasts.
    #[must_use]
    pub fn cycle_ticks(&self) -> f64 {
        f64::from(BEATS_PER_MEASURE * TICK) / lfo::cycles_per_measure(&self.lfo).abs()
    }

    /// How high `value` of the setting is over the range of its knob (0–1).
    #[must_use]
    pub fn level(&self, value: f64) -> f64 {
        self.target.spec().fraction(value)
    }

    /// The ends the setting swings between as the track plays it.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        (self.played(lfo::setting(&self.lfo, "min")), self.played(lfo::setting(&self.lfo, "max")))
    }

    /// `value` of the setting as its knob shows it.
    #[must_use]
    pub fn text(&self, value: f64) -> String {
        self.target.prop.format.value(value, lfo_unit(self.index, LfoParam::Min))
    }

    /// Why the track does not play it, when it does not.
    #[must_use]
    pub fn unheard(&self) -> Option<&'static str> {
        match self.target.prop.key {
            // The decay is the sample's: a synth track has none to move.
            DECAY_KEY if self.track.use_synth => Some("a synth has none"),
            "delayFeedback" if self.track.delay_type == DelayType::Slap => Some("slap: one echo"),
            _ => None,
        }
    }

    /// Its wave's place in [`WAVE_NAMES`].
    #[must_use]
    pub fn wave_index(&self) -> Option<usize> {
        Wave::ALL.iter().position(|&wave| wave == lfo::shape(&self.lfo))
    }

    /// Its rate's place in [`SYNC_RATES`]; `None` for a rate only a file gives.
    #[must_use]
    pub fn rate_index(&self) -> Option<usize> {
        let rate = lfo::cycles_per_measure(&self.lfo);
        SYNC_RATES.iter().position(|&(_, r)| r == rate)
    }

    /// Its rate: the length of a cycle (`4 m`, `1/8`), or a file's own cycles per measure.
    #[must_use]
    pub fn rate_text(&self) -> String {
        match self.rate_index().and_then(|i| SYNC_RATES.get(i)) {
            Some((name, _)) => {
                name.strip_suffix("/1").map_or_else(|| (*name).to_owned(), |measures| format!("{measures} m"))
            }
            None => format!("x{}", num::text(num::round2(lfo::cycles_per_measure(&self.lfo)))),
        }
    }

    /// Its curve over the range of the setting's knob, with a playhead
    /// where it is at transport tick `tick`.
    #[must_use]
    pub fn curve(&self, tick: Option<u64>) -> Kind {
        let spec = self.target.spec();
        let (min, max) = (lfo::setting(&self.lfo, "min"), lfo::setting(&self.lfo, "max"));
        let (shape, phase) = (lfo::shape(&self.lfo), lfo::setting(&self.lfo, "phase"));
        let height = |cycle: f64| {
            let unit = (lfo::wave(cycle + phase, shape) + 1.0) / 2.0;
            spec.fraction(self.played(min + unit * (max - min)))
        };
        let shown = if shape == Wave::Random { RANDOM_CYCLES } else { 1.0 };
        let now = tick.map_or(0.0, |tick| lfo::cycles(&self.lfo, tick as f64));
        let first = (now / shown).floor() * shown;
        let last = (CURVE_POINTS - 1) as f64;
        let points = (0..CURVE_POINTS).map(|i| height(first + shown * i as f64 / last)).collect();
        let playhead = tick.filter(|_| self.is_on).map(|_| (now - first) / shown);
        Kind::Curve { points, playhead, lit: self.is_on && self.unheard().is_none() }
    }

    /// Its Min, Max and Phase knobs.
    #[must_use]
    pub fn knobs(&self) -> [Item; 3] {
        let prop = &self.target.prop;
        let ends = |param, default| (param, self.target.spec_from(default), prop.format);
        [
            ends(LfoParam::Min, self.target.swing.0),
            ends(LfoParam::Max, self.target.swing.1),
            (LfoParam::Phase, LFO_PHASE, Format::Percent),
        ]
        .map(|(param, spec, format)| {
            let value = lfo::setting(&self.lfo, param.key());
            let text = format.value(value, lfo_unit(self.index, param));
            let kind = Kind::labelled_value(spec, value, param.label(), text, false);
            Item::new(Some(Id::Lfo(self.index, param)), Rect::default(), kind)
        })
    }
}

impl LfoTarget {
    /// The knob of its setting, with the setting's default.
    #[must_use]
    pub fn spec(&self) -> Spec {
        let prop = &self.prop;
        self.spec_from(if prop.key == DECAY_KEY { DEFAULT_DECAY_MS } else { default_of(prop.key, prop.min) })
    }

    /// A knob over the range of its setting, `default` its own.
    fn spec_from(&self, default: f64) -> Spec {
        let prop = &self.prop;
        let spec = value_spec(prop, default, true);
        match prop.format {
            Format::Freq => spec.log_full_travel(),
            Format::Millis => spec.log(),
            _ => spec,
        }
    }

    /// The LFO its LED turns on.
    fn new_lfo(&self) -> Object {
        let mut lfo = Object::new();
        lfo.insert("type", WAVE_NAMES[0].into());
        lfo.insert("sync", "1/1".into());
        lfo.insert("min", self.swing.0.into());
        lfo.insert("max", self.swing.1.into());
        lfo.insert("phase", 0.0.into());
        lfo
    }
}

/// The values `track`'s LFOs give its settings at `tick`, the playback's, by
/// setting; none while stopped.
#[must_use]
pub fn lfo_values(track: &Track, tick: Option<u64>) -> Vec<(&'static str, f64)> {
    let Some(tick) = tick else { return Vec::new() };
    active_lfos(track)
        .filter(|lfo| lfo.unheard().is_none())
        .map(|lfo| (lfo.target.prop.key, lfo.value_at(tick as f64)))
        .collect()
}

/// The LFOs of `track` that are on, in the order of [`LFO_TARGETS`].
fn active_lfos(track: &Track) -> impl Iterator<Item = LfoView<'_>> {
    (0..).zip(&LFO_TARGETS).filter_map(|(i, _)| LfoView::new(track, i)).filter(LfoView::is_on)
}

/// The place of setting `key` in [`LFO_TARGETS`], when it takes an LFO.
#[must_use]
pub fn lfo_index(key: &str) -> Option<u8> {
    (0..).zip(&LFO_TARGETS).find_map(|(i, target)| (target.prop.key == key).then_some(i))
}

/// The LFO that moves what lane `lane` (an index in [`LANES`]) sets, by its
/// place in [`LFO_TARGETS`]: that of the track's setting the note's adds to,
/// scales or takes the place of.
#[must_use]
pub fn lane_lfo_index(lane: usize) -> Option<u8> {
    let (key, _) = LANES.get(lane)?;
    lfo_index(match *key {
        "velocity" => "volume",
        "pitch" => "transpose",
        "filterLock" => "filterCutoff",
        "delayLock" => "delayMix",
        key => key,
    })
}

/// The settings the + ADD LFO list offers, those that have one marked.
#[must_use]
pub fn lfo_choices(track: &Track) -> (Vec<String>, Vec<String>) {
    (0..)
        .zip(&LFO_TARGETS)
        .map(|(i, target): (u8, _)| {
            let mark = if LfoView::new(track, i).is_some_and(|lfo| lfo.is_on()) { "  (on)" } else { "" };
            (i.to_string(), format!("{}{mark}", target.prop.label))
        })
        .unzip()
}

/// The LFO tab: how many LFOs the track has, the button that adds one, then
/// a row for each.
pub(super) fn lfo_tab(rows: &mut Rows, view: &TrackView) {
    let s = rows.scale;
    let active: Vec<_> = active_lfos(view.track).collect();
    let head = Rect::new(rows.x, rows.y, rows.w, HEAD_H * s);
    let title = match active.len() {
        0 => "No LFO on this track".to_owned(),
        1 => "1 LFO on this track".to_owned(),
        count => format!("{count} LFOs on this track"),
    };
    rows.items.push(Item::text(head.x, head.text_top(s), title, theme::on_ground(theme::text()), s));
    let add = Rect::new(head.right() - ADD_W * s, head.y, ADD_W * s, head.h);
    rows.items.push(Item::new(Some(Id::LfoAdd), add, Kind::Button { label: "+ ADD LFO".into(), on: false }));
    rows.y = head.bottom() + LIST_GAP * s;
    if active.is_empty() {
        rows.y += LIST_GAP * s;
        rows.text("An LFO moves a setting up and down as it plays.", theme::muted());
        rows.text("Right-click a knob to give it one.", theme::muted());
    }
    for lfo in &active {
        lfo_row(rows, lfo, view.tick);
    }
}

/// The row of `lfo`: its LED, its setting's name over the range it swings
/// in, its curve, its rate, and the button that opens its popup.
fn lfo_row(rows: &mut Rows, lfo: &LfoView, tick: Option<u64>) {
    let s = rows.scale;
    let pad = 3 * s;
    let row = Rect::new(rows.x, rows.y, rows.w, LIST_ROW_H * s);
    let frame = Rect::new(row.x - pad, row.y, row.w + 2 * pad, row.h);
    let line = Rect::new(row.x, row.y + s.px(), row.w, 13 * s);
    let name = lfo.target.prop.label;
    rows.cartridge_head(frame, line, (Id::LfoPower(lfo.index), true), name);
    let (low, high) = lfo.range();
    let range = lfo.unheard().map_or_else(|| format!("{} – {}", lfo.text(low), lfo.text(high)), str::to_owned);
    rows.items.push(Item::text(row.x, line.bottom() + s.px(), range, theme::muted(), s));
    let curve = Rect::new(row.x + CURVE.0 * s, row.y + pad, CURVE.1 * s, row.h - 2 * pad);
    rows.items.push(Item::new(None, curve, lfo.curve(tick)));
    let rate_y = row.y + (row.h - crate::font::SIZE * s) / 2;
    rows.items.push(Item::text(row.x + RATE_X * s, rate_y, lfo.rate_text(), theme::text(), s));
    let edit = Rect::new(row.right() - EDIT_W * s, row.y + 5 * s, EDIT_W * s, row.h - 10 * s);
    rows.items.push(Item::new(Some(Id::LfoEdit(lfo.index)), edit, Kind::Button { label: "EDIT".into(), on: false }));
    rows.y = row.bottom() + LIST_GAP * s;
}

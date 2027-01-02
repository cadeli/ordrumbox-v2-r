//! The editors laid out as panel items.

use super::TrackView;
use super::chord_tab::chord_tab;
use super::generation_tab::generation_tab;
use super::lfo::lfo_tab;
use super::tables::{DECAY_KEY, KNOB_BAR, Prop};
use super::tabs::{fx_tab, loop_tab, sound_tab};
use super::values::{EditorState, has_lfo, moved_value, number};
use crate::canvas::{fit, text_width};
use crate::command::Command;
use crate::control::{Format, Spec, Style};
use crate::font;
use crate::panel::hardware::{CARD_HEAD_GAP, CARD_PAD, card_content_top, card_title_y};
use crate::panel::{EditorTab, Id, Item, KNOB_SIZE, Kind, Step, label_width};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;
use ordrumbox_core::Track;
use ordrumbox_engine::kit::DEFAULT_DECAY_MS;

// ─── Layout ──────────────────────────────────────────────────────────────────

/// The height of a row of the track editor at `scale`.
pub(super) fn row_h(scale: Scale) -> i32 {
    16 * scale
}

/// Height of a row of knobs: the knob, its label, its value.
pub(super) fn knob_row_h(scale: Scale) -> i32 {
    48 * scale
}

/// Height of a row of tabs.
pub(super) const TAB_H: i32 = 14;

/// Height of a line of text among the rows ([`Rows::text`]), per scale unit.
pub(super) const TEXT_LINE: i32 = 12;

/// Height of the track editor's main tab bar: taller than a row of sub-tabs,
/// so it reads as the row of buttons that picks what its second card shows.
pub(super) const MAIN_TAB_H: i32 = 18;

/// The gap between the sound card and the main tab bar, on the metal (at scale 1).
const TAB_BAR_GAP: i32 = 6;

/// How far a card reaches above its first row (at scale 1); on each side,
/// out of the column, it reaches its padding (`CARD_PAD`).
const CARD_TOP_PAD: i32 = 3;
/// Height of the list in the sound card's title band (at scale 1).
const TRACK_LIST_H: i32 = 12;
/// Width of the button of the pedals beside that list (at scale 1).
const PEDALS_W: i32 = 52;
/// The gap under a group's card, before the next (at scale 1).
const GROUP_GAP: i32 = 6;
/// Width of a cartridge's LED, and of a screen's arrow (at scale 1).
pub(super) const LED_W: i32 = 10;
const ARROW_W: i32 = 10;
/// Under a row of tabs, before the next row.
const TAB_ROW_GAP: i32 = 4;
/// The sample bar's line of analysis, at scale 1.
const SAMPLE_INFO_H: i32 = 15;
/// The sample bar's envelope, at scale 1.
const ENVELOPE_H: i32 = 32;
/// The envelope's row with the gap under it, at scale 1.
const ENVELOPE_ROW_H: i32 = 36;

/// A tab: its id, its label, active.
type TabSlot<'a> = (Id, &'a str, bool);

/// Places rows top to bottom in a column.
pub(super) struct Rows {
    pub(super) x: i32,
    pub(super) w: i32,
    pub(super) y: i32,
    pub(super) scale: Scale,
    pub(super) items: Vec<Item>,
}

impl Rows {
    pub(super) fn row(&mut self) -> Rect {
        let r = Rect::new(self.x, self.y, self.w, row_h(self.scale));
        self.y += row_h(self.scale) + 2 * self.scale;
        r
    }

    pub(super) fn label(&mut self, r: Rect, text: &str, key: Option<&'static str>, selected: bool) {
        let s = self.scale;
        if selected {
            self.highlight(r);
        }
        let rect = Rect::new(r.x, r.text_top(s), label_width(s) - 4 * s, 8 * s);
        self.items.push(Item::new(None, rect, Kind::Text { text: text.to_owned(), color: theme::text() }));
        if let Some(key) = key {
            // The row id goes under the label only, with no look of its own.
            let kind = Kind::Text { text: String::new(), color: theme::muted() };
            self.items.push(Item::new(Some(Id::Row(key)), Rect::new(r.x, r.y, label_width(s), r.h), kind));
        }
    }

    /// The highlight of row `r`, the setting selected, a little wider than it.
    pub(super) fn highlight(&mut self, r: Rect) {
        let s = self.scale;
        self.items.push(Item::new(None, Rect::new(r.x - 2 * s, r.y, r.w + 4 * s, r.h), Kind::Highlight));
    }

    /// A row of `label` (the row of setting `row`, when it has one, and
    /// highlighted when `selected`), then list `key` (an [`Id::TrackSelect`]),
    /// `width` wide, showing `kind`.
    pub(super) fn select_row(
        &mut self,
        label: &str,
        (row, selected): (Option<&'static str>, bool),
        (key, width, kind): (&'static str, i32, Kind),
    ) {
        let r = self.row();
        self.label(r, label, row, selected);
        let field = self.field(r, width * self.scale);
        self.items.push(Item::new(Some(Id::TrackSelect(key)), field, kind));
    }

    /// Run `body` with the rows from `x`, `w` wide, then put them back.
    pub(super) fn spanning(&mut self, (x, w): (i32, i32), body: impl FnOnce(&mut Self)) {
        let kept = (self.x, self.w);
        (self.x, self.w) = (x, w);
        body(self);
        (self.x, self.w) = kept;
    }

    /// Run `body` with the rows right of the label column.
    pub(super) fn right_of_labels(&mut self, body: impl FnOnce(&mut Self)) {
        let label_w = label_width(self.scale);
        self.spanning((self.x + label_w, self.w - label_w), body);
    }

    /// A cartridge's head: its `frame`, then on `line` its LED (`led`, lit
    /// when `on`) and its name, dimmed when it is off.
    pub(super) fn cartridge_head(&mut self, frame: Rect, line: Rect, (led, on): (Id, bool), name: &str) {
        let s = self.scale;
        self.items.push(Item::new(None, frame, Kind::Cartridge { on }));
        self.items.push(Item::new(Some(led), Rect::new(line.x, line.y, LED_W * s, line.h), Kind::Led { on }));
        let color = if on { theme::text() } else { theme::muted() };
        self.items.push(Item::text(line.x + (LED_W + 2) * s, line.text_top(s), name, color, s));
    }

    /// A one-line `screen` (its id and its kind) between the arrows that step
    /// through its choice (`step`: an arrow's id), across `r`.
    pub(super) fn screen_arrows(&mut self, r: Rect, (id, screen): (Id, Kind), step: impl Fn(Step) -> Id) {
        let s = self.scale;
        let arrow = ARROW_W * s;
        let previous = Rect::new(r.x, r.y, arrow, r.h);
        let next = Rect::new(r.right() - arrow, r.y, arrow, r.h);
        for (direction, rect, glyph) in [(Step::Previous, previous, font::PREVIOUS), (Step::Next, next, font::NEXT)] {
            let kind = Kind::Button { label: glyph.into(), on: false };
            self.items.push(Item::new(Some(step(direction)), rect, kind));
        }
        let rect = Rect::new(r.x + arrow + 2 * s, r.y, r.w - 2 * (arrow + 2 * s), r.h);
        self.items.push(Item::new(Some(id), rect, screen));
    }

    /// The control part of a row (after its label).
    pub(super) fn field(&self, r: Rect, w: i32) -> Rect {
        let s = self.scale;
        let x = r.x + label_width(s);
        Rect::new(x, r.y + 2 * s, w.min(r.right() - x), r.h - 4 * s)
    }

    /// A row of tabs, one slot each; an empty slot (`None`) keeps its place,
    /// so the tabs after it do not move when it goes.
    pub(super) fn tabs(&mut self, ids: &[Option<TabSlot>]) {
        let count = i32::try_from(ids.len().max(1)).unwrap_or(i32::MAX);
        let slots = (0..count).map(|i| share((self.x, self.w), i, count)).collect();
        self.tab_row(ids, (slots, TAB_H), |label, active| Kind::Tab { label, active });
    }

    /// The track editor's main tabs: the taller, filled tab bar its tab card
    /// starts with. Each is as wide as its label, and an equal part of the rest.
    pub(super) fn main_tabs(&mut self, ids: &[Option<TabSlot>]) {
        let widths: Vec<i32> =
            ids.iter().map(|tab| tab.as_ref().map_or(0, |(_, label, _)| text_width(label, self.scale))).collect();
        let (count, spare) =
            (i32::try_from(widths.len().max(1)).unwrap_or(i32::MAX), self.w - widths.iter().sum::<i32>());
        let mut x = self.x;
        let slots = (0..count).zip(widths).map(|(i, label_w)| {
            let slot = (x, label_w + share((0, spare), i, count).1);
            x += slot.1;
            slot
        });
        let slots = slots.collect();
        self.tab_row(ids, (slots, MAIN_TAB_H), |label, active| Kind::MainTab { label, active });
    }

    /// A row of tabs in `slots` (the x and the width of each), `h` high (at
    /// scale 1), each drawn as `kind` makes it.
    fn tab_row(&mut self, ids: &[Option<TabSlot>], (slots, h): (Vec<(i32, i32)>, i32), kind: fn(String, bool) -> Kind) {
        let s = self.scale;
        let r = Rect::new(self.x, self.y, self.w, h * s);
        for ((x, w), (tab, label, active)) in slots.into_iter().zip(ids).filter_map(|(r, t)| Some((r, t.as_ref()?))) {
            let kind = kind((*label).to_owned(), *active);
            self.items.push(Item::new(Some(*tab), Rect::new(x, r.y, w - s.px(), r.h), kind));
        }
        self.y += (h + TAB_ROW_GAP) * s;
    }

    /// A row of control `id`, a slider (a [`Kind::Value`]).
    pub(super) fn slider(&mut self, id: Id, kind: Kind) {
        let r = self.row();
        self.items.push(Item::new(Some(id), r, kind));
    }

    /// A row of `knobs` (id, a [`Kind::Value`]), each in one of `slots`
    /// equal slots across the row.
    pub(super) fn knob_bar(&mut self, knobs: Vec<(Id, Kind)>, slots: i32) {
        for (i, (id, kind)) in (0..).zip(knobs) {
            self.items.push(Item::new(Some(id), self.slot(i, slots), kind));
        }
        self.y += knob_row_h(self.scale) + 4 * self.scale;
    }

    /// Slot `i` of a row of `slots` knobs, at the current y (which it leaves).
    pub(super) fn slot(&self, i: i32, slots: i32) -> Rect {
        let (x, w) = share((self.x, self.w), i, slots);
        Rect::new(x, self.y, w, knob_row_h(self.scale))
    }

    /// A control that is not a knob in a knob's slot: where the knob would
    /// be, its label under it, on the knobs' label line. The label is the
    /// setting's row (its tooltip), when it has one.
    pub(super) fn slot_choice(
        &mut self,
        slot: Rect,
        label: &str,
        key: Option<&'static str>,
        id: Option<Id>,
        kind: Kind,
    ) {
        let s = self.scale;
        let field = Rect::new(slot.x + 4 * s, slot.y + 7 * s, slot.w - 8 * s, KNOB_SIZE * s - 14 * s);
        self.items.push(Item::new(id, field, kind));
        let width = text_width(label, s).min(slot.w);
        let text = Rect::new(slot.x + (slot.w - width) / 2, slot.y + (KNOB_SIZE + 3) * s, width, 8 * s);
        let kind = Kind::Text { text: label.to_owned(), color: theme::text() };
        self.items.push(Item::new(key.map(Id::Row), text, kind));
    }

    /// A card named `title` round the rows `body` places: its band, then the
    /// rows, then a gap to what follows. The card goes under its rows.
    pub(super) fn group(&mut self, title: &str, body: impl FnOnce(&mut Self)) {
        let s = self.scale;
        let (first, top) = (self.items.len(), self.y);
        self.y = card_content_top(self.y, s);
        body(self);
        let area = Rect::new(self.x, top, self.w, 0);
        let mut head = Vec::new();
        card(&mut head, area, (top, self.y + 2 * s), title, s);
        self.items.splice(first..first, head);
        self.y += GROUP_GAP * s;
    }

    /// A line of `text` in `color`, fitted to the column.
    pub(super) fn text(&mut self, text: &str, color: u32) {
        let s = self.scale;
        self.items.push(Item::text(self.x, self.y, fit(text, self.w, s), color, s));
        self.y += TEXT_LINE * s;
    }
}

/// Grey out the knobs, switches and buttons of `items`, each in its place:
/// the controls of a sample on a track that plays none.
pub fn grey_out<'a>(items: impl IntoIterator<Item = &'a mut Item>) {
    for item in items {
        let (label, style) = match &item.kind {
            Kind::Value { spec, label, .. } => (label.clone().unwrap_or_default(), spec.style),
            Kind::Toggle { on } => ((if *on { "ON" } else { "OFF" }).to_owned(), Style::Knob),
            Kind::Button { label, .. } => (label.clone(), Style::Knob),
            _ => continue,
        };
        item.kind = Kind::Disabled { label, style };
    }
}

/// Part `i` of the span `(x, w)` cut into `n` equal parts: its x and width.
/// The parts fill the span, a pixel left over going to one of them.
pub(super) fn share((x, w): (i32, i32), i: i32, n: i32) -> (i32, i32) {
    (x + i * w / n, (i + 1) * w / n - i * w / n)
}

/// A setting's control: a knob in a bar of knobs, else a stepper for a
/// count and a slider for the rest.
pub(super) fn value_spec(p: &Prop, default: f64, knob: bool) -> Spec {
    let spec = if knob {
        Spec::knob(p.min, p.max, p.step, default)
    } else if p.count {
        Spec::stepper(p.min, p.max, p.step, default)
    } else {
        Spec::slider(p.min, p.max, p.step, default)
    };
    formatted(spec, p)
}

/// `spec` typed as `p` is formatted: out of 100 for a percentage, a pan or a density.
pub(super) fn formatted(spec: Spec, p: &Prop) -> Spec {
    if matches!(p.format, Format::Percent | Format::Pan | Format::Density) { spec.percent() } else { spec }
}

/// Default of a setting, else its minimum.
pub(super) fn default_of(key: &str, min: f64) -> f64 {
    Track::default().field(key).and_then(|v| v.as_f64()).unwrap_or(min)
}

/// A card of the track editor from `top` to `bottom` across the column
/// `area`, `title` in its band; where its rows start.
fn card(items: &mut Vec<Item>, area: Rect, (top, bottom): (i32, i32), title: &str, s: Scale) -> i32 {
    items.push(card_frame(area, (top, bottom), s));
    let title_y = card_title_y(top, s);
    items.push(Item::text(area.x, title_y, fit(title, area.w, s), theme::text(), s));
    card_content_top(top, s)
}

/// The frame of a card from `top` to `bottom` round the column `area`.
fn card_frame(area: Rect, (top, bottom): (i32, i32), s: Scale) -> Item {
    let rect = Rect::new(area.x - CARD_PAD * s, top, area.w + 2 * CARD_PAD * s, bottom - top);
    Item::new(None, rect, Kind::Card)
}

/// The list of tracks in the title band of the sound card, whose top is
/// `top`: the track edited, with its sound; the button of the pedals has the
/// band's end.
fn track_list(view: &TrackView, area: Rect, top: i32, s: Scale) -> Item {
    let (pedals_x, _) = pedals_button((area.x, area.w), s);
    let rect = Rect::new(area.x, top + s.px(), pedals_x - 4 * s - area.x, TRACK_LIST_H * s);
    Item::new(Some(Id::TrackList), rect, view.tracks.kind())
}

/// Where the button of the pedals is across the track editor's `column`, and
/// its width: the button that goes back from them is at the same place.
pub fn pedals_button((x, w): (i32, i32), s: Scale) -> (i32, i32) {
    let button_w = PEDALS_W * s;
    (x + w - button_w, button_w)
}

/// A knob of the knob bar, a setting and its unit: while playing, one with
/// an LFO shows the LFO's value.
pub(super) fn knob_bar_control(view: &TrackView, (p, unit): &(Prop, &'static str)) -> (Id, Kind) {
    let track = view.track;
    let lfo_now = moved_value(&view.lfo, p.key);
    if p.key == DECAY_KEY {
        let spec = value_spec(p, DEFAULT_DECAY_MS, true).log();
        let value = lfo_now.unwrap_or(view.decay);
        let moved = has_lfo(track, DECAY_KEY);
        return (Id::Decay, Kind::labelled_value(spec, value, p.label, p.format.value(value, unit), moved));
    }
    let value = lfo_now.unwrap_or_else(|| number(track, p.key));
    let spec = value_spec(p, default_of(p.key, p.min), true);
    let moved = has_lfo(track, p.key) || lfo_now.is_some();
    (Id::KnobBar(p.key), Kind::labelled_value(spec, value, p.label, p.format.value(value, unit), moved))
}

/// The sound card's rows in `area`: the sample bar (its analysis, its
/// envelope with the decay end), then the knob bar.
fn sound_card(rows: &mut Rows, view: &TrackView, area: Rect) {
    let s = rows.scale;
    let track = view.track;
    // Sample bar: analysis, envelope with the decay end. Its place is kept
    // without a sample (a synth track), so the rows under it stay put when
    // the sound changes.
    if let Some(bar) = &view.sample {
        rows.items.push(Item::text(area.x, rows.y + 2 * s, fit(&bar.info, area.w, s), theme::text(), s));
    }
    rows.y += SAMPLE_INFO_H * s;
    let (points, overlay) = view.sample.as_ref().map_or((Vec::new(), None), |bar| (bar.envelope.clone(), bar.overlay));
    rows.items.push(Item::new(
        None,
        Rect::new(area.x, rows.y, area.w, ENVELOPE_H * s),
        Kind::Envelope { points, overlay },
    ));
    rows.y += ENVELOPE_ROW_H * s;

    let knobs = KNOB_BAR.iter().map(|knob| knob_bar_control(view, knob)).collect();
    let first = rows.items.len();
    rows.knob_bar(knobs, 4);
    // The decay is the sample's: a synth track has none to set.
    if track.use_synth {
        grey_out(rows.items[first..].iter_mut().filter(|i| i.id == Some(Id::Decay)));
    }
}

/// The top of the track editor in `area`, whatever its tab: the sound card
/// (its title band holds the list of tracks; the sample bar, the knob bar),
/// then the main tab bar on the metal; and the rows the tab shown goes on from.
pub(super) fn track_editor_head(view: &TrackView, state: &EditorState, area: Rect, scale: Scale) -> (Vec<Item>, Rows) {
    let s = scale;
    let sound_top = area.y - CARD_TOP_PAD * s;
    // The cards go first, under their rows: the sound card's bottom is known
    // once its rows are placed.
    let mut cards = Vec::new();
    let mut rows = Rows { x: area.x, w: area.w, y: card_content_top(sound_top, s), scale: s, items: Vec::new() };

    sound_card(&mut rows, view, area);
    cards.push(card_frame(area, (sound_top, rows.y + 2 * s), s));
    let list = track_list(view, area, sound_top, s);
    let (pedals_x, pedals_w) = pedals_button((area.x, area.w), s);
    let pedals = Rect::new(pedals_x, list.rect.y, pedals_w, list.rect.h);
    cards.push(list);
    let kind = Kind::Button { label: "PEDALS".into(), on: false };
    cards.push(Item::new(Some(Id::Command(Command::Pedals)), pedals, kind));

    // The main tabs on the metal, as wide as the cards.
    rows.y += TAB_BAR_GAP * s;
    let tabs: Vec<_> = EditorTab::ALL.iter().map(|&tab| Some((Id::Tab(tab), tab.label(), state.tab == tab))).collect();
    rows.spanning((area.x - CARD_PAD * s, area.w + 2 * CARD_PAD * s), |rows| rows.main_tabs(&tabs));

    // No card under the tabs: the tab bar already names the tab, and the metal shows.
    rows.y += (TAB_BAR_GAP + CARD_HEAD_GAP) * s;
    (cards, rows)
}

/// The track editor's widgets in `area`, on a card in the hardware look: its
/// head, then the tab's rows straight on the metal.
pub fn track_editor(view: &TrackView, state: &EditorState, area: Rect, scale: Scale) -> Vec<Item> {
    let (mut cards, mut rows) = track_editor_head(view, state, area, scale);
    match state.tab {
        EditorTab::Fx => fx_tab(&mut rows, view, state),
        EditorTab::Sound => sound_tab(&mut rows, view),
        EditorTab::Lfo => lfo_tab(&mut rows, view),
        EditorTab::Loop => loop_tab(&mut rows, view, state),
        EditorTab::Chords => {
            if let Some(chords) = &view.chords {
                chord_tab(&mut rows, chords, &state.chords);
            }
        }
        EditorTab::Generate => generation_tab(&mut rows, (view.track, &view.lfo), view.compose.as_ref(), state),
    }
    cards.append(&mut rows.items);
    cards
}

/// What the cards of the track editor in the column `area` cover.
#[must_use]
pub fn track_editor_cards(area: Rect, scale: Scale) -> Rect {
    let (pad, top) = (CARD_PAD * scale, CARD_TOP_PAD * scale);
    Rect::new(area.x - pad, area.y - top, area.w + 2 * pad, area.h + top + 2 * scale)
}

/// The `items` of the track editor or the note editor, whose cards cover
/// `cards`, greyed out, as the pattern shown has no track of instrument
/// `name`: none takes a click or a key but the list of tracks, which chooses
/// another; a plate says why.
#[must_use]
pub fn without_instrument(mut items: Vec<Item>, name: &str, cards: Rect, scale: Scale) -> Vec<Item> {
    /// The widest the plate is, its height, and the room beside it (at scale 1).
    const PLATE: (i32, i32) = (280, 36);
    const PLATE_MARGIN: i32 = 16;
    let s = scale;
    let list = items.iter().find(|item| item.id == Some(Id::TrackList)).cloned();
    // The values, the choices and the waveform are another track's: not shown.
    grey_out(items.iter_mut().filter(|item| matches!(item.kind, Kind::Value { .. })));
    for item in &mut items {
        match &mut item.kind {
            Kind::Envelope { points, overlay } => {
                points.clear();
                *overlay = None;
            }
            Kind::Spin { labels, curve, .. } => {
                labels.clear();
                curve.clear();
            }
            _ => {}
        }
    }
    let mut greyed: Vec<Item> = items.into_iter().map(|item| Item { id: None, ..item }).collect();
    greyed.push(Item::new(None, cards, Kind::Veil));
    greyed.extend(list);
    let (cx, cy) = cards.center();
    let (w, h) = ((PLATE.0 * s).min(cards.w - 2 * PLATE_MARGIN * s), PLATE.1 * s);
    let plate = Rect::new(cx - w / 2, cy - h / 2, w, h);
    greyed.push(Item::new(None, plate, Kind::Popup));
    let lines = [(name, theme::text(), -12), ("not in this pattern", theme::muted(), 4)];
    greyed.extend(lines.map(|(text, color, dy)| {
        let text = fit(text, plate.w - 8 * s, s);
        Item::text(cx - text_width(&text, s) / 2, cy + dy * s, text, color, s)
    }));
    greyed
}

/// The track editor in `area` without a track: one card that says so.
pub fn empty_track_editor(area: Rect, scale: Scale) -> Vec<Item> {
    let mut items = Vec::new();
    card(&mut items, area, (area.y - CARD_TOP_PAD * scale, area.bottom() + 2 * scale), "No track", scale);
    items
}

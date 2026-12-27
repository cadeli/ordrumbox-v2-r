//! The kit editor: its view, its layout and its drawing.

use super::ENVELOPE;
use crate::canvas::{Canvas, Direction, chars_width, fit, fit_end, text_width};
use crate::frame::{body_top, footer_top, margin, panels_bottom};
use crate::panel::hardware::{self, CARD_HEAD, LCD_DIM, LCD_TEXT};
use crate::panel::scroll_thumb;
use crate::panel::{Rect, row_at, stroke};
use crate::sample_overlay::Overlay;
use crate::scale::Scale;
use crate::theme::{self, Look};
use crate::{font, mixer};

mod cartoon;

/// What the kit editor shows.
#[derive(Debug)]
pub struct KitView<'a> {
    pub kit: &'a str,
    /// The folder the kit's samples are read from, `-` when not known.
    pub folder: String,
    /// File name of each sample (its instrument is a select of the panel).
    pub samples: Vec<&'a str>,
    /// The instrument each sample plays, else its file's name: its character in the cartoon look.
    pub instruments: Vec<&'a str>,
    /// The pattern's tracks that play each sample, by name (empty: none).
    pub users: Vec<Vec<String>>,
    /// The first of those tracks, by its place in the pattern: the sample has its colour.
    pub tracks: Vec<Option<usize>>,
    /// The level of each sample (linear peak): the loudest of the tracks
    /// that play it, 0 when none plays.
    pub levels: Vec<f32>,
    pub selected: usize,
    /// The first sample of the table shown.
    pub first: usize,
    /// The selected sample's measurements: label and value, always the same
    /// labels ([`KIT_FACTS`]), the value `-` when unknown.
    pub facts: Vec<(&'static str, String)>,
    /// Peak of each slice, 0–1.
    pub envelope: &'a [f64],
    /// How the sample plays, drawn over its waveform.
    pub overlay: Option<Overlay>,
    /// Whether the table, the sample and its waveform are drawn: the map of
    /// sounds takes their place (`sound_map.rs`), painted by the session.
    pub is_table_shown: bool,
}

/// How many measurements the kit editor shows of a sample (note, length,
/// peak, RMS, detected instrument, file): a fixed count, so that nothing
/// under them moves.
pub const KIT_FACTS: usize = 6;
/// Lines of the kit's description.
pub const KIT_DESC_LINES: usize = 2;

/// Where the kit editor's parts are, on four cards over the metal of the
/// synth editor's hardware look: the kit (its name and counts in the title
/// band; folder, title, description), then one row with the table of samples
/// (the column titles in the band; number, name, instrument, the tracks that
/// play it) and the selected sample (its controls on the left, its
/// measurements on a screen on the right), then the waveform on a screen of
/// its own, under both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KitLayout {
    pub(super) scale: Scale,
    pub(super) top: i32,
    pub(super) bottom: i32,
    /// Where its metal ends, on the footer.
    panel_bottom: i32,
    pub(super) left: i32,
    pub(super) width: i32,
    /// Width inside the editor's margins: the kit's and the waveform's cards.
    pub(super) inner_width: i32,
    /// The kit's name, folder, title and description, after their labels.
    pub(super) head_x: i32,
    /// The kit's counts in its title band: the room kept for the longest, so
    /// the name before them keeps its width whatever they say.
    pub(super) counts_x: i32,
    /// The kit's card, its folder line, title line and first description line.
    pub(super) kit_y: i32,
    pub(super) folder_y: i32,
    pub(super) title_y: i32,
    pub(super) desc_y: i32,
    /// The table: its card, its column titles, first row, row height, row count.
    pub(super) table_y: i32,
    pub(super) columns_y: i32,
    pub(super) list_top: i32,
    pub(super) list_width: i32,
    pub(super) row: i32,
    pub(super) list_rows: i32,
    /// Bottom of the row the table and the sample share.
    pub(super) band_bottom: i32,
    /// Columns: the sample's number (its meter before it), sample name, instrument select (its auto-assign button
    /// after it), the tracks playing it.
    pub(super) number_x: i32,
    pub(super) name_x: i32,
    /// Width of a sample's name, before the instrument select.
    name_w: i32,
    pub(super) instrument_x: i32,
    pub(super) users_x: i32,
    /// The selected sample's card beside the table: its left, width,
    /// controls' top, and where its header's file name starts.
    pub(super) sample_x: i32,
    pub(super) sample_width: i32,
    pub(super) sample_head_x: i32,
    pub(super) detail_y: i32,
    /// The measurements' column.
    pub(super) facts_x: i32,
    /// Top of the waveform's card, under the shared row.
    pub(super) wave_y: i32,
}

/// The kit editor's table row height, per scale unit (a select fits in it).
pub(super) const KIT_ROW: i32 = 14;
/// The height of the selected sample's controls (the kit select, the two rows
/// of knobs, the three switches), per scale unit: a test checks it.
pub(super) const KIT_CONTROLS_HEIGHT: i32 = 182;
/// A text line of the kit editor's header and measurements, per scale unit.
pub(super) const KIT_LINE: i32 = 11;
/// Width of the instrument column, per scale unit.
pub(super) const KIT_INSTRUMENT_W: i32 = 112;
/// Width of the meter before a row's number, and the gap after it, per scale unit.
pub(super) const KIT_METER_W: i32 = 4;
const KIT_METER_GAP: i32 = 4;
/// Width of a row's NAME button, per scale unit.
pub(super) const KIT_AUTO_W: i32 = 40;
/// Width of the table's scroll bar, per scale unit.
pub(super) const KIT_BAR: i32 = 8;
/// The widest a sample name gets, in characters.
pub(super) const KIT_NAME_CHARS: usize = 24;
/// Labels of the measurements, in characters (their values after).
pub(super) const KIT_FACT_LABEL: usize = 9;
/// Labels of the kit's header ("Notes"), in characters.
pub(super) const KIT_HEAD_LABEL: usize = 7;
/// A card's padding around what it holds, and the gap between two cards,
/// per scale unit (its title band: [`CARD_HEAD`]).
const KIT_CARD_PAD: i32 = 6;
const KIT_CARD_GAP: i32 = 6;
/// The text of a title band, under its top, per scale unit.
const KIT_HEAD_TEXT: i32 = 3;
/// Share of the inner width the sample table takes; the sample card takes the rest.
const KIT_TABLE_SHARE: i32 = 45;
/// Narrowest table and sample cards, per scale unit.
const KIT_TABLE_MIN_W: i32 = 300;
const KIT_SAMPLE_MIN_W: i32 = 300;
/// The button of the map of sounds, per scale unit: as high as the kit's folder and title.
const MAP_BUTTON_W: i32 = 90;
const MAP_BUTTON_H: i32 = 18;
/// Room kept under the details, per scale unit, when the list's rows are counted.
const KIT_DETAILS_FOOT: i32 = 40;
/// The most samples the room of the kit's counts is kept for (more are fitted to it).
const KIT_COUNTS_WIDEST: usize = 999;

/// The kit's counts, in its title band: its samples and those the pattern's tracks play.
pub(super) fn kit_counts(sample_count: usize, used_count: usize) -> String {
    format!("{sample_count} samples, {used_count} played by the pattern's tracks")
}

/// Where the columns of the kit's table start: the number, the name (and
/// its width), the instrument, the tracks that play the sample.
#[derive(Debug, Clone, Copy)]
struct TableColumns {
    number_x: i32,
    name_x: i32,
    name_w: i32,
    instrument_x: i32,
    users_x: i32,
}

impl KitLayout {
    /// The table and the sample on the shared row: the table's width, the
    /// sample's left and width. Both cards' padding is outside them, so their
    /// contents are a gap and two paddings apart.
    fn shared_row_columns(left: i32, inner_width: i32, gap: i32, pad: i32, scale: Scale) -> (i32, i32, i32) {
        let between = gap + 2 * pad;
        let room = (inner_width - between).max((KIT_TABLE_MIN_W + KIT_SAMPLE_MIN_W) * scale);
        let width = ((room * KIT_TABLE_SHARE / 100).max(KIT_TABLE_MIN_W * scale)).min(room - KIT_SAMPLE_MIN_W * scale);
        (width, left + width + between, room - width)
    }

    /// The rows of the table, in `room` pixels down from its first row: the
    /// rows it had when the details stood under it (`head`, `pad` and `gap`:
    /// a card's title band, padding and the gap between two), 3 to 16, and
    /// enough beside the sample's controls.
    fn list_rows(room: i32, (head, pad, gap): (i32, i32, i32), s: Scale) -> i32 {
        let line = KIT_LINE * s;
        let row = KIT_ROW * s;
        let details_h =
            4 * s + gap + head + 6 * s + (KIT_FACTS as i32 * line).max(KIT_CONTROLS_HEIGHT * s) + KIT_DETAILS_FOOT * s;
        let controls_room = 2 * s + KIT_CONTROLS_HEIGHT * s + pad - 4 * s;
        let min_rows = (controls_room + row - 1) / row;
        ((room - details_h) / row).clamp(3, 16).max(min_rows)
    }

    /// The table's columns from its `left` edge, `list_width` wide: the meter,
    /// the number ("12"), the name, the instrument, the tracks.
    fn table_columns(left: i32, list_width: i32, s: Scale) -> TableColumns {
        let row = KIT_ROW * s;
        let number_x = left + (KIT_METER_W + KIT_METER_GAP) * s;
        // The cartoon look has the sample's character between the two, the name that much shorter.
        let face_w = if theme::look() == Look::Cartoon { row + 2 * s.px() } else { 0 };
        let name_x = number_x + text_width("000", s) + face_w;
        let room = list_width - (name_x - left) - (KIT_INSTRUMENT_W + KIT_AUTO_W) * s - 20 * s;
        let name_w = (chars_width(KIT_NAME_CHARS, s) - face_w).min(room / 2).max(0);
        let instrument_x = name_x + name_w + 8 * s;
        let users_x = instrument_x + (KIT_INSTRUMENT_W + KIT_AUTO_W) * s + 12 * s;
        TableColumns { number_x, name_x, name_w, instrument_x, users_x }
    }

    pub fn new(width: i32, height: i32, scale: Scale, status_count: usize) -> Self {
        let s = scale;
        let margin = margin(scale);
        let top = body_top(scale);
        let bottom = footer_top(height, scale, status_count) - margin / 2;
        let (head, pad, gap) = (CARD_HEAD * s, KIT_CARD_PAD * s, KIT_CARD_GAP * s);
        let left = margin + pad;
        let inner_width = (width - 2 * left).max(40 * s);
        // The table and the sample share one row: the table keeps the height
        // it had next to the details, with a floor for the sample's controls.
        let (list_width, sample_x, sample_width) = Self::shared_row_columns(left, inner_width, gap, pad, s);
        let line = KIT_LINE * s;
        let kit_y = top + 6 * s;
        let folder_y = kit_y + head + 4 * s;
        let title_y = folder_y + line;
        let desc_y = title_y + line;
        let table_y = desc_y + KIT_DESC_LINES as i32 * line + gap;
        let columns_y = table_y + KIT_HEAD_TEXT * s;
        let row = KIT_ROW * s;
        let list_top = table_y + head + 4 * s;
        let list_rows = Self::list_rows(bottom - list_top, (head, pad, gap), s);
        let band_bottom = list_top + list_rows * row + 4 * s;
        let detail_y = table_y + head + 6 * s;
        let wave_y = band_bottom + gap;
        let TableColumns { number_x, name_x, name_w, instrument_x, users_x } = Self::table_columns(left, list_width, s);
        let controls_w = (sample_width / 2).min(360 * s);
        Self {
            scale,
            top,
            bottom,
            panel_bottom: panels_bottom(height, scale, status_count),
            left,
            width,
            inner_width,
            head_x: left + chars_width(KIT_HEAD_LABEL, s),
            counts_x: left + inner_width - text_width(&kit_counts(KIT_COUNTS_WIDEST, KIT_COUNTS_WIDEST), s),
            kit_y,
            folder_y,
            title_y,
            desc_y,
            table_y,
            columns_y,
            list_top,
            list_width,
            row,
            list_rows,
            band_bottom,
            number_x,
            name_x,
            name_w,
            instrument_x,
            users_x,
            sample_x,
            sample_width,
            sample_head_x: sample_x + chars_width(KIT_HEAD_LABEL, s),
            detail_y,
            facts_x: sample_x + controls_w + 16 * s,
            wave_y,
        }
    }

    /// The whole editor, painted as one panel of metal.
    pub(super) fn panel(&self) -> Rect {
        Rect::new(0, self.top, self.width.max(0), (self.panel_bottom - self.top).max(0))
    }

    /// A card from `y` to `bottom`, `width` wide, its padding outside.
    fn card(&self, x: i32, y: i32, width: i32, bottom: i32) -> Rect {
        let pad = KIT_CARD_PAD * self.scale;
        Rect::new(x - pad, y, width + 2 * pad, bottom - y)
    }

    /// A card across the editor.
    fn full_card(&self, y: i32, bottom: i32) -> Rect {
        self.card(self.left, y, self.inner_width, bottom)
    }

    /// The kit's card: its name in the band, its folder, title and description.
    pub(super) fn kit_card(&self) -> Rect {
        self.full_card(self.kit_y, self.table_y - KIT_CARD_GAP * self.scale)
    }

    /// The table's card: the column titles in the band, the rows.
    pub(super) fn table_card(&self) -> Rect {
        self.card(self.left, self.table_y, self.list_width, self.band_bottom)
    }

    /// The selected sample's card, beside the table: its controls and its
    /// measurements. Its waveform is in the card below.
    pub(super) fn sample_card(&self) -> Rect {
        self.card(self.sample_x, self.table_y, self.sample_width, self.band_bottom)
    }

    /// The waveform's card: under the row the table and the sample share.
    pub(super) fn wave_card(&self) -> Rect {
        self.full_card(self.wave_y, self.bottom)
    }

    /// The text of the title band of a card at `card_y`.
    pub(super) fn head_text_y(&self, card_y: i32) -> i32 {
        card_y + KIT_HEAD_TEXT * self.scale
    }

    /// The title band's height, per [`Scale`].
    pub(super) fn head_h(&self) -> i32 {
        CARD_HEAD * self.scale
    }

    /// The measurements' screen, right of the sample's controls.
    pub(super) fn facts_screen(&self) -> Rect {
        let s = self.scale;
        let x = self.facts_x - 6 * s;
        Rect::new(
            x,
            self.detail_y - 4 * s,
            self.sample_x + self.sample_width - x,
            self.facts_bottom() - self.detail_y + 4 * s,
        )
    }

    /// The width of a measurement's label; its value follows.
    pub fn fact_label_w(&self) -> i32 {
        chars_width(KIT_FACT_LABEL, self.scale)
    }

    /// The top of measurement `line`'s text.
    pub fn fact_y(&self, line: usize) -> i32 {
        let s = self.scale;
        self.detail_y + 2 * s + line as i32 * KIT_LINE * s
    }

    /// The value of measurement `line`, for the hover that shows it in full.
    pub fn fact_rect(&self, line: usize) -> Rect {
        let s = self.scale;
        let value_x = self.facts_x + self.fact_label_w();
        Rect::new(
            value_x,
            self.fact_y(line),
            (self.sample_x + self.sample_width - 4 * s - value_x).max(0),
            font::SIZE * s,
        )
    }

    /// Where the selected sample's selects and knobs go.
    pub fn controls_area(&self) -> Rect {
        Rect::new(self.sample_x, self.detail_y, (self.facts_x - self.sample_x - 16 * self.scale).max(0), 0)
    }

    /// The kit's title, a click edits it.
    pub fn title_rect(&self) -> Rect {
        let x = self.head_x;
        Rect::new(x, self.title_y, self.map_button().x - 4 * self.scale - x, 8 * self.scale)
    }

    /// The button of the map of sounds, at the right of the kit's folder and title.
    pub fn map_button(&self) -> Rect {
        let s = self.scale;
        Rect::new(self.left + self.inner_width - MAP_BUTTON_W * s, self.folder_y, MAP_BUTTON_W * s, MAP_BUTTON_H * s)
    }

    /// Where the map of sounds goes: the place of the table, the sample and the waveform.
    pub fn map_area(&self) -> Rect {
        self.full_card(self.table_y, self.bottom)
    }

    /// Line `line` of the kit's description, a click edits it.
    pub fn desc_rect(&self, line: usize) -> Rect {
        let x = self.head_x;
        let y = self.desc_y + line as i32 * KIT_LINE * self.scale;
        Rect::new(x, y, self.left + self.inner_width - x, 8 * self.scale)
    }

    /// The title of the column of tracks playing each sample.
    pub fn played_by_rect(&self) -> Rect {
        let x = self.users_x;
        Rect::new(x, self.columns_y, (self.left + self.list_width - x).max(0), 8 * self.scale)
    }

    /// The instrument select of the table's row `row` (from the first shown).
    pub fn instrument_rect(&self, row: usize) -> Rect {
        let s = self.scale;
        let y = self.list_top + row as i32 * self.row;
        Rect::new(self.instrument_x, y + s.px(), KIT_INSTRUMENT_W * s, self.row - 2 * s)
    }

    /// The meter before the number of the table's row `row` (from the first shown).
    pub fn meter_rect(&self, row: usize) -> Rect {
        let s = self.scale;
        let y = self.list_top + row as i32 * self.row;
        Rect::new(self.left, y + 2 * s, KIT_METER_W * s, self.row - 4 * s)
    }

    /// The auto-assign button of the table's row `row`, after its select.
    pub fn auto_rect(&self, row: usize) -> Rect {
        let select = self.instrument_rect(row);
        Rect { x: select.right() + 4 * self.scale, w: KIT_AUTO_W * self.scale, ..select }
    }

    pub fn shown(&self) -> usize {
        self.list_rows as usize
    }

    /// The largest first row of a list of `count` samples: the last ones at the bottom.
    pub fn last_first(&self, count: usize) -> usize {
        count.saturating_sub(self.shown())
    }

    /// The table's scroll bar, right of the rows.
    pub fn scroll_bar(&self) -> Rect {
        let w = KIT_BAR * self.scale;
        Rect::new(self.left + self.list_width - w, self.list_top, w, self.shown() as i32 * self.row)
    }

    /// Start and length of the scroll bar's thumb: the `shown` rows of `count` from `first`.
    pub fn thumb(&self, first: usize, count: usize) -> (i32, i32) {
        scroll_thumb::thumb(self.bar_track(), first, self.shown(), count, scroll_thumb::MIN_THUMB * self.scale)
    }

    /// The first row that puts the thumb centred on height `y`.
    pub fn first_at(&self, y: i32, count: usize) -> usize {
        scroll_thumb::first_at(self.bar_track(), y, self.shown(), count, scroll_thumb::MIN_THUMB * self.scale)
    }

    fn bar_track(&self) -> (i32, i32) {
        let bar = self.scroll_bar();
        (bar.y, bar.h)
    }

    /// Whether `(x, y)` is over the table's rows, its bar included.
    pub fn table_contains(&self, x: i32, y: i32) -> bool {
        Rect::new(self.left, self.list_top, self.list_width, self.shown() as i32 * self.row).contains(x, y)
    }

    /// Right edge of the table's text: the scroll bar's left side when `count` samples need one.
    pub fn text_right(&self, count: usize) -> i32 {
        let right = self.left + self.list_width;
        if count > self.shown() { right - (KIT_BAR + 4) * self.scale } else { right }
    }

    /// The sample of the list under `(x, y)`, the table shown from `first`.
    pub fn sample_at(&self, first: usize, count: usize, x: i32, y: i32) -> Option<usize> {
        let list =
            Rect::new(self.left, self.list_top, self.text_right(count) - self.left, self.shown() as i32 * self.row);
        if !list.contains(x, y) {
            return None;
        }
        let i = first + row_at(y, self.list_top, self.row)?;
        (i < count).then_some(i)
    }

    /// Where the waveform goes: the screen inside its own card, under the
    /// row the table and the sample share.
    pub fn envelope_rect(&self) -> Rect {
        let s = self.scale;
        let y = self.wave_y + CARD_HEAD * s + 4 * s;
        Rect::new(self.left, y, self.inner_width, (self.bottom - y - KIT_CARD_PAD * s).max(0))
    }

    /// Bottom of the measurements' screen, beside the sample's controls.
    pub(super) fn facts_bottom(&self) -> i32 {
        self.detail_y + KIT_FACTS as i32 * KIT_LINE * self.scale + 2 * self.scale
    }
}

/// The kit editor's table, on its card: column titles in the band, then a
/// row per sample shown, its meter, its number, file and the tracks that play it; the
/// scroll bar when they do not fit.
fn draw_kit_samples(canvas: &mut Canvas, kit: &KitView, layout: &KitLayout) {
    let scale = layout.scale;
    hardware::draw_card(canvas, layout.table_card(), Some(layout.head_h()), false, scale);
    let columns_y = layout.columns_y;
    canvas.text(layout.number_x, columns_y, "#", scale, theme::text());
    canvas.text(layout.name_x, columns_y, "File", scale, theme::text());
    canvas.text(layout.instrument_x, columns_y, "Instrument", scale, theme::text());
    // "Played by track" is an item of the panel: it has a tooltip.
    if kit.samples.is_empty() {
        canvas.text(layout.name_x, layout.list_top + 3 * scale, "No samples in this kit", scale, theme::muted());
    }
    let first = kit.first;
    let count = kit.samples.len();
    for (row, (i, name)) in kit.samples.iter().enumerate().skip(first).take(layout.shown()).enumerate() {
        let y = layout.list_top + row as i32 * layout.row;
        let text_y = y + (layout.row - font::SIZE * scale) / 2;
        let selected = i == kit.selected;
        let is_colored = theme::look() == Look::Cartoon;
        if is_colored {
            cartoon::draw_row(canvas, kit, layout, (i, y));
        } else if selected {
            canvas.fill_rect(
                layout.left - 2 * scale,
                y,
                layout.list_width + 4 * scale,
                layout.row,
                theme::selected_row(),
            );
            let ring = Rect::new(layout.left - 2 * scale, y, layout.list_width + 4 * scale, layout.row);
            stroke(canvas, ring, scale.px(), theme::selection());
        }
        mixer::draw_meter(canvas, layout.meter_rect(row), kit.levels.get(i).copied().unwrap_or(0.0));
        canvas.text(layout.number_x, text_y, &(i + 1).to_string(), scale, theme::muted());
        canvas.text(layout.name_x, text_y, &fit(name, layout.name_w, scale), scale, theme::text());
        let (users, color) = match kit.users.get(i).filter(|u| !u.is_empty()) {
            Some(users) => (users.join(", "), theme::text()),
            None => ("-".to_owned(), theme::muted()),
        };
        canvas.text(
            layout.users_x,
            text_y,
            &fit(&users, layout.text_right(count) - layout.users_x, scale),
            scale,
            color,
        );
    }

    if count > layout.shown() {
        scroll_thumb::draw(canvas, layout.scroll_bar(), layout.thumb(first, count), scale);
    }
}

/// The kit editor, in the synth editor's hardware look: the metal, the kit's
/// card, the table's and the selected sample's side by side (its controls are
/// panel items; its measurements on a screen), then the waveform's card.
pub(super) fn draw_kit(canvas: &mut Canvas, kit: &KitView, layout: &KitLayout) {
    let scale = layout.scale;
    let fitted = |text: &str, width: i32| fit(text, width, scale);
    let fitted_end = |text: &str, width: i32| fit_end(text, width, scale);
    let right = layout.left + layout.inner_width;
    hardware::draw_metal(canvas, layout.panel());

    // The kit: its name and counts in the band, then the labels of its title
    // and description (their texts are the panel's, a click edits them).
    hardware::draw_card(canvas, layout.kit_card(), Some(layout.head_h()), false, scale);
    let used = kit.users.iter().filter(|u| !u.is_empty()).count();
    let counts = fitted(&kit_counts(kit.samples.len(), used), right - layout.counts_x);
    let head_y = layout.head_text_y(layout.kit_y);
    canvas.text(layout.left, head_y, "KIT", scale, theme::text());
    let name = fitted(kit.kit, layout.counts_x - layout.head_x - 8 * scale);
    canvas.text(layout.head_x, head_y, &name, scale, theme::on_ground(theme::ACCENT));
    // Right-aligned in their room: only they move when they change.
    canvas.text(right - text_width(&counts, scale), head_y, &counts, scale, theme::text());
    for (label, y) in [("Folder", layout.folder_y), ("Title", layout.title_y), ("Notes", layout.desc_y)] {
        canvas.text(layout.left, y, label, scale, theme::muted());
    }
    let folder = fitted_end(&kit.folder, layout.map_button().x - 4 * scale - layout.head_x);
    canvas.text(layout.head_x, layout.folder_y, &folder, scale, theme::text());

    if kit.is_table_shown {
        draw_kit_samples(canvas, kit, layout);
        draw_kit_sample(canvas, kit, layout);
    }
}

/// The selected sample: its number, file and measurements beside the table,
/// its waveform under both.
fn draw_kit_sample(canvas: &mut Canvas, kit: &KitView, layout: &KitLayout) {
    let scale = layout.scale;
    let fitted = |text: &str, width: i32| fit(text, width, scale);
    let fitted_end = |text: &str, width: i32| fit_end(text, width, scale);
    let sample_right = layout.sample_x + layout.sample_width;

    // The selected sample, beside the table: its number and file in the band.
    hardware::draw_card(canvas, layout.sample_card(), Some(layout.head_h()), false, scale);
    let head_y = layout.head_text_y(layout.table_y);
    canvas.text(layout.sample_x, head_y, "SAMPLE", scale, theme::text());
    if let Some(name) = kit.samples.get(kit.selected) {
        let shown = format!("{}  {name}", kit.selected + 1);
        canvas.text(
            layout.sample_head_x,
            head_y,
            &fitted(&shown, sample_right - layout.sample_head_x),
            scale,
            theme::text(),
        );
    }

    // Its measurements, on a screen right of its controls.
    let screen = layout.facts_screen();
    hardware::draw_screen(canvas, screen, scale);
    let label_w = layout.fact_label_w();
    let value_x = layout.facts_x + label_w;
    for (line, (label, value)) in kit.facts.iter().enumerate() {
        let y = layout.fact_y(line);
        canvas.text(layout.facts_x, y, &fitted(label, label_w - 4 * scale), scale, LCD_DIM);
        canvas.text(value_x, y, &fitted_end(value, sample_right - 4 * scale - value_x), scale, LCD_TEXT);
    }

    if theme::look() == Look::Cartoon {
        cartoon::draw_portrait(canvas, kit, layout);
    }

    // The waveform, on a screen of its own: smoothed from the bottom, how it plays over it.
    hardware::draw_card(canvas, layout.wave_card(), Some(layout.head_h()), false, scale);
    let Rect { x, y, w: width, h: height } = layout.envelope_rect();
    if kit.envelope.is_empty() || width <= 0 || height <= 4 * scale {
        return;
    }
    hardware::draw_screen(canvas, Rect::new(x, y, width, height), scale);
    let t = scale.px();
    let (x, y, width, height) = (x + 2 * t, y + 2 * t, width - 4 * t, height - 4 * t);
    match theme::look() {
        Look::Flat => {
            canvas.draw_profile((x, y + height, width), height, (kit.envelope, 1.0), Direction::Up, ENVELOPE);
        }
        Look::Cartoon => cartoon::draw_waveform(canvas, kit, Rect::new(x, y, width, height), scale),
    }
    if let Some(overlay) = &kit.overlay {
        overlay.draw(canvas, (x, y, width, height), scale);
    }
}

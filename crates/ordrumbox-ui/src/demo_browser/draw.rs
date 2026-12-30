//! The demo browser drawn: the grid of tiles or the list of the style open,
//! and the summary of the one chosen.

use ordrumbox_core::song::beat_seconds;
use ordrumbox_core::steps::BEATS_PER_MEASURE;
use ordrumbox_core::wording::count_label;
use ordrumbox_logic::demo_catalog::{DemoItem, DemoStyle};

use super::layout::{DESCRIPTION_LINES, DemoLayout, TILE_COLUMNS};
use super::{DemoBrowser, sketch, tile_row_count};
use crate::canvas::{self, Canvas, fit, wrap_lines};
use crate::font;
use crate::panel::{self, scroll_thumb};
use crate::rect::Rect;
use crate::theme::{self, ACCENT, FOCUS, cartoon};

/// The panel drawn: the grid of tiles or the list of the style open, and
/// the summary of the one chosen.
pub fn draw(canvas: &mut Canvas, browser: &DemoBrowser, styles: &[DemoStyle], layout: &DemoLayout) {
    panel::draw_popup_frame(canvas, layout.panel, layout.scale);
    match browser.style.and_then(|i| styles.get(i).map(|style| (i, style))) {
        None => draw_styles(canvas, browser, styles, layout),
        Some(open) => draw_style(canvas, browser, open, layout),
    }
}

/// Every style: the grid of tiles and what the one chosen is.
fn draw_styles(canvas: &mut Canvas, browser: &DemoBrowser, styles: &[DemoStyle], layout: &DemoLayout) {
    draw_heading(canvas, "Demos", (browser.tile, styles.len()), layout);
    let hint = "Choose a style to see its songs and patterns";
    draw_line_above(canvas, hint, layout);
    let shown = styles.iter().enumerate().skip(browser.first_tile_row * TILE_COLUMNS).take(layout.shown_tile_count());
    for (slot, (index, style)) in shown.enumerate() {
        draw_tile(canvas, layout.tile_rect(slot), (index, style), index == browser.tile, layout);
    }
    draw_bar(canvas, (browser.first_tile_row, layout.tile_rows, tile_row_count(styles.len())), layout);
    if let Some(style) = styles.get(browser.tile) {
        draw_summary(canvas, (style.name(), &counts(style), &style_text(style)), layout);
    }
    draw_keys(canvas, "Arrows: choose   Enter or click: open   Esc: close", layout);
}

/// The style open, its place `index` among them: its list and what the item
/// chosen is.
fn draw_style(canvas: &mut Canvas, browser: &DemoBrowser, (index, style): (usize, &DemoStyle), layout: &DemoLayout) {
    draw_heading(canvas, style.name(), (browser.row, style.item_count()), layout);
    draw_line_above(canvas, &format!("{} all styles", font::PREVIOUS), layout);
    draw_items(canvas, browser, (index, style), layout);
    draw_bar(canvas, (browser.first_row, layout.list_rows, style.item_count()), layout);
    if let Some(item) = style.item(browser.row) {
        draw_summary(canvas, (style.item_name(item), &item_detail(style, item), style.item_description(item)), layout);
    }
    let keys = "Up/Down: choose   Enter or click: add to your library and play   Backspace: styles   Esc: close";
    draw_keys(canvas, keys, layout);
}

/// The title, and the place of the one chosen: `(index, count)`.
fn draw_heading(canvas: &mut Canvas, title: &str, (index, count): (usize, usize), layout: &DemoLayout) {
    let s = layout.scale;
    let (x, y, w) = (layout.summary.x, layout.panel.y + 10 * s, layout.summary.w);
    // Right-aligned in a width that fits the longest.
    let position = format!("{:>9}", format!("{} / {count}", (index + 1).min(count)));
    let position_w = canvas::text_width(&position, s);
    let title = fit(title, w - position_w - 8 * s, s.title());
    canvas.text(x, y, &title, s.title(), theme::on_ground(ACCENT));
    canvas.text(x + w - position_w, y, &position, s, theme::muted());
}

/// The line between the title and the area.
fn draw_line_above(canvas: &mut Canvas, text: &str, layout: &DemoLayout) {
    let line = layout.back_line();
    canvas.text(line.x, line.y, &fit(text, line.w, layout.scale), layout.scale, theme::muted());
}

/// What the keys do, at the bottom of the panel.
fn draw_keys(canvas: &mut Canvas, keys: &str, layout: &DemoLayout) {
    let s = layout.scale;
    let y = layout.panel.bottom() - 12 * s - layout.line / 2;
    canvas.text(layout.summary.x, y, &fit(keys, layout.summary.w, s), s, theme::muted());
}

/// The scroll bar: `(first, shown, total)` rows. Its place stays empty when
/// all are shown.
fn draw_bar(canvas: &mut Canvas, (first, shown, total): (usize, usize, usize), layout: &DemoLayout) {
    if total > shown {
        scroll_thumb::draw(canvas, layout.bar, layout.thumb(first, shown, total), layout.scale);
    }
}

/// How many songs and patterns `style` holds.
fn counts(style: &DemoStyle) -> String {
    let library = style.library();
    let patterns = library.patterns.len();
    match library.songs.len() {
        0 => format!("{patterns} patterns"),
        n => format!("{}, {patterns} patterns", count_label(n, "song")),
    }
}

/// What the summary says of `style`: its description, then its songs.
fn style_text(style: &DemoStyle) -> String {
    let songs: Vec<&str> = style.library().songs.iter().map(|song| song.name.as_str()).collect();
    match songs.as_slice() {
        [] => style.description().to_owned(),
        [song] => format!("{} Song: {song}.", style.description()),
        songs => format!("{} Songs: {}.", style.description(), songs.join(", ")),
    }
}

/// The tile of style `index`: its colour, its name, its songs and patterns,
/// and the notes of its first pattern.
fn draw_tile(canvas: &mut Canvas, r: Rect, (index, style): (usize, &DemoStyle), chosen: bool, layout: &DemoLayout) {
    let s = layout.scale;
    let color = theme::in_turn(index);
    if chosen {
        let ring = r.inset(-3 * s);
        panel::fill_rounded(canvas, ring, FOCUS, 7 * s);
    }
    let fill = theme::mix(theme::panel(), color, if chosen { 0.6 } else { 0.32 });
    panel::fill_rounded(canvas, r, fill, 5 * s);
    let stripe = Rect::new(r.x + 4 * s, r.y + 5 * s, 3 * s, r.h - 10 * s);
    panel::fill_rounded(canvas, stripe, color, s.px());
    let (left, room) = (r.x + 12 * s, r.w - 20 * s);
    let name_y = r.y + 7 * s;
    // A long name in the text's size rather than cut.
    let is_wide = canvas::text_width(style.name(), s.title()) > room;
    let name_scale = if is_wide { s } else { s.title() };
    canvas.text(left, name_y, &fit(style.name(), room, name_scale), name_scale, theme::text());
    let counts_y = name_y + layout.line + 2 * s;
    let counts_color = if chosen { theme::text() } else { theme::muted() };
    canvas.small_text(left, counts_y, &canvas::fit_small(&counts(style), room, s), s, counts_color);
    let top = counts_y + canvas::small_cell(s) + 4 * s;
    let notes = Rect::new(left, top, room, r.bottom() - 6 * s - top);
    if let Some(pattern) = style.library().patterns.first() {
        let ink = theme::mix(color, theme::text(), 0.45);
        sketch::draw_pattern(canvas, pattern, notes, |_| ink, s);
    }
}

/// What an item is and its length: ("song", "32 measures"), ("pattern", "8 beats"),
/// ("group", "12 patterns").
fn item_kind_and_length(style: &DemoStyle, item: DemoItem) -> (&'static str, String) {
    let library = style.library();
    match item {
        DemoItem::Song(i) => {
            let measures = library.songs.get(i).map_or(0.0, |song| song.length_measures());
            ("song", format!("{measures} measures"))
        }
        DemoItem::Pattern(i) => {
            let beats = library.patterns.get(i).map_or(0, |pattern| pattern.beat_count());
            ("pattern", format!("{beats} beats"))
        }
        DemoItem::AllPatterns => ("group", format!("{} patterns", library.patterns.len())),
    }
}

/// What the summary says an item is: `song, 56 measures, 138 BPM, 1:37`;
/// `pattern, 4 beats: techno, acid`.
fn item_detail(style: &DemoStyle, item: DemoItem) -> String {
    let (kind, length) = item_kind_and_length(style, item);
    let library = style.library();
    match item {
        DemoItem::Song(i) => library.songs.get(i).map_or_else(String::new, |song| {
            let seconds = song.length_measures() * f64::from(BEATS_PER_MEASURE) * beat_seconds(song.bpm);
            format!("{kind}, {length}, {} BPM, {}", song.bpm, minutes(seconds))
        }),
        DemoItem::Pattern(i) => match library.patterns.get(i).map(|pattern| pattern.tags.join(", ")) {
            Some(tags) if !tags.is_empty() => format!("{kind}, {length}: {tags}"),
            _ => format!("{kind}, {length}"),
        },
        DemoItem::AllPatterns => length,
    }
}

/// A duration as `minutes:seconds`.
fn minutes(seconds: f64) -> String {
    let seconds = seconds.round() as u64; // positive and finite: a song's length at its tempo
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Characters of a row's kind column ("song", or blank for a pattern).
const KIND_CHARS: usize = 6;
/// Characters of a row's tempo and length columns, right-aligned.
const TEMPO_CHARS: usize = 9;
const LENGTH_CHARS: usize = 13;
/// Characters of a row's name column when it has a sketch.
const NAME_CHARS: usize = 28;
/// The narrowest a sketch is drawn, in scale units.
const MIN_SKETCH: i32 = 60;

/// An item's tempo and length, in columns: a pattern plays at the library's
/// tempo and has none of its own.
fn item_numbers(style: &DemoStyle, item: DemoItem) -> String {
    let tempo = match item {
        DemoItem::Song(i) => style.library().songs.get(i).map(|song| format!("{} BPM", song.bpm)),
        DemoItem::Pattern(_) | DemoItem::AllPatterns => None,
    };
    let (_, length) = item_kind_and_length(style, item);
    format!("{:>TEMPO_CHARS$}{length:>LENGTH_CHARS$}", tempo.unwrap_or_default())
}

/// The list of style `index`: the rows shown.
fn draw_items(canvas: &mut Canvas, browser: &DemoBrowser, (index, style): (usize, &DemoStyle), layout: &DemoLayout) {
    let items = (browser.first_row..).map_while(|row| style.item(row).map(|item| (row, item)));
    for (slot, (row, item)) in items.take(layout.list_rows).enumerate() {
        let r = layout.row_rect(slot);
        if row == browser.row {
            panel::fill_rounded(canvas, r, theme::highlight(), 3 * layout.scale);
        }
        draw_item(canvas, r, (style, item), (theme::in_turn(index), row == browser.row), layout);
    }
}

/// The row of `item`: its kind, its name, what it plays as a sketch where
/// there is room, its tempo and its length.
fn draw_item(
    canvas: &mut Canvas,
    r: Rect,
    (style, item): (&DemoStyle, DemoItem),
    (style_color, chosen): (theme::Rgb, bool),
    layout: &DemoLayout,
) {
    let s = layout.scale;
    let color = if chosen { theme::on_accent(ACCENT) } else { theme::text() };
    let y = r.y + (r.h - font::SIZE * s) / 2;
    let left = r.x + 4 * s;
    if matches!(item, DemoItem::Song(_)) {
        let label_w = canvas::text_width("song", s);
        panel::fill_rounded(canvas, Rect::new(left, r.y + 2 * s, label_w + 4 * s, r.h - 4 * s), style_color, 3 * s);
        canvas.text(left + 2 * s, y, "song", s, cartoon::ink());
    }
    let numbers = item_numbers(style, item);
    let numbers_x = r.right() - 4 * s - canvas::text_width(&numbers, s);
    canvas.text(numbers_x, y, &numbers, s, color);
    let name_x = left + canvas::chars_width(KIND_CHARS, s);
    let sketch_x = name_x + canvas::chars_width(NAME_CHARS, s);
    let sketch_r = Rect::new(sketch_x, r.y + 2 * s, numbers_x - sketch_x, r.h - 4 * s);
    let has_sketch = sketch_r.w >= MIN_SKETCH * s;
    let name_end = if has_sketch { sketch_x } else { numbers_x };
    canvas.text(name_x, y, &fit(style.item_name(item), name_end - name_x - 4 * s, s), s, color);
    if has_sketch {
        draw_item_sketch(canvas, sketch_r, style, item, layout);
    }
}

/// What `item` plays: the clips of a song, the notes of a pattern.
fn draw_item_sketch(canvas: &mut Canvas, r: Rect, style: &DemoStyle, item: DemoItem, layout: &DemoLayout) {
    let library = style.library();
    match item {
        DemoItem::Song(i) => {
            if let Some(song) = library.songs.get(i) {
                sketch::draw_song(canvas, song, r, layout.scale);
            }
        }
        DemoItem::Pattern(i) => {
            if let Some(pattern) = library.patterns.get(i) {
                sketch::draw_pattern(
                    canvas,
                    pattern,
                    r,
                    |track| theme::TrackColor::of(&track.name).color(),
                    layout.scale,
                );
            }
        }
        DemoItem::AllPatterns => {}
    }
}

/// The summary of the one chosen: its name, what it holds or is, and its
/// description on its fixed lines, under a rule.
fn draw_summary(canvas: &mut Canvas, (name, detail, description): (&str, &str, &str), layout: &DemoLayout) {
    let s = layout.scale;
    let r = layout.summary;
    canvas.fill_rect(r.x, r.y - 6 * s, r.w, s.px(), theme::line());
    canvas.text(r.x, r.y, &fit(name, r.w, s.title()), s.title(), theme::text());
    canvas.text(r.x, r.y + layout.line, &fit(detail, r.w, s), s, theme::on_ground(ACCENT));
    let lines = description_lines(description, canvas::chars_in(r.w, s));
    for (i, line) in lines.iter().enumerate() {
        let y = r.y + (2 + i as i32) * layout.line;
        canvas.text(r.x, y, line, s, theme::muted());
    }
}

/// `text` wrapped to `chars`, cut to the summary's lines, the last ending
/// in [`font::ELLIPSIS`] when some is left out.
fn description_lines(text: &str, chars: usize) -> Vec<String> {
    let mut lines = wrap_lines(text, chars.max(1));
    if lines.len() > DESCRIPTION_LINES {
        lines.truncate(DESCRIPTION_LINES);
        if let Some(last) = lines.last_mut() {
            let kept: String = last.chars().take(chars.saturating_sub(1)).collect();
            *last = format!("{kept}{}", font::ELLIPSIS);
        }
    }
    lines
}

#[cfg(test)]
mod tests;

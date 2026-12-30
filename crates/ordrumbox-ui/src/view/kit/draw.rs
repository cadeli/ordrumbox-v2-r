//! The kit editor's drawing: the kit's card, the table of samples and the selected sample.

use super::super::ENVELOPE;
use super::{KitLayout, KitView, cartoon, kit_counts};
use crate::canvas::{Canvas, Direction, fit, fit_end, text_width};
use crate::panel::hardware::{self, LCD_DIM, LCD_TEXT};
use crate::panel::{scroll_thumb, stroke};
use crate::rect::Rect;
use crate::theme::{self, Look};
use crate::{font, mixer};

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
pub(in crate::view) fn draw_kit(canvas: &mut Canvas, kit: &KitView, layout: &KitLayout) {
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
    let screen = layout.envelope_rect();
    if kit.envelope.is_empty() || screen.w <= 0 || screen.h <= 4 * scale {
        return;
    }
    hardware::draw_screen(canvas, screen, scale);
    let wave = hardware::screen_inside(screen, scale);
    let Rect { x, y, w: width, h: height } = wave;
    match theme::look() {
        Look::Flat => {
            canvas.draw_profile((x, y + height, width), height, (kit.envelope, 1.0), Direction::Up, ENVELOPE);
        }
        Look::Cartoon => cartoon::draw_waveform(canvas, kit, wave, scale),
    }
    if let Some(overlay) = &kit.overlay {
        overlay.draw(canvas, (x, y, width, height), scale);
    }
}

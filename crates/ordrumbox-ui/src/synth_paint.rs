//! Painting the synth editor under its items, in its hardware look
//! (`panel/hardware.rs`): the metal over the whole editor, the cards with a
//! title band (a family's card has none: its strips carry their titles), and
//! the plots on their screens — the scope, the filter's response, the
//! envelope.

use ordrumbox_core::json::Object;
use ordrumbox_engine::synth_model as model;

use crate::canvas::Canvas;
use crate::panel::hardware::{self, LCD_DIM, LCD_GRID, LCD_TEXT};
use crate::panel::scroll_thumb;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::synth_card::{Card, Family, HEAD_H, PAD_Y, Plot};
use crate::synth_matrix::MatrixList;
use crate::synth_view::{Built, SynthLayout};
use crate::theme::{self, Look, Rgb};

mod cartoon;

/// Paint the metal, the cards under their items, and the plots.
pub fn draw(canvas: &mut Canvas, draft: &Object, built: &Built, layout: &SynthLayout, time: f64, bpm: f64) {
    let s = layout.scale();
    hardware::draw_metal(canvas, layout.panel());
    if theme::look() == Look::Cartoon {
        cartoon::draw_pipes(canvas, &built.cards, s);
    }
    for card in &built.cards {
        let r = card.rect;
        let head_h = has_head(card).then_some((PAD_Y + HEAD_H - 4) * s);
        let color = theme::synth_card(&card.group);
        if card.framed {
            match color {
                Some(color) => hardware::draw_colored_card(canvas, r, color, head_h, card.bypassed, s),
                None => hardware::draw_card(canvas, r, head_h, card.bypassed, s),
            }
        } else if let Some(color) =
            color.filter(|_| theme::look() == Look::Cartoon && Family::of(&card.group).is_some())
        {
            // A strip of a family: a card of its own colour on the family's.
            let strip = Rect::new(r.x - STRIP_MARGIN * s, r.y, r.w + 2 * STRIP_MARGIN * s, r.h);
            hardware::draw_colored_card(canvas, strip, color, None, card.bypassed, s);
        } else if card.bypassed {
            hardware::shade_strip(canvas, r);
        }
        if let Some((plot, rect)) = card.plot {
            hardware::draw_screen(canvas, rect, s);
            let inside = Rect::new(rect.x + 2 * s, rect.y + 2 * s, rect.w - 4 * s, rect.h - 4 * s);
            match plot {
                Plot::Scope => draw_scope(canvas, &model::scope(draft, time, bpm), inside, s),
                Plot::Envelope => draw_envelope(canvas, draft, inside, s),
                Plot::Filter => draw_filter(canvas, draft, inside, s, (time, bpm)),
            }
        }
    }
    if let Some(list) = built.matrix.filter(MatrixList::scrolls) {
        scroll_thumb::draw(canvas, list.bar(), list.thumb(), s);
    }
}

/// How far a coloured strip goes past its controls at both ends (at scale 1).
const STRIP_MARGIN: i32 = 3;

/// Whether `card` has a title band: a card of its own, not a family's.
fn has_head(card: &Card) -> bool {
    Family::from_name(&card.group).is_none()
}

/// The filter plot: from `LOWEST_HZ` across `DECADES` decades, from
/// `FLOOR_DB` up to `CEILING_DB`, its curve in `FILTER_POINTS` points.
const LOWEST_HZ: f64 = 20.0;
const DECADES: f64 = 3.0;
const FLOOR_DB: f64 = -30.0;
const CEILING_DB: f64 = 12.0;
const FILTER_POINTS: usize = 200;

/// The thickness of a plot's curve: one and a half scale units.
fn curve_thickness(s: Scale) -> i32 {
    (s * 3 / 2).max(1)
}

/// The y of the level `v`, -1 to 1 around the middle of the screen `r`.
fn level_y(r: Rect, v: f64, s: Scale) -> i32 {
    r.y + r.h / 2 - (v * f64::from(r.h / 2 - 2 * s)) as i32
}

/// The scope: the samples across, -1 to 1 around the middle.
fn draw_scope(canvas: &mut Canvas, samples: &[f64], r: Rect, s: Scale) {
    canvas.fill_rect(r.x, r.y + r.h / 2, r.w, s.px(), LCD_GRID);
    let n = samples.len().max(1);
    let points = samples.iter().enumerate().map(|(i, v)| (r.x + (i as i32 * r.w) / n as i32, level_y(r, *v, s)));
    canvas.polyline(points, curve_thickness(s), LCD_TEXT);
}

/// The envelope: attack, hold, decay, sustain, release.
fn draw_envelope(canvas: &mut Canvas, draft: &Object, r: Rect, s: Scale) {
    canvas.fill_rect(r.x, r.y + r.h / 2, r.w, s.px(), LCD_GRID);
    let plot = model::envelope(draft, "envelope");
    let point = |(t, v): (f64, f64)| (r.x + ((t / plot.total_seconds) * f64::from(r.w - 1)) as i32, level_y(r, v, s));
    let points = plot.corners.map(point);
    let above = Rect { h: r.h / 2, ..r };
    cartoon::fill_under(canvas, &points, above, "envelope");
    canvas.polyline(points.into_iter(), curve_thickness(s), LCD_TEXT);
}

/// The response of the filters (the second with the first), 20 Hz to 20 kHz across, -30 to +12 dB, and the
/// band an LFO on the frequency sweeps, at `time` and `bpm`.
fn draw_filter(canvas: &mut Canvas, draft: &Object, r: Rect, s: Scale, (time, bpm): (f64, f64)) {
    let lowest = LOWEST_HZ.log10();
    let to_x = |f: f64| r.x + (((f.log10() - lowest) / DECADES) * f64::from(r.w)) as i32;
    let to_y = |db: f64| r.bottom() - 1 - (((db - FLOOR_DB) / (CEILING_DB - FLOOR_DB)) * f64::from(r.h - 1)) as i32;
    for f in [100.0, 1000.0, 10_000.0] {
        canvas.fill_rect(to_x(f), r.y, s.px(), r.h, LCD_GRID);
    }
    for db in [0.0, -20.0] {
        canvas.fill_rect(r.x, to_y(db), r.w, s.px(), LCD_GRID);
    }
    let filter = model::filter_now(draft, time, bpm);
    let curve = |canvas: &mut Canvas, fc: f64, color: Rgb, t: i32| {
        let response = model::filters_response(draft, &filter, fc, (time, bpm), FILTER_POINTS);
        let x_of = |i: usize| r.x + (i as i32 * (r.w - 1)) / FILTER_POINTS as i32;
        let points: Vec<_> = response.iter().enumerate().map(|(i, db)| (x_of(i), to_y(*db))).collect();
        if fc == filter.cutoff {
            cartoon::fill_under(canvas, &points, r, "filter");
        }
        canvas.polyline(points.into_iter(), t, color);
    };
    if let Some((low, high)) = filter.band {
        curve(canvas, low, LCD_DIM, s.px());
        curve(canvas, high, LCD_DIM, s.px());
    }
    curve(canvas, filter.cutoff, LCD_TEXT, curve_thickness(s));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth_view::build;

    #[test]
    fn draws_at_any_size() {
        let mut d = model::defaults();
        model::hydrate(&mut d);
        for (w, h) in [(1, 1), (40, 30), (740, 680)] {
            let mut pixels = vec![0; w * h];
            let mut canvas = Canvas::new(&mut pixels, w, h);
            let layout = SynthLayout::new(w as i32, h as i32, Scale::ONE, 0);
            let built = build(&d, (&[], ""), &layout, (0, &[]), &|_| None);
            draw(&mut canvas, &d, &built, &layout, 0.3, 120.0);
        }
    }
}

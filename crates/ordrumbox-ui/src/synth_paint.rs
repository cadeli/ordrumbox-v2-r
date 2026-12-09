//! Painting the synth editor under its items, in its hardware look
//! (`panel/hardware.rs`): the metal over the whole editor, the cards with a
//! title band (a family's card has none: its strips carry their titles), and
//! the plots on their screens — the scope, the filter's response, the
//! envelope.

use ordrumbox_core::json::Object;
use ordrumbox_engine::synth_model as model;

use crate::canvas::{Canvas, Rgb};
use crate::panel::Rect;
use crate::panel::hardware::{self, LCD_DIM, LCD_GRID, LCD_TEXT};
use crate::scale::Scale;
use crate::scroll_thumb;
use crate::synth_family::Family;
use crate::synth_matrix::MatrixList;
use crate::synth_view::{Built, Card, HEAD_H, PAD_Y, Plot, SynthLayout};

/// Paint the metal, the cards under their items, and the plots.
pub fn draw(canvas: &mut Canvas, draft: &Object, built: &Built, layout: &SynthLayout, time: f64, bpm: f64) {
    let s = layout.scale();
    hardware::draw_metal(canvas, layout.panel());
    for card in &built.cards {
        let r = card.rect;
        if card.framed {
            hardware::draw_card(canvas, r, has_head(card).then_some((PAD_Y + HEAD_H - 4) * s), card.bypassed, s);
        } else if card.bypassed {
            hardware::shade_strip(canvas, r);
        }
        if let Some((plot, rect)) = card.plot {
            hardware::draw_screen(canvas, rect, s);
            let inside = Rect::new(rect.x + 2 * s, rect.y + 2 * s, rect.w - 4 * s, rect.h - 4 * s);
            match plot {
                Plot::Scope => draw_scope(canvas, &model::scope(draft, time, bpm), inside, s),
                Plot::Envelope => draw_envelope(canvas, draft, "envelope", inside, s),
                Plot::Filter => draw_filter(canvas, draft, inside, s, (time, bpm)),
            }
        }
    }
    if let Some(list) = built.matrix.filter(MatrixList::scrolls) {
        scroll_thumb::draw(canvas, list.bar, list.thumb(), s);
    }
}

/// Whether `card` has a title band: a card of its own, not a family's.
fn has_head(card: &Card) -> bool {
    !Family::ALL.iter().any(|family| family.name() == card.group)
}

/// The scope: the samples across, -1 to 1 around the middle.
fn draw_scope(canvas: &mut Canvas, samples: &[f64], r: Rect, s: Scale) {
    let mid = r.y + r.h / 2;
    canvas.fill_rect(r.x, mid, r.w, s.px(), LCD_GRID);
    let n = samples.len().max(1);
    let points = samples
        .iter()
        .enumerate()
        .map(|(i, v)| (r.x + (i as i32 * r.w) / n as i32, mid - (v * f64::from(r.h / 2 - 2 * s)) as i32));
    canvas.polyline(points, (s * 3 / 2).max(1), LCD_TEXT);
}

/// The envelope: attack, decay, sustain, release.
fn draw_envelope(canvas: &mut Canvas, draft: &Object, group: &str, r: Rect, s: Scale) {
    let mid = r.y + r.h / 2;
    canvas.fill_rect(r.x, mid, r.w, s.px(), LCD_GRID);
    let (points, total) = model::envelope(draft, group);
    let point = |(t, v): (f64, f64)| {
        (r.x + ((t / total) * f64::from(r.w - 1)) as i32, mid - (v * f64::from(r.h / 2 - 2 * s)) as i32)
    };
    canvas.polyline(points.into_iter().map(point), (s * 3 / 2).max(1), LCD_TEXT);
}

/// The response of the filters (the second with the first), 20 Hz to 20 kHz across, -30 to +12 dB, and the
/// band an LFO on the frequency sweeps, at `time` and `bpm`.
fn draw_filter(canvas: &mut Canvas, draft: &Object, r: Rect, s: Scale, (time, bpm): (f64, f64)) {
    let to_x = |f: f64| r.x + (((f.log10() - 20f64.log10()) / 3.0) * f64::from(r.w)) as i32;
    let to_y = |db: f64| r.y + r.h - 1 - (((db + 30.0) / 42.0) * f64::from(r.h - 1)) as i32;
    for f in [100.0, 1000.0, 10_000.0] {
        canvas.fill_rect(to_x(f), r.y, s.px(), r.h, LCD_GRID);
    }
    for db in [0.0, -20.0] {
        canvas.fill_rect(r.x, to_y(db), r.w, s.px(), LCD_GRID);
    }
    const N: usize = 200;
    let (kind, fc, q, slope, band) = model::filter_now(draft, time, bpm);
    let curve = |canvas: &mut Canvas, fc: f64, color: Rgb, t: i32| {
        let response = model::filters_response(draft, (&kind, q, slope), fc, (time, bpm), N);
        canvas.polyline(
            response.iter().enumerate().map(|(i, db)| (r.x + (i as i32 * (r.w - 1)) / N as i32, to_y(*db))),
            t,
            color,
        );
    };
    if let Some((low, high)) = band {
        curve(canvas, low, LCD_DIM, s.px());
        curve(canvas, high, LCD_DIM, s.px());
    }
    curve(canvas, fc, LCD_TEXT, (s * 3 / 2).max(1));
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

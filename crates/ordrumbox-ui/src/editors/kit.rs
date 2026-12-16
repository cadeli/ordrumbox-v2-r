//! The kit editor's controls as panel items, and the playback controls of a
//! sample it shares with the track editor.

use super::tables::{KIT_KNOBS, SHAPE_KNOBS, SHAPE_SLOTS, SHAPE_SWITCHES};
use super::{KitControls, Shape};
use crate::control::{Format, Spec};
use crate::panel::{Id, Item, Kind, Rect};
use crate::scale::Scale;
use ordrumbox_engine::kit::DEFAULT_ATTACK_MS;
use ordrumbox_engine::kit::edit::SampleField;
use ordrumbox_engine::kit::edit::{ATTACK_RANGE, HOLD_RANGE};

use super::layout::*;

/// Knobs in a row of the kit editor.
const KIT_KNOB_SLOTS: usize = 5;

/// The kit editor's selects and knobs at `area`.
pub fn kit_controls(view: &KitControls, area: Rect, scale: Scale) -> Vec<Item> {
    let s = scale;
    let mut rows = Rows { x: area.x, w: area.w, y: area.y, scale: s, items: Vec::new() };
    let r = rows.row();
    rows.label(r, "Move to:", None, false);
    rows.items.push(Item::new(Some(Id::KitKit), rows.field(r, 160 * s), view.kits.kind()));
    rows.y += 4 * s;
    let knobs = KIT_KNOBS
        .iter()
        .filter_map(|(field, p, unit, default)| {
            let value = match field {
                SampleField::Gain => view.gain,
                SampleField::Transpose => view.transpose,
                SampleField::Decay => view.decay,
                // Shape knobs and switches: `shape_knobs`, `shape_switches`.
                SampleField::Start
                | SampleField::End
                | SampleField::LoopStart
                | SampleField::LoopEnd
                | SampleField::Attack
                | SampleField::Hold
                | SampleField::Reverse
                | SampleField::Loop
                | SampleField::Gate => return None,
            };
            let mut spec = value_spec(p, *default, true);
            if *field == SampleField::Decay {
                spec = spec.log();
            }
            Some((Id::KitKnob(*field), Kind::labelled_value(spec, value, p.label, p.format.value(value, unit), false)))
        })
        .chain(shape_knobs(&view.shape, Id::KitKnob))
        .collect();
    // The kit editor is wider than the track editor: its knobs go five a row.
    knob_rows(&mut rows, knobs, KIT_KNOB_SLOTS);
    shape_switches(&mut rows, &view.shape, Id::KitToggle);
    rows.items
}

/// The id of a playback control, by its field.
pub(super) type IdOf = fn(SampleField) -> Id;

/// A knob of the knob bars: its id and its [`Kind::Value`].
type Knob = (Id, Kind);

/// The playback knobs of a sample (start, end, attack, hold, the loop's
/// points), whose ids `knob_id` gives.
fn shape_knobs(shape: &Shape, knob_id: IdOf) -> Vec<Knob> {
    // The length of the sample is the range of the start, the end and the
    // loop's points; without one (a synth track) the knobs keep their place, at nothing.
    let length = shape.duration_ms.max(1.0);
    SHAPE_KNOBS
        .iter()
        .filter_map(|&(field, label, step)| {
            let (value, spec) = match field {
                SampleField::Start => (shape.start_ms, Spec::knob(0.0, length, step, 0.0)),
                SampleField::End => (shape.end_ms, Spec::knob(0.0, length, step, length)),
                SampleField::LoopStart => (shape.loop_start_ms, Spec::knob(0.0, length, step, 0.0)),
                SampleField::LoopEnd => (shape.loop_end_ms, Spec::knob(0.0, length, step, length)),
                SampleField::Attack => (shape.attack_ms, Spec::knob(0.0, ATTACK_RANGE.1, step, DEFAULT_ATTACK_MS)),
                SampleField::Hold => (shape.hold_ms, Spec::knob(0.0, HOLD_RANGE.1, step, 0.0)),
                // The kit's knobs and the switches: `kit_controls`, `shape_switches`.
                SampleField::Gain
                | SampleField::Transpose
                | SampleField::Decay
                | SampleField::Reverse
                | SampleField::Loop
                | SampleField::Gate => return None,
            };
            Some((knob_id(field), Kind::labelled_value(spec, value, label, Format::Millis.value(value, ""), false)))
        })
        .collect()
}

/// `knobs` in rows of `slots`.
fn knob_rows(rows: &mut Rows, knobs: Vec<Knob>, slots: usize) {
    let mut knobs = knobs.into_iter().peekable();
    while knobs.peek().is_some() {
        rows.knob_bar(knobs.by_ref().take(slots).collect(), slots as i32);
    }
}

/// The playback controls of a sample (start, end, attack, hold, the loop's
/// points, and the reverse, loop and gate switches), whose ids the editor
/// gives: the kit editor's and the track editor's act on the same settings,
/// each on its sample.
pub(super) fn shape_controls(rows: &mut Rows, shape: &Shape, (knob_id, toggle_id): (IdOf, IdOf)) {
    knob_rows(rows, shape_knobs(shape, knob_id), SHAPE_SLOTS);
    shape_switches(rows, shape, toggle_id);
}

/// The reverse, loop and gate switches of a sample, one a row.
fn shape_switches(rows: &mut Rows, shape: &Shape, toggle_id: IdOf) {
    let s = rows.scale;
    for (field, label) in SHAPE_SWITCHES {
        let Some(on) = shape.switches.get(field) else { continue };
        let r = rows.row();
        rows.label(r, label, None, false);
        let switch = rows.field(r, 36 * s);
        rows.items.push(Item::new(Some(toggle_id(field)), switch, Kind::Toggle { on }));
    }
}

//! The track editor's tabs (FX, sound, LFO, loop) as rows; the generation
//! tab is `generation_tab.rs`.

use ordrumbox_core::lfo;
use ordrumbox_core::pattern_engine::track_loop_steps;
use ordrumbox_core::{DelayType, Track, num};
use ordrumbox_engine::strip_settings::delay_beats_used;

use super::front_panel::front_panel;
use super::kit::shape_controls;
use super::layout::{LED_W, Rows, default_of, grey_out, knob_row_h, row_h, value_spec};
use super::tables::{
    FX_DEFS, FX_KNOBS, FxDef, LFO_TARGETS, LOOP_PROPS, LfoTarget, Prop, fx_label, lfo_unit, switch_label,
    track_select_options,
};
use super::values::{EditorState, fx_on, has_lfo, lfo_wave_choice, moved_value, number, select_choice, text_of};
use super::{Choice, TrackView};
use crate::control::{Format, Spec, Style};
use crate::font;
use crate::panel::{Id, Item, Kind, LfoParam, Rect, label_width};
use crate::scale::Scale;
use crate::theme;

/// Slots of an effect strip's knob rows: the most controls a row has.
pub(super) const FX_SLOTS: i32 = 4;

/// Height of a strip cartridge's lines, its name's and its type's (at scale 1).
const CARTRIDGE_LINE_H: i32 = 14;

/// Pixels between two effect strips (at scale 1).
pub(super) const FX_STRIP_GAP: i32 = 4;

/// How far a strip's cartridge reaches out of the column (at scale 1).
const STRIP_FRAME_PAD: i32 = 3;

/// Width of the Sound tab's File... button (at scale 1): its label and a margin.
pub(super) const LOAD_W: i32 = 48;

/// The synth cartridge's margin around its row (at scale 1).
const CARTRIDGE_PAD: i32 = 4;

/// Slots of an LFO strip's knob row: frequency, min, max, phase.
pub(super) const LFO_SLOTS: i32 = 4;

/// An LFO's rate knob, in cycles per measure (4 beats), and its phase knob.
const LFO_FREQ: Spec = Spec::knob(0.1, 2.0, 0.1, 1.0);
const LFO_PHASE: Spec = Spec::knob(0.0, 1.0, 0.01, 0.0).percent();

/// The FX tab: the effects one under the other, each a cartridge of its
/// own, as in the LFO tab: its LED, its name and its type in the label
/// column, then its knobs and its choices.
pub(super) fn fx_tab(rows: &mut Rows, view: &TrackView, state: &EditorState) {
    for (i, fx) in (0..).zip(&FX_DEFS) {
        fx_strip(rows, view, state, i, fx);
    }
}

/// The y under the strip of effect `fx` started at `top`: its rows of knobs
/// and the gap to the next strip.
pub(super) fn fx_strip_bottom(top: i32, fx: &FxDef, scale: Scale) -> i32 {
    top + knob_rows(fx) * knob_row_h(scale) + FX_STRIP_GAP * scale
}

/// The rows of knobs of effect `fx`.
fn knob_rows(fx: &FxDef) -> i32 {
    i32::try_from(fx.controls.len()).unwrap_or(i32::MAX)
}

/// The strip of effect `fx` (number `i`): its LED, name and type, then its knobs.
pub(super) fn fx_strip(rows: &mut Rows, view: &TrackView, state: &EditorState, i: u8, fx: &FxDef) {
    let s = rows.scale;
    let on = fx_on(view.track, fx);
    let bottom = fx_strip_bottom(rows.y, fx, s);
    // Under its name: its type on a screen.
    let line = strip_cartridge(rows, (Id::FxPower(i), on), fx.label, knob_rows(fx));
    if let Some(key) = fx.type_key() {
        let screen = (Id::TrackSelect(key), fx_choice(view, state, key).screen(on));
        rows.screen_arrows(line, screen, |step| Id::TrackSelectStep(key, step));
    }
    rows.right_of_labels(|rows| {
        for &row in fx.controls {
            fx_knob_row(rows, view, state, fx, row);
            rows.y += knob_row_h(s);
        }
    });
    rows.y = bottom;
}

/// One row of an effect strip's controls, at the current y: the knobs first,
/// then the choices, so every strip reads the same way.
fn fx_knob_row(rows: &mut Rows, view: &TrackView, state: &EditorState, fx: &FxDef, row: &[&'static str]) {
    let track = view.track;
    let type_key = fx.type_key();
    let knobs = row.iter().filter_map(|&key| FX_KNOBS.iter().find(|p| p.key == key));
    let choices = row.iter().filter(|&&key| Some(key) != type_key && !FX_KNOBS.iter().any(|p| p.key == key));
    let mut slot = 0;
    for p in knobs {
        let rect = rows.slot(slot, FX_SLOTS);
        slot += 1;
        // A slap is one echo: no feedback to set, its knob kept greyed out.
        if p.key == "delayFeedback" && track.delay_type == DelayType::Slap {
            rows.slot_choice(
                rect,
                p.label,
                Some(p.key),
                None,
                Kind::Disabled { label: "one echo".into(), style: Style::Knob },
            );
            continue;
        }
        let value = moved_value(&view.lfo, p.key).unwrap_or_else(|| number(track, p.key));
        let mut spec = value_spec(p, default_of(p.key, p.min), true);
        // Ranges over decades: a logarithmic knob.
        if matches!(p.format, Format::Freq | Format::FineMillis) {
            spec = spec.log_full_travel();
        }
        let text = p.format.value(value, "");
        let kind = Kind::labelled_value(spec, value, p.label, text, has_lfo(track, p.key));
        rows.items.push(Item::new(Some(Id::Fx(p.key)), rect, kind));
    }
    for &key in choices {
        let rect = rows.slot(slot, FX_SLOTS);
        slot += 1;
        let kind = match key {
            "sidechainSource" => view.sidechains.kind(),
            "filterSlope" => fx_choice(view, state, key).two_state(),
            _ => fx_choice(view, state, key).kind(),
        };
        rows.slot_choice(rect, fx_label(key), Some(key), Some(Id::TrackSelect(key)), kind);
    }
}

/// The choice of the effect setting `key` (a select of fixed options).
fn fx_choice(view: &TrackView, state: &EditorState, key: &str) -> Choice {
    let track = view.track;
    let mut choice = select_choice(track, key, state);
    if key == "delayBeats" {
        // Too long a delay plays at fewer beats: shown on the choice.
        let used = delay_beats_used(track.delay_beats, view.bpm);
        if used != track.delay_beats
            && let Some(label) = choice.labels.get_mut(choice.selected)
        {
            *label = format!("{label} ({} used)", num::text(used));
        }
    }
    choice
}

/// A strip's cartridge (an effect's, an LFO's): its frame round the strip's
/// `knob_rows` rows, in the gap between two strips, its LED (`led`, lit when `on`) and its name
/// in the label column. Returns the line under the name, where the strip
/// shows its type.
fn strip_cartridge(rows: &mut Rows, (led, on): (Id, bool), name: &str, knob_rows: i32) -> Rect {
    let s = rows.scale;
    let pad = STRIP_FRAME_PAD * s;
    let frame = Rect::new(rows.x - pad, rows.y - s.px(), rows.w + 2 * pad, knob_rows * knob_row_h(s) + 2 * s);
    let head = Rect::new(rows.x, rows.y + 2 * s, label_width(s) - 4 * s, CARTRIDGE_LINE_H * s);
    rows.cartridge_head(frame, head, (led, on), name);
    Rect::new(head.x, head.bottom() + 4 * s, head.w, head.h)
}

/// The sound tab: the voice's switches, then the sample's or the synth's controls.
pub(super) fn sound_tab(rows: &mut Rows, view: &TrackView) {
    let s = rows.scale;
    let track = view.track;
    rows.group("VOICE", |rows| {
        for (key, on) in [("mono", track.mono), ("legato", track.legato)] {
            let r = rows.row();
            rows.label(r, switch_label(key).unwrap_or(key), None, false);
            let field = rows.field(r, 36 * s);
            rows.items.push(Item::new(Some(Id::Toggle(key)), field, Kind::Toggle { on }));
        }
        choke_select(rows, track);
    });
    rows.group("SAMPLE", |rows| sample_group(rows, view));
    synth_cartridge(rows, view);
    front_panel(rows, view);
}

/// The Sound tab's sample card: its shape, Auto sample, the instrument and the sample.
fn sample_group(rows: &mut Rows, view: &TrackView) {
    let s = rows.scale;
    let track = view.track;
    let first = rows.items.len();
    shape_controls(rows, &view.shape, (Id::SampleKnob, Id::SampleToggle));
    // A synth track plays no sample to shape.
    if track.use_synth {
        grey_out(&mut rows.items[first..]);
    }
    let r = rows.row();
    rows.items.push(Item::new(
        Some(Id::AutoAssign),
        Rect::new(r.x, r.y, LED_W * s, r.h),
        Kind::Led { on: track.auto_assign },
    ));
    rows.items.push(Item::text(r.x + (LED_W + 2) * s, r.text_top(s), "auto sample", theme::text(), s));
    let r = rows.row();
    rows.label(r, "Instrument", None, false);
    rows.items.push(Item::new(Some(Id::Instrument), rows.field(r, r.w), view.instruments.kind()));
    // The sample's choice, then the button that loads one from a file.
    let r = rows.row();
    rows.label(r, "Sample", None, false);
    let field = rows.field(r, r.w);
    let load = Rect::new(field.right() - LOAD_W * s, field.y, LOAD_W * s, field.h);
    let choice_field = Rect::new(field.x, field.y, field.w - (LOAD_W + 4) * s, field.h);
    rows.items.push(Item::new(Some(Id::Sample), choice_field, view.samples.kind()));
    let button = Kind::Button { label: format!("File{}", font::ELLIPSIS), on: false };
    let mut button = Item::new(Some(Id::LoadSample), load, button);
    // A file replaces the sample the track plays; the lists above stay: a pick there leaves the synth.
    if track.use_synth {
        grey_out([&mut button]);
    }
    rows.items.push(button);
}

/// The Sound tab's choke group: off, or the group whose tracks cut each other.
fn choke_select(rows: &mut Rows, track: &Track) {
    let key = "chokeGroup";
    let (values, labels) = track_select_options(key);
    let choice = Choice::labelled(values, labels, &text_of(track, key));
    rows.select_row("Choke", (None, false), (key, 72, choice.kind()));
}

/// The Sound tab's synth, a cartridge of its own: its LED (on: the track
/// plays the synth instead of its sample), its name, then the preset on a
/// one-line screen between the arrows that step through the presets.
fn synth_cartridge(rows: &mut Rows, view: &TrackView) {
    let s = rows.scale;
    let pad = CARTRIDGE_PAD * s;
    let frame = Rect::new(rows.x, rows.y, rows.w, row_h(s) + 2 * pad);
    let r = Rect::new(frame.x + pad, frame.y + pad, frame.w - 2 * pad, row_h(s));
    let on = view.track.use_synth;
    rows.cartridge_head(frame, r, (Id::SynthOn, on), "SYNTH");
    // The screen and its arrows line up with the fields of the rows above.
    let x = frame.x + label_width(s);
    let line = Rect::new(x, r.y + s.px(), r.right() - x, r.h - 2 * s);
    rows.screen_arrows(line, (Id::Synth, view.synths.screen(on)), Id::SynthStep);
    rows.y = frame.bottom() + 2 * s;
}

/// The LFO tab: the five targets one under the other, each a cartridge of
/// its own, as in the FX tab: its LED and its name, its wave on a screen
/// under them, then its knobs.
pub(super) fn lfo_tab(rows: &mut Rows, view: &TrackView) {
    for (i, target) in (0..).zip(&LFO_TARGETS) {
        lfo_strip(rows, view.track, i, target);
    }
}

/// The strip of the LFO of `target` (number `i`): its switch, wave and knobs.
pub(super) fn lfo_strip(rows: &mut Rows, track: &Track, i: u8, target: &LfoTarget) {
    let s = rows.scale;
    let lfo = track.field(target.lfo_key).and_then(|v| v.as_object().cloned());
    // Off: the target's own defaults; on: what the LFO plays.
    let get = |key: &str, fallback: f64| lfo.as_ref().map_or(fallback, |o| lfo::setting(o, key));
    let on = lfo.is_some();
    let line = strip_cartridge(rows, (Id::LfoPower(i), on), target.prop.label, 1);
    let choice = lfo_wave_choice(track, target);
    rows.screen_arrows(line, (Id::LfoType(i), choice.screen(on)), |step| Id::LfoTypeStep(i, step));

    // The knobs right of the label column; min and max: the target's range,
    // its own end the default of each.
    let range = |default: f64| {
        let spec = value_spec(&target.prop, default, true);
        if target.prop.format == Format::Freq { spec.log_full_travel() } else { spec }
    };
    let knobs = [
        (LfoParam::Freq, LFO_FREQ, Format::TwoDecimals, get("freq", 1.0)),
        (LfoParam::Min, range(target.prop.min), target.prop.format, get("min", target.prop.min)),
        (LfoParam::Max, range(target.prop.max), target.prop.format, get("max", target.prop.max)),
        (LfoParam::Phase, LFO_PHASE, Format::Percent, get("phase", 0.0)),
    ];
    rows.right_of_labels(|rows| {
        for (slot, (param, spec, format, value)) in (0..).zip(knobs) {
            let text = format.value(value, lfo_unit(i, param));
            let kind = Kind::labelled_value(spec, value, param.label(), text, false);
            rows.items.push(Item::new(Some(Id::Lfo(i, param)), rows.slot(slot, LFO_SLOTS), kind));
        }
    });
    rows.y += knob_row_h(s) + FX_STRIP_GAP * s;
}

/// The loop tab of the track of `view`, its groove amount at the value its
/// `lfo` gives it (a song lane's, while it plays) when it gives one, else the
/// amount of the groove it plays (its own, or its pattern's).
pub(super) fn loop_tab(rows: &mut Rows, view: &TrackView<'_>, state: &EditorState) {
    let (timing, groove) = LOOP_PROPS.split_at(2);
    for (title, props) in [("TIMING", timing), ("GROOVE", groove)] {
        rows.group(title, |rows| loop_rows(rows, view, props, state));
    }
}

/// The rows of the loop tab's props `props`.
fn loop_rows(rows: &mut Rows, view: &TrackView<'_>, props: &[Prop], state: &EditorState) {
    let (track, moved) = (view.track, view.lfo.as_slice());
    let amount = if track.groove.is_some() { track.groove_amount } else { view.pattern_groove_amount };
    let steps_per_beat = track.steps_per_beat();
    let max_steps = f64::from(track.whole_loop_steps());
    for p in props {
        let default = default_of(p.key, p.min);
        let (value, spec, format) = match p.key {
            "stepsPerBeat" => (f64::from(steps_per_beat), value_spec(p, default, false), p.format),
            // The loop length ends at the track's length, which is a new track's loop.
            "loopLength" => (
                (track_loop_steps(track) as f64).min(max_steps),
                value_spec(&Prop { max: max_steps, ..*p }, max_steps, false),
                p.format,
            ),
            key => (moved_value(moved, key).unwrap_or(amount), value_spec(p, default, false), p.format),
        };
        if p.key == "grooveAmount" {
            groove_select(rows, track, state);
        }
        let is_moved = moved_value(moved, p.key).is_some();
        rows.slider(Id::Loop(p.key), Kind::labelled_value(spec, value, p.label, format.value(value, ""), is_moved));
    }
}

/// The loop tab's groove: the pattern's, or a preset of its table (`Custom`
/// for one of the file's own).
fn groove_select(rows: &mut Rows, track: &Track, state: &EditorState) {
    let key = "groove";
    let choice = select_choice(track, key, state);
    rows.select_row(
        switch_label(key).unwrap_or(key),
        (Some(key), state.selected_prop == Some(key)),
        (key, 120, choice.kind()),
    );
}

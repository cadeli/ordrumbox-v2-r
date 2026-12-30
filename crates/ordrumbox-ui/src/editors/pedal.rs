//! The effects of the FX tab as pedals (`pedal_view.rs`): the same settings,
//! in columns under each other, and the speaker's volume and pan.

use super::TrackView;
use super::layout::{Rows, knob_bar_control, knob_row_h};
use super::tables::{FxDef, KNOB_BAR, is_fx_knob};
use super::tabs::{fx_choice, fx_knob_row};
use super::values::{EditorState, fx_on};
use crate::panel::{Id, Item, Kind};
use crate::rect::Rect;
use crate::scale::Scale;

/// The narrowest column of knobs (at scale 1).
const COLUMN_W: i32 = 48;

/// The controls of the speaker: the track's settings, left to right.
const SPEAKER_KEYS: [&str; 2] = ["volume", "pan"];

/// The controls of effect `fx` (number `i`) on its pedal, in the places
/// of its knobs, its screen and its footswitch: its knobs, then its choices, its
/// type on its screen and its footswitch.
pub fn pedal_controls(
    view: &TrackView,
    state: &EditorState,
    (i, fx): (u8, &FxDef),
    [knobs, screen, switch]: [Rect; 3],
    scale: Scale,
) -> Vec<Item> {
    let mut rows = Rows { x: knobs.x, w: knobs.w, y: knobs.y, scale, items: Vec::new() };
    let settings = fx.controls.iter().copied().flatten().copied().filter(|&key| Some(key) != fx.type_key());
    let (mut keys, choices): (Vec<_>, Vec<_>) = settings.partition(|&key| is_fx_knob(key));
    keys.extend(choices);
    let columns = usize::try_from(knobs.w / (COLUMN_W * scale)).unwrap_or(1).max(1);
    for row in keys.chunks(columns) {
        // A row that is not full is spread across the pedal.
        fx_knob_row(&mut rows, view, state, (fx, row), i32::try_from(row.len()).unwrap_or(1));
        rows.y += knob_row_h(scale) + 2 * scale;
    }
    if let Some(key) = fx.type_key() {
        let choice = (Id::TrackSelect(key), fx_choice(view, state, key).screen(fx_on(view.track, fx)));
        rows.screen_arrows(screen, choice, |step| Id::TrackSelectStep(key, step));
    }
    rows.items.push(Item::new(Some(Id::FxPower(i)), switch, Kind::Drawn));
    rows.items
}

/// The knobs of the speaker in `places`, in the order of [`SPEAKER_KEYS`].
pub fn speaker_controls(view: &TrackView, places: [Rect; 2]) -> impl Iterator<Item = Item> {
    SPEAKER_KEYS.into_iter().zip(places).filter_map(|(key, rect)| {
        let knob = KNOB_BAR.iter().find(|(prop, _)| prop.key == key)?;
        let (id, kind) = knob_bar_control(view, knob);
        Some(Item::new(Some(id), rect, kind))
    })
}

//! The track editor's Chords tab: the wheel of the chords that fit the
//! pattern's key, how they are made, and the button that adds one.

use ordrumbox_logic::chord_wheel::{CHORD_SIZES, DEGREE_COUNT, WheelChord};

use super::Choice;
use super::layout::{Rows, share};
use crate::chord_view::{CHORD_OCTAVES, ChordLength, ChordSettings};
use crate::control::Spec;
use crate::panel::{ChordControl, Id, Item, Kind};
use crate::rect::Rect;
use crate::theme;

/// The height of the wheel (at scale 1).
const WHEEL_H: i32 = 250;
/// The gap under the wheel, and between two buttons (at scale 1).
const WHEEL_GAP: i32 = 6;
const BUTTON_GAP: i32 = 2;
/// The width of the controls beside their labels (at scale 1).
const FIELD_W: i32 = 120;

/// What the tab shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ChordsView {
    /// `C minor`: the pattern's key.
    pub key: String,
    pub chords: [WheelChord; DEGREE_COUNT],
    /// Where the button adds the chord: `beat 1.1`.
    pub place: String,
}

/// The tab's rows, as `settings` say.
pub(super) fn chord_tab(rows: &mut Rows, view: &ChordsView, settings: &ChordSettings) {
    let s = rows.scale;
    rows.text(&format!("Chords that fit {}", view.key), theme::text());
    rows.text("click: hear it   drag: put it down", theme::muted());
    let wheel = Rect::new(rows.x, rows.y, rows.w, WHEEL_H * s);
    rows.items.push(Item::new(Some(Id::Chord(ChordControl::Wheel)), wheel, Kind::Drawn));
    rows.y += (WHEEL_H + WHEEL_GAP) * s;

    let row = rows.row();
    rows.label(row, "Notes", None, false);
    let field = rows.field(row, FIELD_W * s);
    for (i, count) in (0..).zip(CHORD_SIZES) {
        let (x, w) = share((field.x, field.w), i, CHORD_SIZES.len() as i32);
        let kind = Kind::Button { label: count.to_string(), on: settings.note_count == count };
        let rect = Rect::new(x, field.y, w - BUTTON_GAP * s, field.h);
        rows.items.push(Item::new(Some(Id::Chord(ChordControl::NoteCount(count))), rect, kind));
    }
    let length = Choice::select(
        ChordLength::ALL.iter().map(|length| length.label().to_owned()).collect(),
        settings.length.label(),
    );
    let row = rows.row();
    rows.label(row, "Length", None, false);
    let field = rows.field(row, FIELD_W * s);
    rows.items.push(Item::new(Some(Id::Chord(ChordControl::Length)), field, length.kind()));

    let (lowest, highest) = CHORD_OCTAVES;
    let spec = Spec::stepper(f64::from(lowest), f64::from(highest), 1.0, 0.0);
    let octave =
        Kind::labelled_value(spec, f64::from(settings.octave), "Octave", format!("{:+}", settings.octave), false);
    rows.slider(Id::Chord(ChordControl::Octave), octave);

    let add = rows.row();
    let name = view.chords.get(settings.chosen).map_or("", |chord| chord.name.as_str());
    let kind = Kind::Button { label: format!("ADD {name} at {}", view.place), on: false };
    rows.items.push(Item::new(Some(Id::Chord(ChordControl::Add)), add, kind));
}

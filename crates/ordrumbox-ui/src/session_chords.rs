//! The session's side of the Chords tab (`chord_view.rs`): the chords of the
//! pattern's key. One is heard when it is clicked, put down where it is
//! dragged (on the grid, Orbit or the piano roll), or added at the cursor,
//! which goes on to where the chord ends.

use std::time::Instant;

use ordrumbox_core::midi_keys::{key_name, pitch_class_name};
use ordrumbox_core::scales::OCTAVE;
use ordrumbox_core::steps::absolute_step;
use ordrumbox_core::wording::count_label;
use ordrumbox_core::{Note, Track};
use ordrumbox_logic::block::StepAt;
use ordrumbox_logic::chord_wheel::{DEGREE_COUNT, WheelChord, wheel_chords};
use ordrumbox_logic::composition::Voicing;
use ordrumbox_logic::editor::put_chord;

use super::Session;
use super::session_chrome::GridHold;
use super::session_drag_preview::DragPreview;
use super::session_generate_card::{key_offset, scale_name, short_scale};
use super::session_labels::beat_label;
use super::session_panel::PanelKey;
use crate::canvas::Canvas;
use crate::chord_view::{self, CHORD_OCTAVES, ChordLength, ChordWheel, WheelView, octave_near, voicing};
use crate::editors::ChordsView;
use crate::face_record::jump_height;
use crate::gesture::is_drag_start;
use crate::panel::{self, ChordControl, EditorTab, Id, Item};
use crate::piano_roll::{RollSpot, row_midi};
use crate::rect::Rect;
use crate::render_caches::RenderCaches;
use crate::scale::Scale;
use crate::view::Spot;

/// The wheel's place among the panel's items.
const WHEEL: Id = Id::Chord(ChordControl::Wheel);

/// A slice of the wheel pressed, which a drag puts down.
#[derive(Debug, Clone, Copy)]
pub(super) struct ChordDrag {
    slice: usize,
    press: (i32, i32),
    /// The pointer left the press: no click.
    is_started: bool,
    /// Where the chord would go.
    drop: Option<ChordDrop>,
}

/// The step a chord goes to, and the octave it is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChordDrop {
    at: StepAt,
    octave: i32,
}

/// What the mouse and the ear are on.
#[derive(Debug, Default)]
pub(super) struct WheelState {
    /// The slice under the mouse.
    hovered: Option<usize>,
    /// When a chord was heard last.
    heard: Option<Instant>,
}

impl Session {
    /// The chords of the key of the pattern shown.
    fn wheel_chords(&self) -> Option<[WheelChord; DEGREE_COUNT]> {
        let pattern = self.pattern()?;
        let steps = self.generators.scales.steps_or_major(Some(&scale_name(pattern)));
        Some(wheel_chords(key_offset(pattern), steps, self.editors.chords.note_count))
    }

    /// What the Chords tab shows, while it is the one shown.
    pub(super) fn chords_view(&self) -> Option<ChordsView> {
        let pattern = self.pattern().filter(|_| self.editors.tab == EditorTab::Chords)?;
        let key = format!("{} {}", pitch_class_name(key_offset(pattern)), short_scale(&scale_name(pattern)));
        let at = self.chord_place()?;
        Some(ChordsView { key, chords: self.wheel_chords()?, place: beat_label(at.beat, at.step) })
    }

    /// Chord `slice` as it is written on track `t`, `octave` octaves above its own.
    fn chord_voicing(&self, slice: usize, t: usize, octave: i32) -> Option<Voicing> {
        let (track, chords) = (self.track(t)?, self.wheel_chords()?);
        let length = self.editors.chords.length.steps(track.steps_per_beat());
        Some(voicing(chords.get(slice)?, octave, track.transpose, length))
    }

    // ─── The tab's controls ──────────────────────────────────────────────────

    /// Control `control` of the tab pressed.
    pub(super) fn chord_activate(&mut self, control: ChordControl) {
        match control {
            ChordControl::NoteCount(count) => {
                self.editors.chords.note_count = count;
                self.hear_chord(self.editors.chords.chosen);
            }
            ChordControl::Add => self.add_chosen_chord(),
            ChordControl::Wheel | ChordControl::Length | ChordControl::Octave => {}
        }
    }

    /// The chords moved to `octave` octaves above their own.
    pub(super) fn set_chord_octave(&mut self, octave: f64) {
        let (lowest, highest) = CHORD_OCTAVES;
        // A stepper's whole number; saturated by the clamp.
        self.editors.chords.octave = (octave.round() as i32).clamp(lowest, highest);
        self.hear_chord(self.editors.chords.chosen);
    }

    /// The chords' notes held as long as the line `label` of the list says.
    pub(super) fn set_chord_length(&mut self, label: &str) {
        if let Some(length) = ChordLength::ALL.into_iter().find(|length| length.label() == label) {
            self.editors.chords.length = length;
        }
    }

    /// A key on the wheel: the arrows go round it, each chord heard, Enter
    /// adds the one chosen; whether it was its.
    pub(super) fn chord_wheel_key(&mut self, key: PanelKey) -> bool {
        let chosen = self.editors.chords.chosen;
        match key {
            PanelKey::Right | PanelKey::Down => self.choose_chord((chosen + 1) % DEGREE_COUNT),
            PanelKey::Left | PanelKey::Up => self.choose_chord((chosen + DEGREE_COUNT - 1) % DEGREE_COUNT),
            PanelKey::Enter => self.add_chosen_chord(),
            _ => return false,
        }
        true
    }

    /// Slice `slice` chosen, and heard.
    fn choose_chord(&mut self, slice: usize) {
        self.editors.chords.chosen = slice;
        self.hear_chord(slice);
    }

    /// Chord `slice` heard on the track edited.
    fn hear_chord(&mut self, slice: usize) {
        let octave = self.editors.chords.octave;
        let Some(t) = self.editor_track() else { return };
        let Some(chord) = self.chord_voicing(slice, t, octave) else { return };
        self.audition_chord(t, &chord);
        if let Some(root) = self.wheel_chords().map(|chords| chords[slice].clone()) {
            let key = |interval: &i32| key_name(root.root + octave * OCTAVE + interval);
            let keys: Vec<String> = root.intervals.iter().map(key).collect();
            self.message = format!("{}: {}", root.name, keys.join(" "));
        }
    }

    /// `chord` heard on track `t`, whether the track has it or not.
    fn audition_chord(&mut self, t: usize, chord: &Voicing) {
        let note = |&pitch: &f64| Note { pitch, length_steps: chord.length_steps, ..Note::default() };
        let notes: Vec<Note> = chord.pitches.iter().map(note).collect();
        self.chords.heard = Some(Instant::now());
        if let Some(controller) = self.playback.controller_mut() {
            controller.preview_notes(self.editor.library(), self.pattern_index, t, &notes);
        }
    }

    /// Whether the DJ jumps for a chord heard: keep redrawing.
    pub fn is_chord_heard(&self) -> bool {
        self.editors.tab == EditorTab::Chords && self.chord_jump().is_some()
    }

    /// How high the DJ jumps now, 0 to 1.
    fn chord_jump(&self) -> Option<f64> {
        jump_height(self.chords.heard?, Instant::now())
    }

    // ─── Writing ─────────────────────────────────────────────────────────────

    /// The step the button adds a chord at, on the track edited: the
    /// cursor's, or the first one of the beats the piano roll shows.
    fn chord_place(&self) -> Option<StepAt> {
        let t = self.editor_track()?;
        if self.piano_roll_open() {
            let first = i64::from(self.roll.window().first() * self.track(t)?.steps_per_beat());
            let (beat, step) = self.roll_beat(t, self.roll_cursor().map_or(first, |(step, _)| step));
            return Some(StepAt { track: t, beat, step });
        }
        let cursor = self.selection.cursor.filter(|cursor| cursor.track == t);
        Some(cursor.unwrap_or(StepAt { track: t, beat: 0, step: 0 }))
    }

    /// The chord chosen added at the cursor, which goes on to where it ends.
    fn add_chosen_chord(&mut self) {
        let settings = &self.editors.chords;
        let (slice, octave) = (settings.chosen, settings.octave);
        let Some(at) = self.chord_place() else { return };
        let Some(chord) = self.chord_voicing(slice, at.track, octave) else { return };
        self.audition_chord(at.track, &chord);
        if self.write_chord(at, &chord) {
            self.chord_cursor_on(at, chord.length_steps as i64);
        }
    }

    /// The cursor `steps` steps after `at`, round the pattern.
    fn chord_cursor_on(&mut self, at: StepAt, steps: i64) {
        let Some(steps_per_beat) = self.track(at.track).map(Track::steps_per_beat) else { return };
        let total = self.roll_step_count(steps_per_beat).max(1);
        let step = (absolute_step(at.beat, at.step, steps_per_beat) + steps).rem_euclid(total);
        if self.piano_roll_open() {
            self.roll_cursor_to(step);
        } else {
            let (beat, step) = self.roll_beat(at.track, step);
            self.select_cell(StepAt { track: at.track, beat, step }, None);
        }
    }

    /// The notes of `chord` that step `at` has not got added there (one undo
    /// step), the first selected; whether there were any.
    pub(super) fn write_chord(&mut self, at: StepAt, chord: &Voicing) -> bool {
        let added = self.editor.add_chord(self.pattern_index, at.track, (at.beat, at.step), chord);
        let Some(&first) = added.first() else {
            self.message = "chord already present".into();
            return false;
        };
        self.edited();
        if self.piano_roll_open() {
            self.roll_select(at.track, first);
        } else {
            self.select_cell(at, Some(first));
        }
        let (name, place) = (self.track_name(at.track), beat_label(at.beat, at.step));
        let notes = count_label(added.len(), "note");
        self.message = format!("added {} chord ({notes}) on {name} at {place}", chord.name);
        true
    }

    // ─── The mouse ───────────────────────────────────────────────────────────

    /// The mouse at `(x, y)`, over the item `under`; whether the slice under it changed.
    pub(super) fn chord_hover(&mut self, under: Option<(Id, Rect)>, (x, y): (i32, i32), scale: Scale) -> bool {
        let wheel = under.filter(|(id, _)| *id == WHEEL);
        let hovered = wheel.and_then(|(_, rect)| ChordWheel::new(rect, scale).slice_at((x, y)));
        let is_changed = self.chords.hovered != hovered;
        self.chords.hovered = hovered;
        is_changed
    }

    /// Whether the mouse is on a chord, which a drag puts down.
    pub(super) const fn is_over_chord(&self) -> bool {
        self.chords.hovered.is_some()
    }

    /// A press at `(x, y)` on the wheel, whose place is `area`: a chord is
    /// chosen, heard and held; pressed twice, it is added at the cursor.
    pub(super) fn press_chord_wheel(&mut self, area: Rect, (x, y): (i32, i32), (scale, double): (Scale, bool)) {
        self.chrome.widgets.focus = Some(WHEEL);
        let Some(slice) = ChordWheel::new(area, scale).slice_at((x, y)) else { return };
        if double && self.editors.chords.chosen == slice {
            self.chrome.widgets.last_click.forget();
            return self.add_chosen_chord();
        }
        self.choose_chord(slice);
        let drag = ChordDrag { slice, press: (x, y), is_started: false, drop: None };
        self.chrome.grid_hold = Some(GridHold::Chord(drag));
    }

    /// The pointer moved to `(x, y)` with `drag` held; whether to redraw.
    pub(super) fn chord_drag_move(&mut self, drag: ChordDrag, size: (i32, i32, Scale), (x, y): (i32, i32)) -> bool {
        if !drag.is_started && !is_drag_start(drag.press, x, y) {
            return false;
        }
        // A drag is no first press of a double one.
        self.chrome.widgets.last_click.forget();
        let drop = self.chord_drop_at(size, (x, y), drag.slice);
        self.chrome.grid_hold = Some(GridHold::Chord(ChordDrag { is_started: true, drop, ..drag }));
        true
    }

    /// Where chord `slice` would go, let go at `(x, y)`: on a step of the
    /// piano roll, its root the nearest to the pointer; on any track of the
    /// grid or of Orbit, in the octave set.
    fn chord_drop_at(&self, size: (i32, i32, Scale), (x, y): (i32, i32), slice: usize) -> Option<ChordDrop> {
        if self.piano_roll_open() {
            let (t, layout) = (self.editor_track()?, self.roll_layout(size));
            let RollSpot::Cell { step, row } = layout.spot_at(&self.roll_view(&layout)?, x, y)? else { return None };
            let (beat, step) = self.roll_beat(t, step);
            let octave = octave_near(self.wheel_chords()?.get(slice)?, row_midi(row));
            return Some(ChordDrop { at: StepAt { track: t, beat, step }, octave });
        }
        let spot = self.grid_spot_at(size, x, y).or_else(|| self.orbit_spot_at(size, x, y));
        let Some(Spot::Cell { track, beat, step }) = spot else { return None };
        Some(ChordDrop { at: StepAt { track, beat, step }, octave: self.editors.chords.octave })
    }

    /// The press on a chord ended: dragged, it is written where it is, and heard there.
    pub(super) fn chord_release(&mut self, drag: ChordDrag) {
        if !drag.is_started {
            return;
        }
        let Some(ChordDrop { at, octave }) = drag.drop else {
            self.message = "drop the chord on a step of the grid, Orbit or the piano roll".into();
            return;
        };
        if let Some(chord) = self.chord_voicing(drag.slice, at.track, octave)
            && self.write_chord(at, &chord)
        {
            self.audition_chord(at.track, &chord);
        }
    }

    /// The pattern with the chord dragged where it would go.
    pub(super) fn chord_preview(&self) -> Option<DragPreview> {
        let Some(GridHold::Chord(ChordDrag { slice, drop: Some(drop), .. })) = self.chrome.grid_hold else {
            return None;
        };
        let (at, mut pattern) = (drop.at, self.pattern()?.clone());
        let chord = self.chord_voicing(slice, at.track, drop.octave)?;
        let added = put_chord(pattern.tracks.get_mut(at.track)?, (at.beat, at.step), &chord);
        Some(DragPreview { pattern, selected: added.first().map(|&n| (at.track, n)) })
    }

    // ─── Drawing ─────────────────────────────────────────────────────────────

    /// The wheel painted at its place among `items`, and the name of the chord dragged.
    pub(super) fn draw_chords(&self, canvas: &mut Canvas, caches: &mut RenderCaches, items: &[Item], scale: Scale) {
        let (Some(item), Some(chords)) = (panel::find(items, WHEEL), self.wheel_chords()) else { return };
        let view = WheelView {
            chords: &chords,
            chosen: self.editors.chords.chosen,
            hovered: self.chords.hovered,
            jump: self.chord_jump().unwrap_or(0.0),
        };
        ChordWheel::new(item.rect, scale).draw(canvas, &view, &mut caches.faces);
        if let Some(GridHold::Chord(ChordDrag { slice, is_started: true, .. })) = self.chrome.grid_hold {
            chord_view::draw_dragged(canvas, &chords[slice].name, self.chrome.widgets.pointer, scale);
        }
    }
}

#[cfg(test)]
#[path = "session_chords/tests.rs"]
mod tests;

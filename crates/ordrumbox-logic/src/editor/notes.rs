//! Editing notes: add, delete, nudge, paste, zones.

use super::{Editor, Nudge, NudgeDirection, Played, UndoStep, nudge_pitch, nudge_velocity};
use crate::block::{Block, Pasted, StepAt, Zone};
use crate::humanize::{self, Humanize};
use crate::quantize::{self, Quantize, Scope};
use crate::roll_block::{RollBlock, RollShift, RollZone};
use crate::{block, roll_block};
use ordrumbox_core::json::Value;
use ordrumbox_core::note::{ACCENT_VELOCITY, ACCENTED_VELOCITY, MAX_SHIFT_STEPS};
use ordrumbox_core::num::round2;
use ordrumbox_core::steps::step_percent;
use ordrumbox_core::{Note, Pattern, Rng, Track};
use std::ops::RangeInclusive;

/// A note of `track` with the defaults at `beat`/`beat_step`, at `pitch`.
pub(super) fn new_note(track: &Track, beat: i32, beat_step: i32, pitch: f64) -> Note {
    let percent = step_percent(beat_step, track.steps_per_beat());
    Note { beat, step: beat_step, pitch, step_percent: Some(percent), ..Note::default() }
}

impl Editor {
    /// The name pattern `p` is shown by ([`ordrumbox_core::Pattern::display_name`]), for an undo step.
    pub(super) fn pattern_name(&self, p: usize) -> Option<String> {
        self.library.patterns.get(p).map(|pattern| pattern.display_name().to_owned())
    }

    /// Whether the step `(beat, beat_step)` of track `t` is inside pattern `p`:
    /// a note anywhere else would be neither heard nor shown.
    pub(super) fn has_step(&self, p: usize, t: usize, (beat, beat_step): (i32, i32)) -> bool {
        self.library.patterns.get(p).is_some_and(|pattern| {
            let has = |track: &Track| (0..track.steps_per_beat()).contains(&beat_step);
            (0..pattern.beat_count()).contains(&beat) && pattern.tracks.get(t).is_some_and(has)
        })
    }

    /// Add a note (defaults) at `beat`/`beat_step`; its index in the track.
    pub fn add_note(&mut self, p: usize, t: usize, beat: i32, beat_step: i32, pitch: f64) -> Option<usize> {
        self.add_note_played(p, t, beat, beat_step, Played { pitch, velocity: None, shift_steps: 0.0 })
    }

    /// Add a note at `beat`/`beat_step` as it was played ([`Played`]); its
    /// index in the track. None on a step the pattern does not have
    /// ([`Self::has_step`]).
    pub fn add_note_played(&mut self, p: usize, t: usize, beat: i32, beat_step: i32, played: Played) -> Option<usize> {
        let Played { pitch, velocity, shift_steps } = played;
        self.has_step(p, t, (beat, beat_step)).then_some(())?;
        let pattern = self.pattern_name(p)?;
        self.edit_track(
            p,
            t,
            |track| format!("Add note on {} in \"{pattern}\"", track.name),
            None,
            |track| {
                let mut note = new_note(track, beat, beat_step, pitch);
                if let Some(velocity) = velocity {
                    note.velocity = velocity.clamp(0.0, 1.0);
                }
                // Two decimals, as a note's shift is saved.
                note.shift_steps = round2(shift_steps.clamp(-MAX_SHIFT_STEPS, MAX_SHIFT_STEPS));
                track.notes.push(note);
                track.notes.len() - 1
            },
        )
    }

    /// Delete note `n` of track `t`; whether there was one.
    pub fn delete_note(&mut self, p: usize, t: usize, n: usize) -> bool {
        let Some(pattern) = self.pattern_name(p) else { return false };
        self.edit_track(
            p,
            t,
            |track| format!("Delete note on {} in \"{pattern}\"", track.name),
            None,
            |track| (n < track.notes.len()).then(|| track.notes.remove(n)).is_some(),
        )
        .unwrap_or(false)
    }

    /// Delete every note at `beat`/`beat_step` (one undo step).
    pub fn delete_step(&mut self, p: usize, t: usize, beat: i32, beat_step: i32) -> bool {
        let Some(pattern) = self.pattern_name(p) else { return false };
        self.edit_track(
            p,
            t,
            |track| format!("Delete step on {} in \"{pattern}\"", track.name),
            None,
            |track| {
                let count = track.notes.len();
                track.notes.retain(|n| !n.is_at(beat, beat_step));
                track.notes.len() != count
            },
        )
        .unwrap_or(false)
    }

    /// Set field `key` of notes of track `t`, each to its own value
    /// (`values`: note index, value; `None` resets the field to its default)
    /// as one edit named `description`. Joined (`undo`), a run of them on the
    /// same field of the same track is one undo step: a lane of the grid
    /// painted with the mouse.
    pub fn set_note_values(
        &mut self,
        p: usize,
        t: usize,
        key: &str,
        values: &[(usize, Option<f64>)],
        description: &str,
        undo: UndoStep,
    ) -> bool {
        let coalesce = undo.join_key(|| format!("notes:{p}:{t}:{key}"));
        self.edit_track(
            p,
            t,
            |_| description.to_owned(),
            coalesce,
            |track| {
                let mut changed = false;
                for &(n, value) in values {
                    let Some(note) = track.notes.get_mut(n) else { continue };
                    let before = note.clone();
                    note.set_field(key, &value.map_or(Value::Null, Value::Number));
                    changed |= *note != before;
                }
                changed
            },
        )
        .unwrap_or(false)
    }

    /// Set note fields by JSON key; values of the wrong type
    /// are ignored. Joined (`undo`), repeated edits of the same fields of the
    /// same note are one undo step.
    pub fn update_note(
        &mut self,
        p: usize,
        t: usize,
        n: usize,
        updates: &[(&str, Value)],
        description: Option<&str>,
        undo: UndoStep,
    ) -> bool {
        let mut keys: Vec<&str> = updates.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let coalesce = undo.join_key(|| format!("note:{p}:{t}:{n}:{}", keys.join(",")));
        self.edit_track(
            p,
            t,
            |track| description.map_or_else(|| format!("Edit note on {}", track.name), str::to_owned),
            coalesce,
            |track| {
                let Some(note) = track.notes.get_mut(n) else { return false };
                let before = note.clone();
                for (key, value) in updates {
                    note.set_field(key, value);
                }
                // A note moved by hand has a new place: an older position in its beat must not come back.
                if (note.beat, note.step) != (before.beat, before.step) {
                    note.step_percent = None;
                }
                *note != before
            },
        )
        .unwrap_or(false)
    }

    /// Accent the notes at a step, or, when they all are, take the accent
    /// off (back to the default velocity), as one undo step. The new state:
    /// `Some(true)` accented, `Some(false)` not, `None` when the step has no
    /// note.
    pub fn toggle_accent(&mut self, p: usize, t: usize, beat: i32, beat_step: i32) -> Option<bool> {
        let track = self.library.patterns.get(p)?.tracks.get(t)?;
        let at = |n: &Note| n.is_at(beat, beat_step);
        let notes: Vec<&Note> = track.notes.iter().filter(|n| at(n)).collect();
        if notes.is_empty() {
            return None;
        }
        let accent = notes.iter().any(|n| n.velocity < ACCENT_VELOCITY);
        let velocity = if accent { ACCENTED_VELOCITY } else { Note::default().velocity };
        let description =
            |track: &Track| format!("{} on {}", if accent { "Accent" } else { "Remove accent" }, track.name);
        self.edit_track(p, t, description, None, |track| {
            track.notes.iter_mut().filter(|n| at(n)).for_each(|n| n.velocity = velocity);
            true
        })?;
        Some(accent)
    }

    /// Nudge note `n`: its velocity ±0.05, its pitch ±1, or one step in
    /// time, wrapping at the pattern's length. A run of nudges is one undo
    /// step.
    pub fn nudge_note(&mut self, p: usize, t: usize, n: usize, nudge: Nudge) -> bool {
        let Some(track) = self.library.patterns.get(p).and_then(|p| p.tracks.get(t)) else { return false };
        let Some(note) = track.notes.get(n) else { return false };
        let field = match nudge {
            Nudge::VelocityUp => Some(("velocity", nudge_velocity(note.velocity, NudgeDirection::Up))),
            Nudge::VelocityDown => Some(("velocity", nudge_velocity(note.velocity, NudgeDirection::Down))),
            Nudge::PitchUp => Some(("pitch", nudge_pitch(note.pitch, NudgeDirection::Up, track.transpose))),
            Nudge::PitchDown => Some(("pitch", nudge_pitch(note.pitch, NudgeDirection::Down, track.transpose))),
            Nudge::Later | Nudge::Earlier => None,
        };
        if let Some((key, value)) = field {
            let description = format!("Edit note {key} on {}", track.name);
            return self.update_note(p, t, n, &[(key, Value::Number(value))], Some(&description), UndoStep::Joined);
        }
        // One step in the pattern's time, wrapping at its length, the cursor's way.
        let steps_per_beat = i64::from(track.steps_per_beat());
        let total = i64::from(self.library.patterns.get(p).map_or(1, |p| p.beat_count())) * steps_per_beat;
        let position = i64::from(note.beat) * steps_per_beat + i64::from(note.step);
        let next = (position + if nudge == Nudge::Later { 1 } else { -1 }).rem_euclid(total);
        // Below `total`, itself the steps of an `i32` beat count: it fits.
        let (beat, step) = ((next / steps_per_beat) as i32, (next % steps_per_beat) as i32);
        let description = format!("Move note on {}", track.name);
        self.update_note(
            p,
            t,
            n,
            &[("beat", Value::Number(f64::from(beat))), ("step", Value::Number(f64::from(step)))],
            Some(&description),
            UndoStep::Joined,
        )
    }

    /// Replace the notes at a step by copies of `notes`.
    pub fn paste_step_notes(&mut self, p: usize, t: usize, beat: i32, beat_step: i32, notes: &[Note]) -> bool {
        let Some(pattern) = self.pattern_name(p) else { return false };
        self.edit_track(
            p,
            t,
            |track| format!("Paste step on {} in \"{pattern}\"", track.name),
            None,
            |track| {
                track.notes.retain(|n| !n.is_at(beat, beat_step));
                let percent = step_percent(beat_step, track.steps_per_beat());
                track.notes.extend(notes.iter().map(|n| Note {
                    beat,
                    step: beat_step,
                    step_percent: Some(percent),
                    ..n.clone()
                }));
            },
        )
        .is_some()
    }

    /// Remove the notes inside `zone` of pattern `p`, as one step; how many.
    pub fn delete_zone(&mut self, p: usize, zone: &Zone) -> usize {
        self.edit_notes(p, "Delete", |pattern| block::delete_zone(pattern, zone)).unwrap_or(0)
    }

    /// Quantize the notes of pattern `p` in `scope` ([`crate::quantize::quantize`]),
    /// as one step; how many moved.
    pub fn quantize(&mut self, p: usize, scope: Scope, how: Quantize) -> usize {
        self.edit_notes(p, "Quantize", |pattern| quantize::quantize(pattern, scope, how)).unwrap_or(0)
    }

    /// Humanize the notes of pattern `p` in `scope` ([`crate::humanize::humanize`]),
    /// as one step; how many changed.
    pub fn humanize(&mut self, p: usize, scope: Scope, how: Humanize, rng: &mut Rng) -> usize {
        self.edit_notes(p, "Humanize", |pattern| humanize::humanize(pattern, scope, how, rng)).unwrap_or(0)
    }

    /// Paste `block` at step `at` of pattern `p` ([`block::paste_block`]), as one step.
    pub fn paste_block(&mut self, p: usize, at: StepAt, block: &Block) -> Pasted {
        self.edit_notes(p, "Paste", |pattern| block::paste_block(pattern, at, block)).unwrap_or_default()
    }

    /// Move the notes of the zone `zone` of pattern `p` by `delta` (units,
    /// rows) ([`block::move_zone`]), as one step.
    pub fn move_zone(&mut self, p: usize, zone: &Zone, delta: (i64, isize)) -> Pasted {
        self.edit_notes(p, "Move", |pattern| block::move_zone(pattern, zone, delta)).unwrap_or_default()
    }

    /// Move note `from` (track, index) of pattern `p` to the step `to`
    /// ([`block::move_note`]), as one step; its index there.
    pub fn move_note(&mut self, p: usize, from: (usize, usize), to: StepAt) -> Result<usize, String> {
        self.edit_notes(p, "Move", |pattern| block::move_note(pattern, from, to)).ok_or("no such pattern")?
    }

    /// Remove the notes of pattern `p` inside the piano roll zone `zone`
    /// ([`roll_block::delete_roll_zone`]), as one step; how many.
    pub fn delete_roll_zone(&mut self, p: usize, zone: &RollZone) -> usize {
        self.edit_notes(p, "Delete", |pattern| roll_block::delete_roll_zone(pattern, zone)).unwrap_or(0)
    }

    /// Move the notes of the piano roll zone `zone` of pattern `p` by `shift`
    /// ([`roll_block::move_roll_zone`]), as one step.
    pub fn move_roll_zone(
        &mut self,
        p: usize,
        zone: &RollZone,
        shift: RollShift,
        keys: RangeInclusive<i32>,
    ) -> Pasted<RollZone> {
        self.edit_notes(p, "Move", |pattern| roll_block::move_roll_zone(pattern, zone, shift, keys)).unwrap_or_default()
    }

    /// Paste `block` on track `t` of pattern `p` from `step`, its top on
    /// `top_key` ([`roll_block::paste_roll_block`]), as one step.
    pub fn paste_roll_block(
        &mut self,
        p: usize,
        t: usize,
        (step, top_key): (i64, i32),
        block: &RollBlock,
        keys: RangeInclusive<i32>,
    ) -> Pasted<RollZone> {
        self.edit_notes(p, "Paste", |pattern| roll_block::paste_roll_block(pattern, t, step, top_key, block, keys))
            .unwrap_or_default()
    }

    /// Edit the notes of pattern `p` as one step, described as "`verb` notes
    /// in" the pattern; `None` when there is no such pattern.
    fn edit_notes<R>(&mut self, p: usize, verb: &str, edit: impl FnOnce(&mut Pattern) -> R) -> Option<R> {
        self.edit(p, |pattern| format!("{verb} notes in \"{}\"", pattern.display_name()), None, edit)
    }
}

//! What the grid's edits apply to: the cursor, the selected note, the zone
//! drawn with Shift+drag, the clipboard, and what the note editor follows. Indices into the pattern
//! shown; the session keeps them inside it after each edit.

use ordrumbox_core::{Note, Pattern, Track};
use ordrumbox_logic::block::{Block, StepAt, Zone};
use ordrumbox_logic::roll_block::{RollBlock, RollZone};

/// What Ctrl+C copies and Ctrl+V pastes: the notes of the zone or the
/// cursor's step, or (with Shift) the whole track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyScope {
    Step,
    Track,
}

/// What Ctrl+C copied.
#[derive(Debug, Clone)]
pub(super) enum Clipboard {
    Step(Vec<Note>),
    Track(Box<Track>),
    /// The notes of a zone, row by row.
    Block(Block),
    /// The notes of a piano roll zone.
    Roll(RollBlock),
}

/// What the note editor shows when no note is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoteFocus {
    /// A track was picked: its first note.
    Track(usize),
    /// The grid cursor moved to a step: its note, or none.
    Step { track: usize, beat: i32, step: i32 },
}

impl NoteFocus {
    /// The track it follows.
    const fn track(self) -> usize {
        match self {
            Self::Track(track) | Self::Step { track, .. } => track,
        }
    }
}

/// The session's selection in the pattern shown.
#[derive(Debug, Default)]
pub(super) struct Selection {
    pub(super) cursor: Option<StepAt>,
    /// Selected note: track and index in its notes.
    pub(super) selected: Option<(usize, usize)>,
    /// The zone drawn over the grid: copy, cut, delete and paste take it.
    pub(super) zone: Option<Zone>,
    /// The step Shift+arrows or Ctrl+click grow the zone from: the corner that stays put.
    pub(super) zone_anchor: Option<StepAt>,
    /// The zone drawn over the piano roll (Shift+drag): its track, steps and keys.
    pub(super) roll_zone: Option<RollZone>,
    pub(super) clipboard: Option<Clipboard>,
    /// What the note editor follows when no note is selected.
    pub(super) note_focus: Option<NoteFocus>,
    /// The default note the note editor shows for a track without notes
    /// (edits stay in it).
    pub(super) detached: Option<DetachedNote>,
    /// In song mode, the instrument selected that the pattern shown lacks:
    /// its track is selected again in the next pattern that has it.
    pub(super) missing_instrument: Option<String>,
}

/// A note the note editor edits that is in no track yet.
#[derive(Debug, Clone)]
pub(super) struct DetachedNote {
    /// The track it is shown for.
    pub(super) track: usize,
    pub(super) note: Note,
}

impl Selection {
    /// No cursor, no note selected, no zone, no instrument to find again.
    pub(super) fn clear(&mut self) {
        self.cursor = None;
        self.selected = None;
        self.missing_instrument = None;
        self.drop_zones();
    }

    /// The cursor at `cursor`, no note selected, no zone.
    pub(super) fn put_cursor(&mut self, cursor: StepAt) {
        self.cursor = Some(cursor);
        self.selected = None;
        self.drop_zones();
    }

    /// The track the cursor is on, else the selected note's.
    pub(super) fn focus_track(&self) -> Option<usize> {
        self.cursor.map(|c| c.track).or(self.selected.map(|(t, _)| t))
    }

    /// The cursor and the selection kept inside `pattern`: its tracks, its
    /// beats and the steps of the cursor's track.
    pub(super) fn clamp(&mut self, pattern: Option<&Pattern>) {
        let tracks = pattern.map_or(0, |p| p.tracks.len());
        self.cursor = self.cursor.and_then(|cursor| {
            let pattern = pattern?;
            let t = cursor.track.min(tracks.checked_sub(1)?);
            let steps_per_beat = pattern.tracks[t].steps_per_beat();
            Some(StepAt {
                track: t,
                beat: cursor.beat.min(pattern.beat_count() - 1),
                step: cursor.step.min(steps_per_beat - 1),
            })
        });
        let valid = |&(t, n): &(usize, usize)| pattern.and_then(|p| p.tracks.get(t)).is_some_and(|t| n < t.notes.len());
        self.selected = self.selected.filter(valid);
        self.zone = self.zone.filter(|z| z.last_track < tracks);
        self.zone_anchor = self.zone_anchor.filter(|a| a.track < tracks);
        self.roll_zone = self.roll_zone.filter(|z| z.track() < tracks);
        self.note_focus = self.note_focus.filter(|focus| focus.track() < tracks);
        self.detached = self.detached.take().filter(|detached| detached.track < tracks);
    }

    /// Track `t` removed, those under it one up: no note is selected, no
    /// zone is left over other tracks; the cursor stays on its row.
    pub(super) fn track_removed(&mut self, t: usize) {
        self.selected = None;
        self.drop_zones();
        self.note_focus = None;
        self.detached = self.detached.take().filter(|detached| detached.track < t);
    }

    /// No zone, in the grid or in the piano roll, and no corner to grow one from.
    pub(super) fn drop_zones(&mut self) {
        self.drop_grid_zone();
        self.roll_zone = None;
    }

    /// No zone in the grid, and no corner to grow one from.
    pub(super) fn drop_grid_zone(&mut self) {
        self.zone = None;
        self.zone_anchor = None;
    }

    /// The tracks reordered, track `t` now at `moved(t)`: everything follows its track.
    pub(super) fn follow_tracks(&mut self, moved: impl Fn(usize) -> usize) {
        if let Some(cursor) = &mut self.cursor {
            cursor.track = moved(cursor.track);
        }
        self.selected = self.selected.map(|(t, n)| (moved(t), n));
        // Its rows are no longer side by side.
        self.zone = None;
        self.zone_anchor = self.zone_anchor.map(|a| StepAt { track: moved(a.track), ..a });
        self.roll_zone = self.roll_zone.map(|z| z.on_track(moved(z.track())));
        self.note_focus = self.note_focus.map(|focus| match focus {
            NoteFocus::Track(t) => NoteFocus::Track(moved(t)),
            NoteFocus::Step { track, beat, step } => NoteFocus::Step { track: moved(track), beat, step },
        });
        if let Some(detached) = &mut self.detached {
            detached.track = moved(detached.track);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    fn anchor(track: usize) -> Option<StepAt> {
        Some(StepAt { track, beat: 1, step: 2 })
    }

    #[test]
    fn the_zone_anchor_follows_its_track() {
        let mut selection = Selection { zone_anchor: anchor(0), ..Selection::default() };
        // Track 0 moved to 2: 1 and 2 move up.
        selection.follow_tracks(|t| match t {
            0 => 2,
            1 | 2 => t - 1,
            _ => t,
        });
        assert_eq!(selection.zone_anchor, anchor(2));
    }

    #[test]
    fn an_anchor_past_the_tracks_is_dropped() {
        let (library, _) = Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#).unwrap();
        let mut selection = Selection { zone_anchor: anchor(1), ..Selection::default() };
        selection.clamp(library.patterns.first());
        assert_eq!(selection.zone_anchor, None);
        selection.zone_anchor = anchor(0);
        selection.clamp(library.patterns.first());
        assert_eq!(selection.zone_anchor, anchor(0));
    }
}

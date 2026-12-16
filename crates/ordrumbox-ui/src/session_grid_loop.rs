//! The track menu's two submenus that set a track's steps per beat and its
//! loop length from the grid, without going to the track editor's Loop tab.

use super::Session;
use crate::menu_action::{GridAction, TrackAction};
use crate::panel::{Dropdown, Id};
use ordrumbox_core::Track;
use ordrumbox_core::json::Value;
use ordrumbox_core::song::BEATS_PER_MEASURE;
use ordrumbox_core::track::MAX_STEPS_PER_BEAT;
use ordrumbox_core::wording::count_label;
use ordrumbox_logic::UndoStep;

/// The most loop lengths the loop submenu lists below the whole track,
/// the current one aside.
const MAX_LOOP_CHOICES: usize = 32;

/// What a grid of `steps_per_beat` steps per beat is called in music.
const fn grid_name(steps_per_beat: i32) -> &'static str {
    match steps_per_beat {
        1 => "(quarters)",
        2 => "(8ths)",
        3 => "(triplets)",
        4 => "(16ths)",
        6 => "(sextuplets)",
        8 => "(32nds)",
        _ => "",
    }
}

/// `label`, marked when it is the track's current setting.
fn marked(label: String, is_current: bool) -> String {
    if is_current { format!("{label} *") } else { label }
}

/// The loop lengths `track` can take, in steps, each with its label, longest
/// first: the whole track, each whole number of beats, the lengths under a
/// beat, and the current one. A long track keeps its measures and its first
/// four beats, then the shortest lengths. A damaged file's track of no beat
/// or no step counts as one, as it plays.
fn loop_choices(track: &Track) -> Vec<(i32, String)> {
    let (steps_per_beat, full) = (track.steps_per_beat(), track.whole_loop_steps());
    let current = track.loop_steps.map_or(full, |l| l.clamp(1, full));
    let beat = usize::try_from(steps_per_beat).unwrap_or(1);
    let mut lengths: Vec<i32> = (1..steps_per_beat.min(full)).chain((steps_per_beat..full).step_by(beat)).collect();
    if lengths.len() > MAX_LOOP_CHOICES {
        let measure = steps_per_beat.saturating_mul(BEATS_PER_MEASURE.cast_signed());
        lengths.retain(|&n| n <= measure || n % measure == 0);
        lengths.truncate(MAX_LOOP_CHOICES);
    }
    if current < full && !lengths.contains(&current) {
        lengths.push(current);
    }
    lengths.sort_unstable_by(|a, b| b.cmp(a));
    let whole = (full, marked(format!("Whole track ({full} steps)"), current == full));
    let shorter = lengths.into_iter().map(|n| (n, marked(loop_label(n, steps_per_beat), n == current)));
    std::iter::once(whole).chain(shorter).collect()
}

/// A loop of `steps` on a grid of `steps_per_beat`: in beats when it is a whole number of them.
fn loop_label(steps: i32, steps_per_beat: i32) -> String {
    let in_steps = count_label(steps, "step");
    match (steps / steps_per_beat, steps % steps_per_beat) {
        (beats, 0) => format!("{} ({in_steps})", count_label(beats, "beat")),
        _ => in_steps,
    }
}

impl Session {
    /// The steps-per-beat choices of track `t`, beside its menu `menu`.
    pub(super) fn steps_per_beat_submenu(&mut self, t: usize, menu: Dropdown) {
        let Some(track) = self.track(t) else { return };
        let current = track.steps_per_beat();
        let lines = (1..=MAX_STEPS_PER_BEAT).map(|n| {
            let label = marked(format!("{n} {}", grid_name(n)).trim_end().to_owned(), n == current);
            (GridAction::Track(t, TrackAction::StepsPerBeat(n)), label)
        });
        let title = format!("Steps per beat - {}", track.name);
        let submenu = Dropdown::submenu(menu, self.chrome.panel_size, Id::GridMenu, title, lines);
        self.chrome.widgets.open_dropdown(submenu);
    }

    /// The loop-length choices of track `t`, beside its menu `menu`: the
    /// whole track, then each shorter length.
    pub(super) fn loop_length_submenu(&mut self, t: usize, menu: Dropdown) {
        let Some(track) = self.track(t) else { return };
        let lines =
            loop_choices(track).into_iter().map(|(n, label)| (GridAction::Track(t, TrackAction::LoopLength(n)), label));
        let title = format!("Loop length - {}", track.name);
        let submenu = Dropdown::submenu(menu, self.chrome.panel_size, Id::GridMenu, title, lines);
        self.chrome.widgets.open_dropdown(submenu);
    }

    /// Track `t` set to `steps_per_beat` steps per beat, one undo step.
    pub(super) fn set_track_steps_per_beat(&mut self, t: usize, steps_per_beat: i32) {
        if self.editor.set_steps_per_beat(self.pattern_index, t, f64::from(steps_per_beat), UndoStep::Own) {
            self.edited();
            self.clamp_cursor_to_grid();
        }
    }

    /// Track `t`'s loop set to `steps` steps, one undo step.
    pub(super) fn set_track_loop_length(&mut self, t: usize, steps: i32) {
        let description = format!("Loop length on {}", self.track_name(t));
        self.update_track(t, &[("loopLength", Value::Number(f64::from(steps)))], &description, UndoStep::Own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_of_no_beat_lists_one_beat() {
        // A damaged file: no beat, a loop point. The menu used to panic (clamp(1, 0)).
        let track = Track { beat_count: 0, loop_steps: Some(4), ..Track::default() };
        assert_eq!(
            loop_choices(&track),
            [
                (4, "Whole track (4 steps) *".to_owned()),
                (3, "3 steps".to_owned()),
                (2, "2 steps".to_owned()),
                (1, "1 step".to_owned())
            ]
        );
    }

    fn lengths(track: &Track) -> Vec<i32> {
        loop_choices(track).into_iter().map(|(n, _)| n).collect()
    }

    #[test]
    fn a_long_track_lists_its_beats_and_measures() {
        // 8 beats of 8 steps: 16 steps (2 beats) is there, and every beat.
        let track = Track { beat_count: 8, steps_per_beat: 8, loop_steps: Some(16), ..Track::default() };
        assert_eq!(lengths(&track), [64, 56, 48, 40, 32, 24, 16, 8, 7, 6, 5, 4, 3, 2, 1]);
        assert_eq!(loop_choices(&track)[6].1, "2 beats (16 steps) *");
        // A current length off the beats is listed, and marked.
        let odd = Track { loop_steps: Some(13), ..track };
        assert!(loop_choices(&odd).contains(&(13, "13 steps *".to_owned())));
        // 64 beats of 4: the first four beats and every measure.
        let long = Track { beat_count: 64, steps_per_beat: 4, loop_steps: None, ..Track::default() };
        let listed = lengths(&long);
        assert_eq!(listed[..2], [256, 240]);
        assert_eq!(listed[listed.len() - 8..], [32, 16, 12, 8, 4, 3, 2, 1]);
        assert!(!listed.contains(&20) && listed.len() <= 1 + MAX_LOOP_CHOICES);
    }
}

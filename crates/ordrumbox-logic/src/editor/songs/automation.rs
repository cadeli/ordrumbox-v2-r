//! The automation lanes of a song: added, removed, and their on and
//! off points placed step by step, each edit one undo step.

use ordrumbox_core::automation::{AutomationKind, AutomationLane, AutomationStroke, AutomationTarget, step_label};
use ordrumbox_core::wording::count_label;

use crate::editor::Editor;

/// The rows a level's lane starts with: room to draw a level in.
const LEVEL_LANE_ROWS: u32 = 2;

/// What `stroke` does to a lane of `target`, as an undo step says it.
fn stroke_label(target: AutomationTarget, stroke: AutomationStroke) -> String {
    match stroke {
        AutomationStroke::Fill(None) => "erased".to_owned(),
        AutomationStroke::Fill(Some(value)) => target.value_label(value),
        AutomationStroke::Line((_, from), (_, to)) if from == to => target.value_label(from),
        AutomationStroke::Line(..) => "drawn".to_owned(),
    }
}

/// The undo step of `verb` done to the lane of `target` of `instrument`.
fn lane_description(verb: &str, target: AutomationTarget, instrument: &str) -> String {
    format!("{verb} {} automation of {instrument}", target.label().to_lowercase())
}

impl Editor {
    /// Add a lane switching `target` of `instrument` to song `song`
    /// (else the selected one), after its other lanes; its index. An
    /// instrument has one lane per target. With `coalesce`, it is part of
    /// the undo step of the edits under that key: a lane made by the
    /// control that records on it.
    pub fn add_automation_lane(
        &mut self,
        song: Option<usize>,
        instrument: &str,
        target: AutomationTarget,
        coalesce: Option<&str>,
    ) -> Result<usize, String> {
        let s = self.require_song(song)?;
        let instrument = instrument.trim();
        if instrument.is_empty() {
            return Err("an automation lane needs an instrument".to_owned());
        }
        let lanes = &self.library.songs[s].automations;
        if lanes.iter().any(|lane| lane.is_for(instrument, target)) {
            return Err(format!("{instrument} already has a {} lane", target.label().to_lowercase()));
        }
        let index = lanes.len();
        let description = lane_description("Add", target, instrument);
        let coalesce = coalesce.map(str::to_owned);
        self.edit_songs_coalesced(description, None, coalesce, |songs| {
            let mut lane = AutomationLane::new(instrument, target);
            if target.kind() == AutomationKind::Level {
                lane.set_row_count(LEVEL_LANE_ROWS);
            }
            songs[s].automations.push(lane);
        });
        Ok(index)
    }

    /// Lane `lane` set to `base` with steps `from` to `to` painted with
    /// `stroke` ([`AutomationLane::paint`]): a click paints one step, a drag over a
    /// lane paints from the lane as it was pressed, the edits under one
    /// `coalesce` key one undo step. Refused when lane `lane` is no longer
    /// `base`'s instrument and control (lanes removed meanwhile).
    pub fn paint_automation(
        &mut self,
        song: Option<usize>,
        lane: usize,
        base: &AutomationLane,
        (from, to): (u32, u32),
        stroke: AutomationStroke,
        coalesce: &str,
    ) -> Result<(), String> {
        let s = self.require_song(song)?;
        let Some(current) = self.library.songs[s].automations.get(lane) else {
            return Err("no such automation lane".to_owned());
        };
        if !current.is_for(base.instrument(), base.target()) {
            return Err(format!("the {} {} lane has moved: not painted", base.instrument(), base.target().label()));
        }
        let mut painted = base.clone();
        painted.paint(from, to, stroke);
        let state = stroke_label(base.target(), stroke);
        let (first, last) = (from.min(to), from.max(to));
        let zone = if first == last {
            format!("at {}", step_label(first))
        } else {
            format!("from {} to {}", step_label(first), step_label(last))
        };
        let description = format!("{} {} {state} {zone}", base.instrument(), base.target().label());
        self.edit_songs_coalesced(description, None, Some(coalesce.to_owned()), |songs| {
            songs[s].automations[lane] = painted
        });
        Ok(())
    }

    /// Lane `lane` drawn over `rows` rows (1 to [`AutomationLane::MAX_ROWS`]);
    /// whether that changed it. The edits under one `coalesce` key are one
    /// undo step (a drag of its edge).
    pub fn set_automation_lane_rows(&mut self, song: Option<usize>, lane: usize, rows: u32, coalesce: &str) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let rows = rows.clamp(1, AutomationLane::MAX_ROWS);
        let Some(current) = self.library.songs[s].automations.get(lane).filter(|l| l.row_count() != rows) else {
            return false;
        };
        let description =
            format!("{} {} lane {} tall", current.instrument(), current.target().label(), count_label(rows, "row"));
        self.edit_songs_coalesced(description, None, Some(coalesce.to_owned()), |songs| {
            songs[s].automations[lane].set_row_count(rows);
        });
        true
    }

    /// Lane `lane` bypassed (kept, not played) or played again; whether
    /// that changed it.
    pub fn set_automation_lane_bypassed(&mut self, song: Option<usize>, lane: usize, is_bypassed: bool) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let Some(current) = self.library.songs[s].automations.get(lane).filter(|l| l.is_bypassed() != is_bypassed)
        else {
            return false;
        };
        let verb = if is_bypassed { "Bypass" } else { "Play" };
        let description = lane_description(verb, current.target(), current.instrument());
        self.edit_songs(description, None, |songs| songs[s].automations[lane].set_bypassed(is_bypassed));
        true
    }

    /// Lane `from` of song `song` (else the selected one) moved to place
    /// `to` among its lanes; whether it moved.
    pub fn move_automation_lane(&mut self, song: Option<usize>, from: usize, to: usize) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let lanes = &self.library.songs[s].automations;
        let Some(current) = lanes.get(from).filter(|_| to < lanes.len() && from != to) else { return false };
        let description = lane_description("Move", current.target(), current.instrument());
        self.edit_songs(description, None, |songs| {
            let lane = songs[s].automations.remove(from);
            songs[s].automations.insert(to, lane);
        });
        true
    }

    /// Every point of lane `lane` removed; whether it had some.
    pub fn clear_automation_lane(&mut self, song: Option<usize>, lane: usize) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let Some(current) = self.library.songs[s].automations.get(lane).filter(|l| !l.points().is_empty()) else {
            return false;
        };
        let description = lane_description("Clear", current.target(), current.instrument());
        self.edit_songs(description, None, |songs| songs[s].automations[lane].clear());
        true
    }

    /// Every lane of song `song` (else the selected one) removed;
    /// whether it had some.
    pub fn remove_automation_lanes(&mut self, song: Option<usize>) -> bool {
        let Some(s) = self.song_index(song).filter(|&s| !self.library.songs[s].automations.is_empty()) else {
            return false;
        };
        self.edit_songs("Delete all automation lanes".to_owned(), None, |songs| songs[s].automations.clear());
        true
    }

    /// Remove lane `lane` of song `song` (else the selected one);
    /// whether there was one.
    pub fn remove_automation_lane(&mut self, song: Option<usize>, lane: usize) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let Some(current) = self.library.songs[s].automations.get(lane) else { return false };
        let description = lane_description("Delete", current.target(), current.instrument());
        self.edit_songs(description, None, |songs| songs[s].automations.remove(lane));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    fn editor() -> Editor {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"a","tracks":[{"name":"KICK"}]}],
                "songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2}]}]}"#,
        )
        .unwrap();
        let mut editor = Editor::new(library);
        editor.set_clock(Some(0.0));
        editor
    }

    const ON: AutomationStroke = AutomationStroke::Fill(Some(1.0));

    fn lanes(e: &Editor) -> &[AutomationLane] {
        &e.library().songs[0].automations
    }

    #[test]
    fn lanes_and_points_are_undo_steps() {
        let mut e = editor();
        assert_eq!(e.add_automation_lane(None, "KICK", AutomationTarget::Mute, None), Ok(0));
        assert_eq!(
            e.add_automation_lane(None, "KICK", AutomationTarget::Mute, None),
            Err("KICK already has a mute lane".to_owned())
        );
        assert_eq!(e.add_automation_lane(None, "KICK", AutomationTarget::Solo, None), Ok(1));
        let base = lanes(&e)[0].clone();
        e.paint_automation(None, 0, &base, (20, 20), ON, "click").unwrap();
        assert_eq!(e.undo().as_deref(), Some("KICK Mute on at 2.5"));
        assert!(lanes(&e)[0].points().is_empty());
        assert!(e.redo().is_some());
        assert_eq!(lanes(&e)[0].points().len(), 2, "on for one step, then back");
        assert!(e.paint_automation(None, 5, &base, (0, 0), ON, "click").is_err());
        let solo = lanes(&e)[1].clone();
        assert!(e.paint_automation(None, 0, &solo, (0, 0), ON, "click").is_err(), "lane 0 is not the solo lane");

        assert!(e.remove_automation_lane(None, 0));
        assert_eq!(lanes(&e).iter().map(|l| l.target()).collect::<Vec<_>>(), [AutomationTarget::Solo]);
        assert_eq!(e.undo().as_deref(), Some("Delete mute automation of KICK"));
        assert_eq!(lanes(&e).len(), 2);
        assert!(!e.remove_automation_lane(None, 9));
    }

    #[test]
    fn a_painted_drag_is_one_step_and_lanes_clear() {
        let mut e = editor();
        e.add_automation_lane(None, "KICK", AutomationTarget::Mute, None).unwrap();
        e.add_automation_lane(None, "KICK", AutomationTarget::Solo, None).unwrap();
        let base = lanes(&e)[0].clone();
        for to in [6, 9, 7] {
            e.paint_automation(None, 0, &base, (4, to), ON, "drag").unwrap();
        }
        let steps: Vec<_> = lanes(&e)[0].points().iter().map(|p| (p.step, p.value)).collect();
        assert_eq!(steps, [(4, Some(1.0)), (8, None)], "painted from the lane as pressed");
        assert_eq!(e.undo().as_deref(), Some("KICK Mute on from 1.5 to 1.8"));
        assert!(lanes(&e)[0].points().is_empty(), "the whole drag, one step");
        assert!(e.redo().is_some());
        let base = lanes(&e)[0].clone();
        e.paint_automation(None, 0, &base, (6, 4), AutomationStroke::Fill(None), "erase").unwrap();
        assert_eq!(e.undo().as_deref(), Some("KICK Mute erased from 1.5 to 1.7"));
        assert!(e.redo().is_some());

        assert!(e.clear_automation_lane(None, 0));
        assert!(!e.clear_automation_lane(None, 0), "nothing left to clear");
        assert!(e.remove_automation_lanes(None));
        assert!(lanes(&e).is_empty());
        assert!(!e.remove_automation_lanes(None));
        assert_eq!(e.undo().as_deref(), Some("Delete all automation lanes"));
        assert_eq!(lanes(&e).len(), 2);
    }

    #[test]
    fn lanes_are_saved_with_the_song() {
        let mut e = editor();
        e.add_automation_lane(None, "KICK", AutomationTarget::Solo, None).unwrap();
        let base = lanes(&e)[0].clone();
        e.paint_automation(None, 0, &base, (3, 6), ON, "drag").unwrap();
        let (library, report) = Library::parse(&e.library().to_file_text()).unwrap();
        assert!(report.issues.is_empty(), "{:?}", report.issues);
        assert_eq!(library.songs[0].automations, lanes(&e));
    }

    #[test]
    fn a_volume_lane_is_drawn_and_said_in_decibels() {
        let mut e = editor();
        e.add_automation_lane(None, "KICK", AutomationTarget::Volume, None).unwrap();
        let base = lanes(&e)[0].clone();
        let line = AutomationStroke::Line((0, 1.0), (4, 0.0));
        e.paint_automation(None, 0, &base, (0, 4), line, "draw").unwrap();
        assert_eq!(lanes(&e)[0].value_at(2), Some(0.5));
        assert_eq!(e.undo().as_deref(), Some("KICK Volume drawn from 1.1 to 1.5"));
        let flat = AutomationStroke::Line((3, 0.8), (3, 0.8));
        e.paint_automation(None, 0, &base, (3, 3), flat, "click").unwrap();
        assert_eq!(e.undo().as_deref(), Some("KICK Volume 76 % at 1.4"));
    }

    #[test]
    fn a_lane_is_bypassed_and_moved_each_in_one_step() {
        let mut e = editor();
        e.add_automation_lane(None, "KICK", AutomationTarget::Volume, None).unwrap();
        e.add_automation_lane(None, "KICK", AutomationTarget::Mute, None).unwrap();
        assert!(e.set_automation_lane_bypassed(None, 0, true));
        assert!(!e.set_automation_lane_bypassed(None, 0, true), "already");
        assert_eq!(e.undo().as_deref(), Some("Bypass volume automation of KICK"));
        assert!(!lanes(&e)[0].is_bypassed());
        assert!(e.move_automation_lane(None, 1, 0));
        assert_eq!(lanes(&e)[0].target(), AutomationTarget::Mute);
        assert!(!e.move_automation_lane(None, 0, 2), "no such place");
        assert_eq!(e.undo().as_deref(), Some("Move mute automation of KICK"));
        assert_eq!(lanes(&e)[0].target(), AutomationTarget::Volume);
    }

    #[test]
    fn a_lane_is_made_taller_in_one_step() {
        let mut e = editor();
        e.add_automation_lane(None, "KICK", AutomationTarget::Volume, None).unwrap();
        assert_eq!(lanes(&e)[0].row_count(), LEVEL_LANE_ROWS, "a level's lane starts tall");
        assert!(e.set_automation_lane_rows(None, 0, 3, "drag"));
        assert!(e.set_automation_lane_rows(None, 0, 9, "drag"));
        assert!(!e.set_automation_lane_rows(None, 0, 4, "drag"), "already 4, the most");
        assert_eq!(lanes(&e)[0].row_count(), 4);
        assert_eq!(e.undo().as_deref(), Some("KICK Volume lane 4 rows tall"));
        assert_eq!(lanes(&e)[0].row_count(), LEVEL_LANE_ROWS, "the drag, one step");
    }

    #[test]
    fn lane_edits_undone_then_redone_give_the_same_library_each_time() {
        let mut e = editor();
        let start = e.library().clone();
        // One edit of each kind, each its own undo step.
        let volume = e.add_automation_lane(None, "KICK", AutomationTarget::Volume, None).unwrap();
        let mute = e.add_automation_lane(None, "KICK", AutomationTarget::Mute, None).unwrap();
        let base = lanes(&e)[volume].clone();
        e.paint_automation(None, volume, &base, (0, 8), AutomationStroke::Line((0, 0.0), (8, 1.0)), "a").unwrap();
        let base = lanes(&e)[mute].clone();
        e.paint_automation(None, mute, &base, (4, 12), ON, "b").unwrap();
        assert!(e.set_automation_lane_rows(None, volume, 3, "c"));
        assert!(e.clear_automation_lane(None, mute));
        assert!(e.remove_automation_lane(None, mute));
        let end = e.library().clone();
        const STEPS: usize = 7;
        for round in 0..2 {
            for _ in 0..STEPS {
                assert!(e.undo().is_some(), "round {round}");
            }
            assert_eq!(*e.library(), start, "round {round}: undone to the start");
            for _ in 0..STEPS {
                assert!(e.redo().is_some(), "round {round}");
            }
            assert_eq!(*e.library(), end, "round {round}: redone to the end");
        }
        assert!(e.redo().is_none(), "nothing past the end");
    }
}

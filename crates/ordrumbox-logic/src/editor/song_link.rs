//! The song link: in the song mode, an edit of a track's settings goes to
//! every track of the same instrument (the same name) in the patterns the
//! selected song places, as one undo step. Notes, the track's name and its
//! lengths stay each pattern's own.

use std::collections::HashSet;

use super::{Editor, apply_updates, changed_settings};
use crate::history::Change;
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::json::Value;
use ordrumbox_core::{Pattern, SetField, Track};

/// Settings that stay each track's own: its name (the instrument itself)
/// and its lengths, which go with its notes.
const UNLINKED_KEYS: [&str; 4] = ["name", "beatCount", "stepsPerBeat", "loopLength"];

impl Editor {
    /// Link the tracks of the selected song, or unlink them: the song mode.
    pub fn set_song_linked(&mut self, is_linked: bool) {
        self.is_song_linked = is_linked;
    }

    #[must_use]
    pub fn is_song_linked(&self) -> bool {
        self.is_song_linked
    }

    /// The tracks linked to track `t` of pattern `p`, `(pattern, track)`:
    /// in the song mode, when the selected song places pattern `p`, the
    /// track of the same name of every other pattern it places.
    pub(super) fn linked_tracks(&self, p: usize, t: usize) -> Vec<(usize, usize)> {
        let track = self.library.patterns.get(p).and_then(|pattern| pattern.tracks.get(t));
        track.map_or_else(Vec::new, |track| self.tracks_linked_to(p, &track.name))
    }

    /// [`Self::linked_tracks`] of the track named `name` of pattern `p`.
    fn tracks_linked_to(&self, p: usize, name: &str) -> Vec<(usize, usize)> {
        let patterns = &self.library.patterns;
        let song = self.library.songs.get(self.selected_song).filter(|_| self.is_song_linked);
        let (Some(song), Some(pattern)) = (song, patterns.get(p)) else { return Vec::new() };
        let places = |id: &str| song.clips.iter().any(|clip| clip.pattern_id == id);
        if name.is_empty() || !places(&pattern.id) {
            return Vec::new();
        }
        (0..)
            .zip(patterns)
            .filter(|&(q, other)| q != p && places(&other.id))
            .filter_map(|(q, other)| other.tracks.iter().position(|track| track.name == name).map(|lt| (q, lt)))
            .collect()
    }

    /// [`Self::update_track`] on every track of `patterns`, `updates(track)` for
    /// each, as one undo step; the tracks linked to one take what it takes, so
    /// that an instrument is asked for once. Whether it changed something.
    pub fn update_tracks(
        &mut self,
        patterns: &[usize],
        description: &str,
        mut updates: impl FnMut(&Track) -> Vec<(&'static str, Value)>,
    ) -> bool {
        let revision = self.revision;
        self.batch(description, |editor| {
            let mut done = HashSet::new();
            for &p in patterns {
                for t in 0..editor.library.patterns.get(p).map_or(0, |pattern| pattern.tracks.len()) {
                    if done.contains(&(p, t)) {
                        continue;
                    }
                    let updates = updates(&editor.library.patterns[p].tracks[t]);
                    for (q, lt) in std::iter::once((p, t)).chain(editor.linked_tracks(p, t)) {
                        let set = |pattern: &mut Pattern| apply_updates(&mut pattern.tracks[lt], &updates);
                        editor.edit_changes(q, |_| description.to_owned(), set);
                        done.insert((q, lt));
                    }
                }
            }
        });
        self.revision != revision
    }

    /// Pattern `p` becomes `made`, where a button switched the auto mode of a
    /// part, the tracks of the families `is_in_part` takes. In the song mode, the
    /// tracks linked to each of them go in or out of it too; their notes stay,
    /// and a locked track is left as it is. One undo step.
    pub(super) fn put_auto_mode(
        &mut self,
        p: usize,
        made: Pattern,
        description: String,
        is_in_part: impl Fn(InstrumentFamily) -> bool,
    ) {
        let mut linked = Vec::new();
        for track in made.tracks.iter().filter(|t| !t.compose_lock && is_in_part(instrument_family(&t.name))) {
            linked.extend(self.tracks_linked_to(p, &track.name).into_iter().map(|place| (place, track.auto_mode)));
        }
        if linked.is_empty() {
            self.edit(p, |_| description, None, |pattern| *pattern = made);
            return;
        }
        self.edit_patterns(description, |patterns| {
            patterns[p] = made;
            for ((q, lt), is_auto) in linked {
                let track = &mut patterns[q].tracks[lt];
                track.auto_mode = if track.compose_lock { track.auto_mode } else { is_auto };
            }
        });
    }

    /// Run `edit` on track `t` of pattern `p`, then set the settings it
    /// changed on the `linked` tracks, all as one undo step (named after
    /// track `t`). An edit that changes no linked setting (notes) is a step of
    /// pattern `p` alone.
    pub(super) fn edit_linked<R>(
        &mut self,
        p: usize,
        t: usize,
        linked: &[(usize, usize)],
        description: impl FnOnce(&Track) -> String,
        coalesce: Option<String>,
        edit: impl FnOnce(&mut Track) -> R,
    ) -> R {
        let pattern_before = self.library.patterns[p].clone();
        let result = edit(&mut self.library.patterns[p].tracks[t]);
        let changes = linked_changes(&pattern_before.tracks[t], &self.library.patterns[p].tracks[t]);
        if changes.is_empty() {
            self.record_pattern(p, pattern_before, |pattern| description(&pattern.tracks[t]), coalesce);
            return result;
        }
        let mut before = self.library.patterns.clone();
        before[p] = pattern_before;
        for &(q, lt) in linked {
            if let Some(track) = self.library.patterns.get_mut(q).and_then(|pattern| pattern.tracks.get_mut(lt)) {
                for (key, value) in &changes {
                    // The value comes from a track: every linked track takes it.
                    let _: SetField = track.set_field(key, value);
                }
            }
        }
        let description = description(&self.library.patterns[p].tracks[t]);
        let change = Change::Patterns { before, after: self.library.patterns.clone() };
        self.record(description, change, coalesce);
        self.revision += 1;
        result
    }
}

/// The linked settings that differ from `before` to `after`, with their new value.
fn linked_changes(before: &Track, after: &Track) -> Vec<(&'static str, Value)> {
    changed_settings(before, after).filter(|(key, _)| !UNLINKED_KEYS.contains(key)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::UndoStep;
    use crate::generate::MelodicKind;
    use ordrumbox_core::{Library, Rng, Scales, Styles, json};

    /// Two patterns in the song (`a`, `b`, each with a KICK and a SNARE), and
    /// one out of it (`c`, a KICK).
    fn editor() -> Editor {
        let track = |name: &str| format!(r#"{{"name":"{name}","beatCount":4,"stepsPerBeat":4}}"#);
        let pattern = |id: &str, tracks: &[&str]| {
            let tracks: Vec<String> = tracks.iter().map(|name| track(name)).collect();
            format!(r#"{{"id":"{id}","name":"{id}","beatCount":4,"tracks":[{}]}}"#, tracks.join(","))
        };
        let patterns = [pattern("a", &["KICK", "SNARE"]), pattern("b", &["SNARE", "KICK"]), pattern("c", &["KICK"])];
        let clips = r#"[{"patternId":"a","startMeasure":0},{"patternId":"b","startMeasure":1}]"#;
        let text =
            format!(r#"{{"patterns":[{}],"songs":[{{"id":"s","name":"s","clips":{clips}}}]}}"#, patterns.join(","));
        let (library, report) = Library::parse(&text).unwrap();
        assert!(report.issues.is_empty() && report.dropped_clips.is_empty(), "{report:?}");
        let mut editor = Editor::new(library);
        editor.set_song_linked(true);
        editor
    }

    #[test]
    fn the_unlinked_keys_are_keys_of_a_track() {
        for key in UNLINKED_KEYS {
            assert!(Track::KEYS.contains(&key), "{key}");
        }
    }

    fn track(editor: &Editor, p: usize, t: usize) -> &Track {
        &editor.library().patterns[p].tracks[t]
    }

    #[test]
    fn a_setting_goes_to_the_same_instrument_of_every_pattern_of_the_song() {
        let mut e = editor();
        assert!(e.update_track(0, 0, &[("volume", Value::Number(0.3))], None, UndoStep::Own));
        assert!(e.toggle_track(0, 0, "solo"));
        let kick_b = track(&e, 1, 1);
        assert_eq!((kick_b.volume, kick_b.solo), (0.3, true), "b's KICK, at another index");
        assert_eq!((track(&e, 1, 0).volume, track(&e, 1, 0).solo), (1.0, false), "b's SNARE");
        assert_eq!((track(&e, 2, 0).volume, track(&e, 2, 0).solo), (1.0, false), "c is not in the song");
        assert!(e.change_track_sound(1, 1, "real/kick.wav"));
        assert_eq!(track(&e, 0, 0).sample_path.as_deref(), Some("real/kick.wav"), "from b to a too");
    }

    #[test]
    fn only_what_changed_goes_and_one_undo_step_takes_it_all_back() {
        let mut e = editor();
        assert!(e.update_track(1, 1, &[("pan", Value::Number(0.5))], None, UndoStep::Own));
        let steps = e.history().undo_len();
        assert!(e.update_track(0, 0, &[("volume", Value::Number(0.3))], None, UndoStep::Own));
        assert_eq!(track(&e, 1, 1).pan, 0.5, "b's own pan stays");
        assert_eq!(e.history().undo_len(), steps + 1);
        e.undo();
        assert_eq!((track(&e, 0, 0).volume, track(&e, 1, 1).volume), (1.0, 1.0));
    }

    #[test]
    fn notes_and_lengths_stay_each_patterns_own() {
        let mut e = editor();
        assert!(e.set_steps_per_beat(0, 0, 8.0, UndoStep::Own));
        assert!(e.clear_track(0, 1));
        assert_eq!((track(&e, 0, 0).steps_per_beat, track(&e, 1, 1).steps_per_beat), (8, 4));
    }

    #[test]
    fn evolve_takes_the_linked_tracks_in_and_out_in_one_step() {
        let mut e = editor();
        let auto = |e: &Editor| [(0, 0), (0, 1), (1, 1), (1, 0), (2, 0)].map(|(p, t)| track(e, p, t).auto_mode);
        let steps = e.history().undo_len();
        assert_eq!(e.toggle_pattern_auto(0), Some(true));
        assert_eq!(auto(&e), [true, true, true, true, false], "c is not in the song");
        assert_eq!((e.history().undo_len(), e.history().next_undo()), (steps + 1, Some("Auto on")));
        e.undo();
        assert_eq!(auto(&e), [false; 5]);
        e.redo();
        assert_eq!(e.toggle_pattern_auto(1), Some(false), "from b to a too");
        assert_eq!(auto(&e), [false; 5]);
        // Out of it, a track of b alone in auto mode goes out with a's.
        e.set_song_linked(false);
        assert!(e.toggle_track(0, 0, "autoMode") && e.toggle_track(1, 0, "autoMode"));
        assert!(e.toggle_track(1, 1, "composeLock"));
        e.set_song_linked(true);
        assert_eq!(e.toggle_pattern_auto(0), Some(false));
        assert_eq!(auto(&e), [false; 5]);
        assert_eq!(e.toggle_pattern_auto(0), Some(true));
        assert_eq!(auto(&e), [true, true, false, true, false], "b's KICK is locked");
    }

    #[test]
    fn a_part_put_in_auto_mode_takes_its_linked_tracks_without_their_notes() {
        let mut e = editor();
        let (scales, mut rng) = (Scales::default(), Rng::new(1));
        let styles = json::parse(&ordrumbox_test_support::asset_text("styles.json")).unwrap();
        let styles = Styles::from_json(&styles).0;
        assert_eq!(e.add_track(1, "BASS", 4), Ok(2));
        let is_auto = |e: &Editor, p: usize| e.library().patterns[p].tracks.iter().map(|t| t.auto_mode).collect();
        let toggled = e.toggle_drums(0, &scales, &styles, Some("rock"), &mut rng);
        assert_eq!((toggled, is_auto(&e, 1)), (Ok(true), vec![true, true, false]));
        assert!(!track(&e, 0, 0).notes.is_empty() && track(&e, 1, 1).notes.is_empty(), "the notes are a's");
        // a's BASS, added by the button, is linked to b's.
        assert_eq!(e.toggle_melodic(0, MelodicKind::Bass, &scales, &styles, &mut rng), Ok(true));
        assert_eq!(is_auto(&e, 1), [true; 3]);
        assert_eq!(e.toggle_drums(0, &scales, &styles, None, &mut rng), Ok(false));
        assert_eq!(is_auto(&e, 1), [false, false, true], "the bass stays in it");
        e.undo();
        assert_eq!(is_auto(&e, 1), [true; 3], "one undo step");
    }

    #[test]
    fn out_of_the_song_mode_a_track_is_its_own() {
        let mut e = editor();
        e.set_song_linked(false);
        assert!(e.toggle_track(0, 0, "mute"));
        assert!(!track(&e, 1, 1).mute);
    }

    #[test]
    fn a_track_renamed_leaves_the_other_patterns_as_they_are() {
        let mut e = editor();
        assert!(e.update_track(0, 1, &[("sidechainSource", Value::from("KICK"))], None, UndoStep::Own));
        assert_eq!(track(&e, 1, 0).sidechain_source, "KICK", "b's SNARE, linked");
        let b = e.library().patterns[1].clone();
        assert_eq!(e.change_track_name(0, 0, "KICK2"), Ok(true));
        assert_eq!((track(&e, 0, 0).name.as_str(), track(&e, 0, 1).sidechain_source.as_str()), ("KICK2", "KICK2"));
        assert_eq!(e.library().patterns[1], b, "still keyed by its own KICK");
        e.undo();
        assert_eq!(track(&e, 0, 1).sidechain_source, "KICK", "one undo step");
    }

    #[test]
    fn an_edit_of_every_track_asks_once_for_an_instrument() {
        let mut e = editor();
        let mut asked = Vec::new();
        assert!(e.update_tracks(&[0], "Spread", |track| {
            asked.push(track.name.clone());
            vec![("volume", Value::Number(0.1 * asked.len() as f64))]
        }));
        assert_eq!(asked, ["KICK", "SNARE"]);
        assert_eq!(track(&e, 0, 0).volume, track(&e, 1, 1).volume);
        assert_eq!(track(&e, 0, 1).volume, track(&e, 1, 0).volume);
        assert_eq!(track(&e, 2, 0).volume, 1.0, "c is not in the song");
        e.undo();
        assert_eq!(track(&e, 1, 1).volume, 1.0, "one undo step");
    }
}

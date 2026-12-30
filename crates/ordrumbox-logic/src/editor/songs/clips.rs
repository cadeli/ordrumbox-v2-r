//! Edits of several clips of a song at once (added, moved) and of a clip's
//! length, each one undo step.

use ordrumbox_core::SongClip;
use ordrumbox_core::song::energy::ENERGY_MAX;
use ordrumbox_core::wording::measures_label;

use super::{add_description, check_place, clip_name, follow_content, move_description};
use crate::editor::Editor;

impl Editor {
    /// Place `clips` in song `song` (else the selected one) in one undo
    /// step; whether there was a song and a clip. Refused, all of them, when
    /// one has no pattern or no length, or goes past the longest song a file
    /// may hold.
    pub fn add_song_clips(&mut self, song: Option<usize>, clips: &[SongClip]) -> Result<bool, String> {
        let Some(s) = self.song_index(song).filter(|_| !clips.is_empty()) else { return Ok(false) };
        if clips.iter().any(|clip| clip.pattern_id.is_empty() || clip.length_measures <= 0.0) {
            return Err("a clip needs a pattern and a length above 0".into());
        }
        clips.iter().try_for_each(|clip| check_place(clip.start_measure, clip.length_measures))?;
        let description = match clips {
            [one] => add_description(&self.library, one),
            many => format!("Add {} clips", many.len()),
        };
        self.edit_songs(description, None, |songs| {
            songs[s].clips.extend_from_slice(clips);
            follow_content(&mut songs[s]);
        });
        Ok(true)
    }

    /// Where `clips` of song `song` (else the selected one) would start, moved
    /// `delta` measures together: each index and its new start, for
    /// [`Self::move_song_clips`], those out of range left out. None goes before
    /// the first measure; a start past the last one is for the move to refuse.
    #[must_use]
    pub fn clips_moved(&self, song: Option<usize>, clips: &[usize], delta: i64) -> Vec<(usize, u32)> {
        let Some(s) = self.song_index(song) else { return Vec::new() };
        let song = &self.library.songs[s];
        let starts: Vec<(usize, u32)> =
            clips.iter().filter_map(|&c| song.clips.get(c).map(|clip| (c, clip.start_measure))).collect();
        let lowest = starts.iter().map(|&(_, start)| start).min().unwrap_or(0);
        let delta = delta.max(-i64::from(lowest));
        let moved = |start: u32| u32::try_from(i64::from(start).saturating_add(delta)).unwrap_or(u32::MAX);
        starts.into_iter().map(|(c, start)| (c, moved(start))).collect()
    }

    /// Move each clip of `moves` (its index, its new start measure) in one
    /// undo step, the indices out of range ignored; whether one moved.
    /// Refused, all of them, when one goes past the longest song a file may hold.
    pub fn move_song_clips(&mut self, song: Option<usize>, moves: &[(usize, u32)]) -> Result<bool, String> {
        let Some(s) = self.song_index(song) else { return Ok(false) };
        let clips = &self.library.songs[s].clips;
        let moved: Vec<(usize, u32)> = moves
            .iter()
            .copied()
            .filter(|&(i, start)| clips.get(i).is_some_and(|clip| clip.start_measure != start))
            .collect();
        moved.iter().try_for_each(|&(i, start)| check_place(start, clips[i].length_measures))?;
        let description = match moved.as_slice() {
            [] => return Ok(false),
            [(i, start)] => move_description(&self.library, &clips[*i], *start),
            many => format!("Move {} clips", many.len()),
        };
        self.edit_songs(description, None, |songs| {
            for &(i, start) in &moved {
                songs[s].clips[i].start_measure = start;
            }
            follow_content(&mut songs[s]);
        });
        Ok(true)
    }

    /// Clip `index` made `length_measures` long (more than 0); whether that
    /// changed it. Refused past the longest song a file may hold.
    pub fn set_song_clip_length(
        &mut self,
        song: Option<usize>,
        index: usize,
        length_measures: f64,
    ) -> Result<bool, String> {
        let Some(s) = self.song_index(song) else { return Ok(false) };
        let is_usable = length_measures.is_finite() && length_measures > 0.0;
        let Some(clip) =
            self.library.songs[s].clips.get(index).filter(|c| is_usable && c.length_measures != length_measures)
        else {
            return Ok(false);
        };
        check_place(clip.start_measure, length_measures)?;
        let description = format!("\"{}\" {} long", clip_name(&self.library, clip), measures_label(length_measures));
        self.edit_songs(description, None, |songs| {
            songs[s].clips[index].length_measures = length_measures;
            follow_content(&mut songs[s]);
        });
        Ok(true)
    }

    /// Clip `index` played at `energy`, kept within [`ENERGY_MAX`] either
    /// way (0: its pattern as written); whether that changed it.
    pub fn set_song_clip_energy(&mut self, song: Option<usize>, index: usize, energy: f64) -> bool {
        let Some(s) = self.song_index(song).filter(|_| energy.is_finite()) else { return false };
        let energy = energy.clamp(-ENERGY_MAX, ENERGY_MAX);
        let Some(clip) = self.library.songs[s].clips.get(index).filter(|c| c.energy != energy) else { return false };
        let description = format!("Energy of \"{}\" → {energy}", clip_name(&self.library, clip));
        self.edit_songs(description, None, |songs| songs[s].clips[index].energy = energy);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    fn clip(start_measure: u32, length_measures: f64) -> SongClip {
        SongClip { pattern_id: "a".into(), start_measure, length_measures, offset_measures: 0.0, energy: 0.0 }
    }

    fn spans(editor: &Editor) -> Vec<(u32, f64)> {
        editor.library().songs[0].clips.iter().map(|c| (c.start_measure, c.length_measures)).collect()
    }

    #[test]
    fn a_clip_takes_an_energy_and_its_repeat_keeps_it() {
        let (library, _) = Library::parse(r#"{"songs":[{"name":"s"}],"patterns":[{"name":"a"}]}"#).unwrap();
        let mut editor = Editor::new(library);
        editor.add_song_clips(None, &[clip(0, 1.0)]).unwrap();
        assert!(editor.set_song_clip_energy(None, 0, 250.0));
        assert!(!editor.set_song_clip_energy(None, 0, ENERGY_MAX), "what it has");
        assert!(!editor.set_song_clip_energy(None, 0, f64::NAN) && !editor.set_song_clip_energy(None, 3, 1.0));
        assert_eq!(editor.repeat_song_clip(0, None).unwrap().energy, ENERGY_MAX);
        editor.undo();
        editor.undo();
        assert_eq!(editor.library().songs[0].clips[0].energy, 0.0);
    }

    #[test]
    fn clips_move_together_and_stop_at_the_first_measure() {
        let (library, _) = Library::parse(r#"{"songs":[{"name":"s"}],"patterns":[{"name":"a"}]}"#).unwrap();
        let mut editor = Editor::new(library);
        assert_eq!(editor.clips_moved(None, &[0], 1), []);
        editor.add_song_clips(None, &[clip(2, 1.0), clip(5, 1.0), clip(1, 1.0)]).unwrap();
        assert_eq!(editor.clips_moved(None, &[1, 0, 9], 3), [(1, 8), (0, 5)]);
        assert_eq!(editor.clips_moved(None, &[0, 1], -4), [(0, 0), (1, 3)], "as far apart as they were");
        let far = editor.clips_moved(None, &[0, 1], i64::MAX);
        assert_eq!(far, [(0, u32::MAX), (1, u32::MAX)]);
        assert!(editor.move_song_clips(None, &far).is_err(), "past the longest song");
    }

    #[test]
    fn clips_are_added_moved_and_lengthened_each_in_one_step() {
        let (library, _) = Library::parse(r#"{"songs":[{"name":"s"}],"patterns":[{"name":"a"}]}"#).unwrap();
        let mut editor = Editor::new(library);
        assert_eq!(editor.add_song_clips(None, &[clip(0, 1.0), clip(2, 1.0)]), Ok(true));
        assert_eq!(editor.move_song_clips(None, &[(0, 4), (1, 6), (9, 1)]), Ok(true));
        assert_eq!(spans(&editor), [(4, 1.0), (6, 1.0)]);
        assert_eq!(editor.move_song_clips(None, &[(0, 4)]), Ok(false), "where it is");
        assert_eq!(editor.set_song_clip_length(None, 1, 3.0), Ok(true));
        assert_eq!(editor.set_song_clip_length(None, 1, 0.0), Ok(false));
        assert_eq!(editor.library().songs[0].loop_measures, Some(9.0), "the loop follows");
        for expected in [vec![(4, 1.0), (6, 1.0)], vec![(0, 1.0), (2, 1.0)], vec![]] {
            editor.undo();
            assert_eq!(spans(&editor), expected);
        }
    }
}

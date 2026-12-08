//! Edits of several clips of a song at once (added, moved) and of a clip's
//! length, each one undo step.

use ordrumbox_core::SongClip;

use super::follow_content;
use crate::editor::Editor;

impl Editor {
    /// Place `clips` in song `song` (else the selected one) in one undo
    /// step; whether there was a song and a clip.
    pub fn add_song_clips(&mut self, song: Option<usize>, clips: &[SongClip]) -> bool {
        let Some(s) = self.song_index(song).filter(|_| !clips.is_empty()) else { return false };
        let desc = match clips {
            [one] => format!("Add \"{}\" at measure {}", one.pattern_id, u64::from(one.start_measure) + 1),
            many => format!("Add {} clips", many.len()),
        };
        self.edit_songs(desc, None, |songs| {
            songs[s].clips.extend_from_slice(clips);
            follow_content(&mut songs[s]);
        });
        true
    }

    /// Move each clip of `moves` (its index, its new start measure) in one
    /// undo step, the indices out of range ignored; whether one moved.
    pub fn move_song_clips(&mut self, song: Option<usize>, moves: &[(usize, u32)]) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let clips = &self.library.songs[s].clips;
        let moved: Vec<(usize, u32)> = moves
            .iter()
            .copied()
            .filter(|&(i, start)| clips.get(i).is_some_and(|clip| clip.start_measure != start))
            .collect();
        let desc = match moved.as_slice() {
            [] => return false,
            [(i, start)] => format!("Move \"{}\" to measure {}", clips[*i].pattern_id, u64::from(*start) + 1),
            many => format!("Move {} clips", many.len()),
        };
        self.edit_songs(desc, None, |songs| {
            for &(i, start) in &moved {
                songs[s].clips[i].start_measure = start;
            }
            follow_content(&mut songs[s]);
        });
        true
    }

    /// Clip `index` made `length_measures` long (more than 0); whether that
    /// changed it.
    pub fn set_song_clip_length(&mut self, song: Option<usize>, index: usize, length_measures: f64) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let is_usable = length_measures.is_finite() && length_measures > 0.0;
        let Some(clip) =
            self.library.songs[s].clips.get(index).filter(|c| is_usable && c.length_measures != length_measures)
        else {
            return false;
        };
        let desc = format!("\"{}\" {length_measures} measure(s) long", clip.pattern_id);
        self.edit_songs(desc, None, |songs| {
            songs[s].clips[index].length_measures = length_measures;
            follow_content(&mut songs[s]);
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    fn clip(start_measure: u32, length_measures: f64) -> SongClip {
        SongClip { pattern_id: "a".into(), start_measure, length_measures, offset_measures: 0.0 }
    }

    fn spans(editor: &Editor) -> Vec<(u32, f64)> {
        editor.library().songs[0].clips.iter().map(|c| (c.start_measure, c.length_measures)).collect()
    }

    #[test]
    fn clips_are_added_moved_and_lengthened_each_in_one_step() {
        let (library, _) = Library::parse(r#"{"songs":[{"name":"s"}],"patterns":[{"name":"a"}]}"#).unwrap();
        let mut editor = Editor::new(library);
        assert!(editor.add_song_clips(None, &[clip(0, 1.0), clip(2, 1.0)]));
        assert!(editor.move_song_clips(None, &[(0, 4), (1, 6), (9, 1)]));
        assert_eq!(spans(&editor), [(4, 1.0), (6, 1.0)]);
        assert!(!editor.move_song_clips(None, &[(0, 4)]), "where it is");
        assert!(editor.set_song_clip_length(None, 1, 3.0));
        assert!(!editor.set_song_clip_length(None, 1, 0.0));
        assert_eq!(editor.library().songs[0].loop_measures, Some(9.0), "the loop follows");
        for expected in [vec![(4, 1.0), (6, 1.0)], vec![(0, 1.0), (2, 1.0)], vec![]] {
            editor.undo();
            assert_eq!(spans(&editor), expected);
        }
    }
}

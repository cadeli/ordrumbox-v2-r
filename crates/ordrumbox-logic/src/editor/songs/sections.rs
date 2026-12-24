//! A song copied whole, its measures inserted, deleted and repeated, a clip
//! split, a row muted or soloed, and the song shaken up (two parts swapped, a
//! break, a bigger finish), each one undo step.

use std::ops::Range;

use ordrumbox_core::song::{MAX_LOADED_MEASURES, free_song_id, shown_measure};
use ordrumbox_core::{Rng, Song, Switch};

use super::{Editor, follow_content, past_longest_song};

impl Editor {
    /// A copy of song `song` (else the selected one) added after the others,
    /// named after it, and selected; its index.
    pub fn duplicate_song(&mut self, song: Option<usize>) -> Result<usize, String> {
        let s = self.require_song(song)?;
        let mut copy = self.library.songs[s].clone();
        copy.name = self.free_song_name_from(&format!("{} copy", copy.name));
        copy.id = free_song_id(&self.library.songs, &copy.name);
        let index = self.library.songs.len();
        let description = format!("Duplicate song \"{}\"", self.library.songs[s].name);
        self.edit_songs(description, Some((s, index)), |songs| songs.push(copy));
        self.selected_song = index;
        Ok(index)
    }

    /// `count` empty measures inserted at measure `at` ([`Song::insert_measures`]);
    /// whether that changed the song.
    pub fn insert_song_measures(&mut self, song: Option<usize>, at: u32, count: u32) -> Result<bool, String> {
        let description = format!("Insert measures at {}", shown_measure(at));
        self.arrange_song(song, description, |song| song.insert_measures(at, count))
    }

    /// Measures `first..end` deleted ([`Song::delete_measures`]); whether that
    /// changed the song.
    pub fn delete_song_measures(&mut self, song: Option<usize>, first: u32, end: u32) -> Result<bool, String> {
        let description = format!("Delete measures from {}", shown_measure(first));
        self.arrange_song(song, description, |song| song.delete_measures(first, end))
    }

    /// Measures `first..end` repeated after themselves
    /// ([`Song::repeat_measures`]); whether that changed the song.
    pub fn repeat_song_measures(&mut self, song: Option<usize>, first: u32, end: u32) -> Result<bool, String> {
        let description = format!("Repeat measures from {}", shown_measure(first));
        self.arrange_song(song, description, |song| song.repeat_measures(first, end))
    }

    /// Clip `index` split at measure `measure`; whether it is inside it.
    pub fn split_song_clip(&mut self, song: Option<usize>, index: usize, measure: u32) -> Result<bool, String> {
        let description = format!("Split a clip at measure {}", shown_measure(measure));
        self.arrange_song(song, description, |song| {
            song.split_clip(index, measure);
        })
    }

    /// The mute or the solo of the row of pattern `id` switched; whether there
    /// was a song. The clips stay, and so does the song's length.
    pub fn toggle_song_row(&mut self, song: Option<usize>, id: &str, switch: Switch) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let name = match switch {
            Switch::Mute => "Mute",
            Switch::Solo => "Solo",
        };
        self.edit_songs(format!("{name} the row \"{id}\""), None, |songs| songs[s].toggle_row(id, switch));
        true
    }

    /// Two parts of song `song` swapped ([`Song::swap_parts`]): the measures
    /// they were at, if there were two to swap.
    pub fn swap_song_parts(&mut self, song: Option<usize>, rng: &mut Rng) -> Result<Option<[Range<u32>; 2]>, String> {
        self.shake_song(song, "Swap two parts", |song| song.swap_parts(rng))
    }

    /// A break in song `song` ([`Song::surprise_break`]): its measures, if
    /// there was room for one.
    pub fn add_song_break(&mut self, song: Option<usize>, rng: &mut Rng) -> Result<Option<Range<u32>>, String> {
        self.shake_song(song, "Surprise break", |song| song.surprise_break(rng))
    }

    /// The end of song `song` made to climb ([`Song::build_finish`]): the
    /// measures that do, if that changed them.
    pub fn build_song_finish(&mut self, song: Option<usize>) -> Result<Option<Range<u32>>, String> {
        self.shake_song(song, "Build a bigger finish", Song::build_finish)
    }

    /// `shake` run on song `song`; where it changed it. Refused, the song as
    /// it was, when it would be longer than a file may hold.
    fn shake_song<T>(
        &mut self,
        song: Option<usize>,
        description: &str,
        shake: impl FnOnce(&mut Song) -> Option<T>,
    ) -> Result<Option<T>, String> {
        let mut place = None;
        self.arrange_song(song, description.to_owned(), |song| place = shake(song))?;
        Ok(place)
    }

    /// `edit` of song `song`'s clips or measures, its loop then at the end of
    /// its last clip; whether it changed the song. Refused, the song as it
    /// was, when it makes it longer than a file may hold.
    fn arrange_song(
        &mut self,
        song: Option<usize>,
        description: String,
        edit: impl FnOnce(&mut Song),
    ) -> Result<bool, String> {
        let Some(s) = self.song_index(song) else { return Ok(false) };
        let before = self.revision;
        let mut is_too_long = false;
        self.edit_songs(description, None, |songs| {
            let kept = songs[s].clone();
            edit(&mut songs[s]);
            is_too_long = songs[s].content_measures() > MAX_LOADED_MEASURES;
            if is_too_long {
                songs[s] = kept;
            } else if songs[s] != kept {
                follow_content(&mut songs[s]);
            }
        });
        if is_too_long { Err(past_longest_song()) } else { Ok(self.revision != before) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    fn editor() -> Editor {
        let json = r#"{"songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2}]}],
            "patterns":[{"name":"a"}]}"#;
        Editor::new(Library::parse(json).unwrap().0)
    }

    #[test]
    fn a_song_is_duplicated_arranged_and_undone() {
        let mut e = editor();
        assert_eq!(e.duplicate_song(None), Ok(1));
        let copy = &e.library().songs[1];
        assert_eq!((copy.name.as_str(), copy.id != e.library().songs[0].id), ("s copy", true));
        assert_eq!(e.insert_song_measures(None, 1, 1), Ok(true));
        assert_eq!(e.library().songs[1].loop_measures, Some(3.0));
        assert_eq!(e.split_song_clip(None, 0, 0), Ok(false), "not inside the clip");
        assert!(e.toggle_song_row(None, "a", Switch::Mute));
        e.undo();
        e.undo();
        e.undo();
        assert_eq!(e.library().songs.len(), 1);
    }

    #[test]
    fn a_shake_is_one_undo_step_and_nothing_when_it_finds_nothing() {
        let mut e = editor();
        let written = e.library().songs.clone();
        let mut rng = Rng::new(1);
        assert_eq!(e.swap_song_parts(None, &mut rng), Ok(None), "a single part");
        assert_eq!(e.history().undo_len(), 0);
        assert_eq!(e.build_song_finish(None), Ok(Some(1..2)));
        assert_eq!(e.history().undo_len(), 1);
        e.undo();
        assert_eq!(e.library().songs, written);
    }

    #[test]
    fn a_shake_of_a_song_too_long_is_refused_and_says_why() {
        let json = r#"{"songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2}]}],
            "patterns":[{"name":"a"}]}"#;
        let mut library = Library::parse(json).unwrap().0;
        library.songs[0].clips[0].length_measures = MAX_LOADED_MEASURES + 1.0;
        let mut e = Editor::new(library);
        let written = e.library().songs.clone();
        assert_eq!(e.build_song_finish(None), Err(past_longest_song()));
        assert_eq!(e.library().songs, written, "the song as it was");
    }

    #[test]
    fn a_second_copy_takes_a_free_name() {
        let mut e = editor();
        assert_eq!(e.duplicate_song(Some(0)), Ok(1));
        assert_eq!(e.duplicate_song(Some(0)), Ok(2));
        let names: Vec<&str> = e.library().songs.iter().map(|song| song.name.as_str()).collect();
        assert_eq!(names, ["s", "s copy", "s copy 2"]);
    }
}

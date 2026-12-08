//! A song copied whole, its measures inserted, deleted and repeated, a clip
//! split and a row muted or soloed, each one undo step.

use std::collections::HashSet;

use ordrumbox_core::ids::{slugify, unique_id};
use ordrumbox_core::{RowSwitch, Song};

use super::{Editor, follow_content};

impl Editor {
    /// A copy of song `song` (else the selected one) added after the others,
    /// named after it, and selected; its index.
    pub fn duplicate_song(&mut self, song: Option<usize>) -> Result<usize, String> {
        let s = self.require_song(song)?;
        let mut copy = self.library.songs[s].clone();
        copy.name = self.free_song_name_from(&format!("{} copy", copy.name));
        let mut taken: HashSet<String> = self.library.songs.iter().map(|s| s.id.clone()).collect();
        copy.id = unique_id(&slugify(&copy.name), Song::ID_FALLBACK, &mut taken);
        let index = self.library.songs.len();
        let desc = format!("Duplicate song \"{}\"", self.library.songs[s].name);
        self.edit_songs(desc, Some((s, index)), |songs| songs.push(copy));
        self.selected_song = index;
        Ok(index)
    }

    /// `count` empty measures inserted at measure `at` ([`Song::insert_measures`]);
    /// whether that changed the song.
    pub fn insert_song_measures(&mut self, song: Option<usize>, at: u32, count: u32) -> bool {
        let desc = format!("Insert measures at {}", u64::from(at) + 1);
        self.arrange_song(song, desc, |song| song.insert_measures(at, count))
    }

    /// Measures `first..end` deleted ([`Song::delete_measures`]); whether that
    /// changed the song.
    pub fn delete_song_measures(&mut self, song: Option<usize>, first: u32, end: u32) -> bool {
        let desc = format!("Delete measures from {}", u64::from(first) + 1);
        self.arrange_song(song, desc, |song| song.delete_measures(first, end))
    }

    /// Measures `first..end` repeated after themselves
    /// ([`Song::repeat_measures`]); whether that changed the song.
    pub fn repeat_song_measures(&mut self, song: Option<usize>, first: u32, end: u32) -> bool {
        let desc = format!("Repeat measures from {}", u64::from(first) + 1);
        self.arrange_song(song, desc, |song| song.repeat_measures(first, end))
    }

    /// Clip `index` split at measure `measure`; whether it is inside it.
    pub fn split_song_clip(&mut self, song: Option<usize>, index: usize, measure: u32) -> bool {
        let desc = format!("Split a clip at measure {}", u64::from(measure) + 1);
        self.arrange_song(song, desc, |song| {
            song.split_clip(index, measure);
        })
    }

    /// The mute or the solo of the row of pattern `id` switched; whether there
    /// was a song. The clips stay, and so does the song's length.
    pub fn toggle_song_row(&mut self, song: Option<usize>, id: &str, switch: RowSwitch) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let name = match switch {
            RowSwitch::Mute => "Mute",
            RowSwitch::Solo => "Solo",
        };
        self.edit_songs(format!("{name} the row \"{id}\""), None, |songs| songs[s].toggle_row(id, switch));
        true
    }

    /// `edit` of song `song`'s clips or measures, its loop then at the end of
    /// its last clip; whether it changed the song.
    fn arrange_song(&mut self, song: Option<usize>, desc: String, edit: impl FnOnce(&mut Song)) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let before = self.revision;
        self.edit_songs(desc, None, |songs| {
            let kept = songs[s].clone();
            edit(&mut songs[s]);
            if songs[s] != kept {
                follow_content(&mut songs[s]);
            }
        });
        self.revision != before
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
        assert!(e.insert_song_measures(None, 1, 1));
        assert_eq!(e.library().songs[1].loop_measures, Some(3.0));
        assert!(!e.split_song_clip(None, 0, 0), "not inside the clip");
        assert!(e.toggle_song_row(None, "a", RowSwitch::Mute));
        e.undo();
        e.undo();
        e.undo();
        assert_eq!(e.library().songs.len(), 1);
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

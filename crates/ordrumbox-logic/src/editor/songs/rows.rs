//! The order of a song's rows, its own: moving one leaves the library, and
//! the other songs, as they are.

use crate::editor::Editor;

impl Editor {
    /// The rows of song `song` (else the selected one) put in the order of
    /// the pattern ids `order`, one undo step; whether that changed it.
    pub fn set_song_row_order(&mut self, song: Option<usize>, order: Vec<String>) -> bool {
        let Some(s) = self.song_index(song).filter(|&s| self.library.songs[s].row_order != order) else {
            return false;
        };
        let description = format!("Move a row of \"{}\"", self.library.songs[s].name);
        self.edit_songs(description, None, |songs| songs[s].row_order = order);
        true
    }
}

//! What plays when the library's patterns or songs change places or leave
//! it: the indices the controller holds follow the item they designate.

use ordrumbox_core::num::moved_index;

use super::{Controller, Mode};

impl Controller {
    /// Pattern `p` left the library: the later ones move down one. Playback
    /// stops when `p` plays or is the one to play next.
    pub fn remove_pattern(&mut self, p: usize) {
        let Mode::Pattern(selected) = self.mode else { return };
        if selected == p || self.pass_patterns.iter().any(|(_, q)| *q == p) {
            self.stop();
            self.pass_patterns.clear();
            return;
        }
        self.follow_patterns(|q| if q > p { q - 1 } else { q });
    }

    /// Pattern `from` of the library moved to index `to`: the pattern
    /// playing, and the one to play next, stay the same ones.
    pub fn move_pattern(&mut self, from: usize, to: usize) {
        if let Mode::Pattern(_) = self.mode {
            self.follow_patterns(|q| moved_index(q, from, to));
        }
    }

    /// Song `s` left the library: the later ones move down one. Playback
    /// stops when `s` plays.
    pub fn remove_song(&mut self, s: usize) {
        let Mode::Song(selected) = self.mode else { return };
        if selected == s {
            self.stop();
        } else if selected > s {
            self.mode = Mode::Song(selected - 1);
        }
    }

    /// The song that plays is at index `s` of the library now (an undo put
    /// one before it back).
    pub fn follow_song(&mut self, s: usize) {
        if let Mode::Song(_) = self.mode {
            self.mode = Mode::Song(s);
        }
    }

    /// Every pattern index held (the one to play, and each posted pass's) mapped by `new_index`.
    fn follow_patterns(&mut self, new_index: impl Fn(usize) -> usize) {
        if let Mode::Pattern(selected) = self.mode {
            self.mode = Mode::Pattern(new_index(selected));
        }
        for (_, q) in &mut self.pass_patterns {
            *q = new_index(*q);
        }
    }
}

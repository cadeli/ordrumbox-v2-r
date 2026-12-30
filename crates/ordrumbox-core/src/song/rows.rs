//! The rows of a song muted and soloed: a row is every clip of one pattern.

use super::{Song, SongClip};
use crate::Switch;
use crate::switch::is_silenced;

impl Song {
    /// Whether `switch` of the row of pattern `id` is on.
    #[must_use]
    pub fn is_row_switched(&self, id: &str, switch: Switch) -> bool {
        let ids = match switch {
            Switch::Mute => &self.muted_rows,
            Switch::Solo => &self.solo_rows,
        };
        ids.iter().any(|row| row == id)
    }

    /// Switch `switch` of the row of pattern `id`: on when it was off.
    pub fn toggle_row(&mut self, id: &str, switch: Switch) {
        let ids = match switch {
            Switch::Mute => &mut self.muted_rows,
            Switch::Solo => &mut self.solo_rows,
        };
        let before = ids.len();
        ids.retain(|row| row != id);
        if ids.len() == before {
            ids.push(id.to_owned());
        }
    }

    /// Whether the clips of pattern `id` do not play: while a row with clips
    /// is soloed, every row that is not; else a muted one.
    #[must_use]
    pub fn is_row_silent(&self, id: &str) -> bool {
        self.is_silent_beside(id, self.is_any_row_soloed())
    }

    /// The clips that play, with their index: those of no silent row.
    pub fn heard_clips(&self) -> impl Iterator<Item = (usize, &SongClip)> {
        let is_any_solo = self.is_any_row_soloed();
        self.clips.iter().enumerate().filter(move |(_, clip)| !self.is_silent_beside(&clip.pattern_id, is_any_solo))
    }

    /// Whether a row with clips is soloed.
    fn is_any_row_soloed(&self) -> bool {
        // Most songs solo no row: their clips are not gone through.
        !self.solo_rows.is_empty() && self.clips.iter().any(|clip| self.is_row_switched(&clip.pattern_id, Switch::Solo))
    }

    /// Whether the row of pattern `id` is silent, some row being soloed or not.
    fn is_silent_beside(&self, id: &str, is_any_solo: bool) -> bool {
        is_silenced(self.is_row_switched(id, Switch::Mute), self.is_row_switched(id, Switch::Solo), is_any_solo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn song(raw: &str) -> Song {
        let known = ["a", "b"].map(String::from).into_iter().collect();
        Song::from_json(&json::parse(raw).unwrap(), &known, "s", &mut Vec::new()).unwrap().0
    }

    #[test]
    fn a_solo_silences_the_other_rows_and_a_mute_its_own() {
        let mut s = song(r#"{"clips":[{"pattern":"a"},{"pattern":"b"}],"mutedRows":["a"]}"#);
        let silent = |s: &Song| {
            let heard: Vec<usize> = s.heard_clips().map(|(i, _)| i).collect();
            let silent = ["a", "b"].map(|id| s.is_row_silent(id));
            assert_eq!([0, 1].map(|i| !heard.contains(&i)), silent, "a clip is heard as its row is");
            silent
        };
        assert_eq!(silent(&s), [true, false]);
        s.toggle_row("a", Switch::Solo);
        assert_eq!(silent(&s), [false, true], "a soloed row plays, muted or not");
        s.toggle_row("a", Switch::Solo);
        s.toggle_row("a", Switch::Mute);
        assert_eq!(silent(&s), [false, false]);
        // A solo left by a row without clips silences nothing.
        s.toggle_row("gone", Switch::Solo);
        assert_eq!(silent(&s), [false, false]);
    }

    #[test]
    fn the_switches_are_saved_only_when_set() {
        let mut s = song(r#"{"name":"s"}"#);
        assert!(!s.to_json().to_json().contains("Rows"));
        s.toggle_row("b", Switch::Mute);
        s.toggle_row("a", Switch::Solo);
        let again = Song::from_json(&s.to_json(), &Default::default(), "s", &mut Vec::new()).unwrap().0;
        assert_eq!((again.muted_rows, again.solo_rows), (s.muted_rows, s.solo_rows));
    }
}

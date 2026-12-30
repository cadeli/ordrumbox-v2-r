//! The rows of a song muted and soloed: a row is every clip of one pattern.

use super::Song;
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
        let is_any_solo = self.clips.iter().any(|clip| self.is_row_switched(&clip.pattern_id, Switch::Solo));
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
        let silent = |s: &Song| ["a", "b"].map(|id| s.is_row_silent(id));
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

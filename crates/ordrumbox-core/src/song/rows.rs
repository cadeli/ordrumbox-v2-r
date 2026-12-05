//! The rows of a song muted and soloed: a row is every clip of one pattern.

use super::Song;

/// A switch of a song's row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowSwitch {
    Mute,
    Solo,
}

impl Song {
    /// Whether `switch` of the row of pattern `id` is on.
    #[must_use]
    pub fn is_row_switched(&self, id: &str, switch: RowSwitch) -> bool {
        let ids = match switch {
            RowSwitch::Mute => &self.muted_rows,
            RowSwitch::Solo => &self.solo_rows,
        };
        ids.iter().any(|row| row == id)
    }

    /// Switch `switch` of the row of pattern `id`: on when it was off.
    pub fn toggle_row(&mut self, id: &str, switch: RowSwitch) {
        let ids = match switch {
            RowSwitch::Mute => &mut self.muted_rows,
            RowSwitch::Solo => &mut self.solo_rows,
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
        let is_any_solo = self.clips.iter().any(|clip| self.is_row_switched(&clip.pattern_id, RowSwitch::Solo));
        if is_any_solo { !self.is_row_switched(id, RowSwitch::Solo) } else { self.is_row_switched(id, RowSwitch::Mute) }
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
        s.toggle_row("a", RowSwitch::Solo);
        assert_eq!(silent(&s), [false, true], "a soloed row plays, muted or not");
        s.toggle_row("a", RowSwitch::Solo);
        s.toggle_row("a", RowSwitch::Mute);
        assert_eq!(silent(&s), [false, false]);
        // A solo left by a row without clips silences nothing.
        s.toggle_row("gone", RowSwitch::Solo);
        assert_eq!(silent(&s), [false, false]);
    }

    #[test]
    fn the_switches_are_saved_only_when_set() {
        let mut s = song(r#"{"name":"s"}"#);
        assert!(!s.to_json().to_json().contains("Rows"));
        s.toggle_row("b", RowSwitch::Mute);
        s.toggle_row("a", RowSwitch::Solo);
        let again = Song::from_json(&s.to_json(), &Default::default(), "s", &mut Vec::new()).unwrap().0;
        assert_eq!((again.muted_rows, again.solo_rows), (s.muted_rows, s.solo_rows));
    }
}

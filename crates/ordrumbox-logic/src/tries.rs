//! The tries of a pattern: what each generation found and left behind, a few
//! places per pattern, to go back to one. The oldest leaves its place to the
//! newest, unless it is kept. They last as long as the library is open.

use ordrumbox_core::{Pattern, Track};
use std::collections::HashMap;

/// The places a pattern has for its tries.
pub const TRY_COUNT: usize = 7;

/// A pattern as it was, and the library's tempo then.
#[derive(Debug, Clone, PartialEq)]
pub struct Try {
    pattern: Pattern,
    bpm: f64,
    /// Never replaced by a newer one.
    is_kept: bool,
    /// The larger, the newer.
    age: u64,
}

impl Try {
    #[must_use]
    pub const fn pattern(&self) -> &Pattern {
        &self.pattern
    }

    #[must_use]
    pub const fn bpm(&self) -> f64 {
        self.bpm
    }

    #[must_use]
    pub const fn is_kept(&self) -> bool {
        self.is_kept
    }

    /// Whether `pattern` plays its notes, whatever else was set since (a
    /// volume, a sound, the settings of the next generation).
    #[must_use]
    pub fn has_notes_of(&self, pattern: &Pattern) -> bool {
        let same = |(a, b): (&Track, &Track)| {
            (a.name == b.name && a.steps_per_beat == b.steps_per_beat && a.loop_steps == b.loop_steps)
                && a.notes == b.notes
        };
        self.pattern.beat_count == pattern.beat_count
            && self.pattern.tracks.len() == pattern.tracks.len()
            && self.pattern.tracks.iter().zip(&pattern.tracks).all(same)
    }
}

/// What keeping the pattern shown came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keeping {
    Kept,
    /// It was kept: its place can go to a newer one again.
    LetGo,
    /// It has no note.
    Empty,
    /// Every place holds a kept try.
    Full,
}

/// A pattern's places, each keeping its place as the others come and go.
type Places = [Option<Try>; TRY_COUNT];

/// The tries of every pattern, by its id.
#[derive(Debug, Default)]
pub struct Tries {
    places: HashMap<String, Places>,
    /// The age of the next try.
    next_age: u64,
}

impl Tries {
    /// The tries of the pattern `id`, by place.
    #[must_use]
    pub fn of(&self, id: &str) -> &[Option<Try>] {
        self.places.get(id).map_or(&[const { None }; TRY_COUNT], |places| places)
    }

    /// The place of the try that has the notes of `pattern`.
    #[must_use]
    pub fn place_of(&self, pattern: &Pattern) -> Option<usize> {
        self.of(&pattern.id).iter().position(|place| place.as_ref().is_some_and(|t| t.has_notes_of(pattern)))
    }

    /// `pattern` as it is now, at `bpm`, among its tries; its place. A try
    /// with the same notes takes its settings instead, unless it is kept.
    /// `None` without a note, or when every place is kept.
    pub(crate) fn add(&mut self, pattern: &Pattern, bpm: f64) -> Option<usize> {
        if pattern.tracks.iter().all(|t| t.notes.is_empty()) {
            return None;
        }
        let known = self.place_of(pattern);
        let places = self.places.entry(pattern.id.clone()).or_default();
        let place = known.or_else(|| free_place(places))?;
        if places[place].as_ref().is_some_and(|t| t.is_kept) {
            return Some(place);
        }
        // Its own age when it was there: seen again is not newer.
        let known_age = known.and_then(|known| places[known].as_ref()).map(|t| t.age);
        let age = known_age.unwrap_or(self.next_age);
        self.next_age += 1;
        places[place] = Some(Try { pattern: pattern.clone(), bpm, is_kept: false, age });
        Some(place)
    }

    /// Keep `pattern` as it is now, at `bpm`, or let it go when it is kept.
    pub(crate) fn toggle_kept(&mut self, pattern: &Pattern, bpm: f64) -> Keeping {
        if pattern.tracks.iter().all(|t| t.notes.is_empty()) {
            return Keeping::Empty;
        }
        let Some(place) = self.add(pattern, bpm) else { return Keeping::Full };
        let places = self.places.get_mut(&pattern.id);
        let Some(kept) = places.and_then(|places| places[place].as_mut()) else { return Keeping::Full };
        kept.is_kept = !kept.is_kept;
        if kept.is_kept { Keeping::Kept } else { Keeping::LetGo }
    }

    /// The patterns of `after` that are not in `before` begin without a try,
    /// whatever pattern, now gone, had their id.
    pub(crate) fn forget_new(&mut self, before: &[Pattern], after: &[Pattern]) {
        for added in after.iter().filter(|p| !before.iter().any(|b| b.id == p.id)) {
            self.places.remove(&added.id);
        }
    }

    /// Every try, the library being another one.
    pub(crate) fn clear(&mut self) {
        self.places.clear();
    }
}

/// The first empty place, else that of the oldest try not kept.
fn free_place(places: &Places) -> Option<usize> {
    let age_of = |place: &Option<Try>| place.as_ref().map_or(Some(None), |t| (!t.is_kept).then_some(Some(t.age)));
    places.iter().enumerate().filter_map(|(i, place)| Some((age_of(place)?, i))).min().map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Note;

    /// A pattern of one track with a note on beat `beat`.
    fn pattern(beat: i32) -> Pattern {
        let track = Track { notes: vec![Note { beat, ..Note::default() }], ..Track::default() };
        Pattern { id: "p".into(), tracks: vec![track], ..Pattern::default() }
    }

    fn beats(tries: &Tries) -> Vec<Option<i32>> {
        tries.of("p").iter().map(|t| t.as_ref().map(|t| t.pattern.tracks[0].notes[0].beat)).collect()
    }

    #[test]
    fn the_newest_takes_the_place_of_the_oldest_not_kept() {
        let mut tries = Tries::default();
        assert_eq!(tries.of("p").len(), TRY_COUNT);
        for beat in 0..7 {
            assert_eq!(tries.add(&pattern(beat), 120.0), usize::try_from(beat).ok());
        }
        assert_eq!(tries.toggle_kept(&pattern(0), 120.0), Keeping::Kept);
        let kept: Vec<bool> = tries.of("p").iter().flatten().map(Try::is_kept).collect();
        assert_eq!(kept, [true, false, false, false, false, false, false]);
        assert_eq!(tries.add(&pattern(7), 120.0), Some(1), "0 is kept: the next oldest goes");
        assert_eq!(beats(&tries), [0, 7, 2, 3, 4, 5, 6].map(Some));
        assert_eq!(tries.toggle_kept(&pattern(0), 120.0), Keeping::LetGo);
        assert_eq!(tries.add(&pattern(8), 120.0), Some(0));
    }

    #[test]
    fn the_same_notes_are_the_same_try_with_the_last_settings() {
        let mut tries = Tries::default();
        let mut louder = pattern(1);
        louder.tracks[0].volume = 0.25;
        tries.add(&pattern(1), 120.0);
        assert_eq!(tries.add(&louder, 120.0), Some(0));
        assert_eq!(tries.of("p")[0].as_ref().unwrap().pattern.tracks[0].volume, 0.25);
        assert_eq!(tries.toggle_kept(&louder, 120.0), Keeping::Kept);
        tries.add(&pattern(1), 120.0);
        assert_eq!(tries.of("p")[0].as_ref().unwrap().pattern.tracks[0].volume, 0.25, "kept as it was");
        assert_eq!(beats(&tries).iter().flatten().count(), 1);
    }

    #[test]
    fn nothing_goes_when_all_are_kept_and_an_empty_pattern_is_no_try() {
        let mut tries = Tries::default();
        for beat in 0..7 {
            assert_eq!(tries.toggle_kept(&pattern(beat), 120.0), Keeping::Kept);
        }
        assert_eq!(tries.add(&pattern(7), 120.0), None);
        assert_eq!(tries.toggle_kept(&pattern(7), 120.0), Keeping::Full);
        let empty = Pattern { id: "q".into(), ..Pattern::default() };
        assert_eq!((tries.add(&empty, 120.0), tries.toggle_kept(&empty, 120.0)), (None, Keeping::Empty));
        tries.forget_new(&[], &[pattern(0)]);
        assert_eq!(beats(&tries), [None; TRY_COUNT]);
    }
}

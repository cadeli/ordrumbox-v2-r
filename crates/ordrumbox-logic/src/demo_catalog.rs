//! The demo catalog: the factory's demos, one library per style, browsed by
//! style and copied into the user's library one song, one pattern, or all its
//! patterns at a time.

use ordrumbox_core::json::Value;
use ordrumbox_core::{Library, Pattern};

/// The demos of one style: its name and description (the library's `info`),
/// and its songs and patterns.
#[derive(Debug, Clone, PartialEq)]
pub struct DemoStyle {
    name: String,
    description: String,
    library: Library,
}

/// A demo of a style: one of its songs or one of its patterns, by index,
/// or all its patterns at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoItem {
    Song(usize),
    Pattern(usize),
    AllPatterns,
}

/// The name of the item that copies all the patterns of a style.
pub const ALL_PATTERNS_NAME: &str = "All patterns";

/// Where a copied demo is in the user's library: its song, or its pattern
/// (for all the patterns, the first of them), by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiedPlace {
    Song(usize),
    Pattern(usize),
}

/// What [`copy_demo`] did: where the song or pattern is in the user's
/// library, and the patterns it added there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Copied {
    pub place: CopiedPlace,
    /// The patterns added, a song's included.
    pub added_pattern_count: usize,
    /// The library already held it (same id), all of it for all the
    /// patterns: nothing of it was copied.
    pub was_there: bool,
}

impl DemoStyle {
    /// The style a demo `library` file holds; `fallback` names it when its
    /// `info` has no name.
    #[must_use]
    pub fn new(library: Library, fallback: &str) -> Self {
        let text = |key: &str| library.info.get(key).and_then(Value::as_str).map(str::to_owned);
        let name = text("name").unwrap_or_else(|| fallback.to_owned());
        let description = text("description").unwrap_or_default();
        Self { name, description, library }
    }

    /// The style's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What the style is, in a sentence or two (may be empty).
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The demo library: the style's songs and patterns.
    #[must_use]
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// How many demos it has: its songs, all its patterns (when it has more
    /// than one) and each of them.
    #[must_use]
    pub fn item_count(&self) -> usize {
        self.library.songs.len() + self.all_patterns_count() + self.library.patterns.len()
    }

    /// Whether it lists [`DemoItem::AllPatterns`]: 1 when it has more than
    /// one pattern, else 0.
    fn all_patterns_count(&self) -> usize {
        usize::from(self.library.patterns.len() > 1)
    }

    /// Its demo at `index` as the browser lists them: the songs, all the
    /// patterns, then each pattern; `None` past the last.
    #[must_use]
    pub fn item(&self, index: usize) -> Option<DemoItem> {
        let Some(rest) = index.checked_sub(self.library.songs.len()) else { return Some(DemoItem::Song(index)) };
        let all = self.all_patterns_count();
        if rest < all {
            return Some(DemoItem::AllPatterns);
        }
        let p = rest - all;
        (p < self.library.patterns.len()).then_some(DemoItem::Pattern(p))
    }

    /// The name of `item`: a song's name (which may be empty), a pattern's
    /// display name; empty for an item it does not have.
    #[must_use]
    pub fn item_name(&self, item: DemoItem) -> &str {
        match item {
            DemoItem::Song(s) => self.library.songs.get(s).map_or("", |song| song.name.as_str()),
            DemoItem::Pattern(p) => self.library.patterns.get(p).map_or("", Pattern::display_name),
            DemoItem::AllPatterns => ALL_PATTERNS_NAME,
        }
    }

    /// The description of `item`; empty for an item it does not have.
    #[must_use]
    pub fn item_description(&self, item: DemoItem) -> &str {
        match item {
            DemoItem::Song(s) => self.library.songs.get(s).map_or("", |song| song.description.as_str()),
            DemoItem::Pattern(p) => self.library.patterns.get(p).map_or("", |pattern| pattern.description.as_str()),
            DemoItem::AllPatterns => "Every pattern of the style, added to your library at once.",
        }
    }
}

/// Copy `item` of `style` into `library`: a song with the patterns it plays
/// that `library` lacks, a pattern, or all the patterns `library` lacks. What `library` already holds under
/// the same id is kept, never replaced (the user may have changed it).
/// `None` for an item `style` does not have.
pub fn copy_demo(library: &mut Library, style: &Library, item: DemoItem) -> Option<Copied> {
    match item {
        DemoItem::Song(s) => {
            let song = style.songs.get(s)?;
            if let Some(index) = library.song_index(&song.id) {
                return Some(Copied { place: CopiedPlace::Song(index), added_pattern_count: 0, was_there: true });
            }
            let added_pattern_count = library.add_song_from(song, style).len();
            let place = CopiedPlace::Song(library.songs.len() - 1);
            Some(Copied { place, added_pattern_count, was_there: false })
        }
        DemoItem::Pattern(p) => {
            let pattern = style.patterns.get(p)?;
            if let Some(index) = library.pattern_index(&pattern.id) {
                return Some(Copied { place: CopiedPlace::Pattern(index), added_pattern_count: 0, was_there: true });
            }
            library.patterns.push(pattern.clone());
            let place = CopiedPlace::Pattern(library.patterns.len() - 1);
            Some(Copied { place, added_pattern_count: 1, was_there: false })
        }
        DemoItem::AllPatterns => {
            let first = style.patterns.first()?;
            let before = library.patterns.len();
            for pattern in &style.patterns {
                if library.pattern_index(&pattern.id).is_none() {
                    library.patterns.push(pattern.clone());
                }
            }
            let added_pattern_count = library.patterns.len() - before;
            let index = library.pattern_index(&first.id)?;
            Some(Copied {
                place: CopiedPlace::Pattern(index),
                added_pattern_count,
                was_there: added_pattern_count == 0,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(text: &str) -> Library {
        Library::parse(text).expect("a library").0
    }

    const STYLE: &str = r#"{"info":{"name":"Funk","description":"Grooves."},
        "patterns":[{"id":"a","name":"A","description":"The A."},{"id":"b","name":"B"},{"id":"c"}],
        "songs":[{"id":"s","name":"S","description":"The song.","clips":[
            {"patternId":"a","startMeasure":0,"measureCount":1},{"patternId":"b","startMeasure":1,"measureCount":1},
            {"patternId":"a","startMeasure":2,"measureCount":1}]}]}"#;

    #[test]
    fn a_style_lists_its_songs_then_its_patterns() {
        let style = DemoStyle::new(library(STYLE), "funk");
        assert_eq!((style.name(), style.description()), ("Funk", "Grooves."));
        assert_eq!((style.item(0), style.item(2)), (Some(DemoItem::Song(0)), Some(DemoItem::Pattern(0))));
        let names: Vec<&str> = (0..5).filter_map(|i| style.item(i)).map(|i| style.item_name(i)).collect();
        assert_eq!(names, ["S", ALL_PATTERNS_NAME, "A", "B", "c"], "a pattern without a name shows its id");
        assert_eq!(style.item_description(DemoItem::Song(0)), "The song.");
        assert_eq!(style.item_description(DemoItem::Pattern(0)), "The A.");
        assert_eq!(style.item_name(DemoItem::Pattern(9)), "");
    }

    #[test]
    fn all_the_patterns_are_listed_after_the_songs_when_there_are_several() {
        let style = DemoStyle::new(library(STYLE), "funk");
        assert_eq!(style.item_count(), 5);
        assert_eq!(style.item(1), Some(DemoItem::AllPatterns));
        assert_eq!(
            (style.item(2), style.item(4), style.item(5)),
            (Some(DemoItem::Pattern(0)), Some(DemoItem::Pattern(2)), None)
        );
        assert_eq!(style.item_name(DemoItem::AllPatterns), ALL_PATTERNS_NAME);
        let single = DemoStyle::new(library(r#"{"patterns":[{"id":"a"}]}"#), "one");
        assert_eq!((single.item_count(), single.item(0)), (1, Some(DemoItem::Pattern(0))), "one pattern: no need");
    }

    #[test]
    fn all_the_patterns_bring_those_the_library_lacks() {
        let style = library(STYLE);
        let mut mine = library(r#"{"patterns":[{"id":"x"},{"id":"b","name":"My B"}]}"#);
        let copied = copy_demo(&mut mine, &style, DemoItem::AllPatterns).unwrap();
        assert_eq!(copied, Copied { place: CopiedPlace::Pattern(2), added_pattern_count: 2, was_there: false });
        let ids: Vec<&str> = mine.patterns.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["x", "b", "a", "c"]);
        assert_eq!(mine.pattern("b").and_then(|p| p.name.as_deref()), Some("My B"), "the user's B is kept");
        let again = copy_demo(&mut mine, &style, DemoItem::AllPatterns).unwrap();
        assert_eq!(again, Copied { place: CopiedPlace::Pattern(2), added_pattern_count: 0, was_there: true });
        assert_eq!(copy_demo(&mut mine, &library(r#"{"patterns":[]}"#), DemoItem::AllPatterns), None);
    }

    #[test]
    fn a_style_without_a_name_takes_the_fallback() {
        assert_eq!(DemoStyle::new(library(r#"{"patterns":[]}"#), "rock_pop").name(), "rock_pop");
    }

    #[test]
    fn a_song_brings_the_patterns_it_plays_once_each() {
        let style = library(STYLE);
        let mut mine = library(r#"{"patterns":[{"id":"x"}]}"#);
        let copied = copy_demo(&mut mine, &style, DemoItem::Song(0)).unwrap();
        assert_eq!(copied, Copied { place: CopiedPlace::Song(0), added_pattern_count: 2, was_there: false });
        let ids: Vec<&str> = mine.patterns.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["x", "a", "b"], "c is not played by the song");
    }

    #[test]
    fn what_the_library_holds_is_kept() {
        let style = library(STYLE);
        let mut mine = library(r#"{"patterns":[{"id":"x"},{"id":"a","name":"My A"}]}"#);
        let copied = copy_demo(&mut mine, &style, DemoItem::Pattern(0)).unwrap();
        assert_eq!(copied, Copied { place: CopiedPlace::Pattern(1), added_pattern_count: 0, was_there: true });
        copy_demo(&mut mine, &style, DemoItem::Song(0)).unwrap();
        assert_eq!(mine.pattern("a").and_then(|p| p.name.as_deref()), Some("My A"), "the user's A is kept");
        let again = copy_demo(&mut mine, &style, DemoItem::Song(0)).unwrap();
        assert_eq!(again, Copied { place: CopiedPlace::Song(0), added_pattern_count: 0, was_there: true });
        assert_eq!(mine.songs.len(), 1);
    }

    #[test]
    fn a_pattern_is_added_at_the_end() {
        let style = library(STYLE);
        let mut mine = library(r#"{"patterns":[{"id":"x"}]}"#);
        let copied = copy_demo(&mut mine, &style, DemoItem::Pattern(2)).unwrap();
        assert_eq!(copied, Copied { place: CopiedPlace::Pattern(1), added_pattern_count: 1, was_there: false });
        assert_eq!(copy_demo(&mut mine, &style, DemoItem::Pattern(3)), None);
    }
}

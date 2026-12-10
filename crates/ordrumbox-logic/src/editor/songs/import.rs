//! A song of a song file (File > Export song) added to the library with the
//! patterns it plays, one undo step: the library keeps all it has.

use std::collections::{HashMap, HashSet};

use ordrumbox_core::ids::{slugify, unique_id};
use ordrumbox_core::json::Object;
use ordrumbox_core::{Library, Pattern, Song};

use super::super::Editor;
use super::super::names::free_pattern_name_in;

/// What [`Editor::import_song`] added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedSong {
    /// Its index among the songs; it is selected.
    pub song_index: usize,
    /// Its name in the library: numbered when another song had it.
    pub name: String,
    /// The patterns added; one the library holds as it is, same id and
    /// content, is played from there.
    pub added_pattern_count: usize,
    /// The patterns renamed because the library has another of that name:
    /// the name in the file, then the one given.
    pub renamed: Vec<(String, String)>,
}

impl Editor {
    /// The first song of `file` added after the others, with the patterns it
    /// plays, and selected: one undo step. A pattern the library has under
    /// the same id with other notes is added under a new id, and one whose
    /// name is taken under a numbered name; the song plays them. `synths`:
    /// the library's own synth presets after the import (`None`: unchanged).
    pub fn import_song(&mut self, file: &Library, synths: Option<Object>) -> Result<ImportedSong, String> {
        let source = file.songs.first().ok_or("no song in the file")?;
        let mut library = self.library.clone();
        let mut new_ids = HashMap::new();
        let mut renamed = Vec::new();
        let before = library.patterns.len();
        for pattern in file.patterns.iter().filter(|p| source.clips.iter().any(|c| c.pattern_id == p.id)) {
            if library.pattern(&pattern.id) == Some(pattern) {
                continue;
            }
            let mut copy = pattern.clone();
            let name = pattern.display_name();
            let free = free_pattern_name_in(&library.patterns, name);
            if free != name {
                renamed.push((name.to_owned(), free.clone()));
                copy.name = Some(free);
            }
            let mut taken: HashSet<String> = library.patterns.iter().map(|p| p.id.clone()).collect();
            copy.id = unique_id(&pattern.id, Pattern::ID_FALLBACK, &mut taken);
            if copy.id != pattern.id {
                new_ids.insert(pattern.id.clone(), copy.id.clone());
            }
            library.patterns.push(copy);
        }
        let mut song = source.clone();
        retarget(&mut song, &new_ids);
        song.name = self.free_song_name_from(&song.name);
        let mut taken: HashSet<String> = library.songs.iter().map(|s| s.id.clone()).collect();
        song.id = unique_id(&slugify(&song.name), Song::ID_FALLBACK, &mut taken);
        let name = song.name.clone();
        let added_pattern_count = library.patterns.len() - before;
        library.songs.push(song);
        let song_index = library.songs.len() - 1;
        if synths.is_some() {
            library.synths = synths;
        }
        self.replace_library(library, song_index, &format!("Import song \"{name}\""));
        Ok(ImportedSong { song_index, name, added_pattern_count, renamed })
    }
}

/// `song` playing each pattern of `new_ids` (id in the file → id given)
/// under its new id: its clips and its rows.
fn retarget(song: &mut Song, new_ids: &HashMap<String, String>) {
    let new_id = |id: &mut String| {
        if let Some(new) = new_ids.get(id.as_str()) {
            id.clone_from(new);
        }
    };
    song.clips.iter_mut().for_each(|clip| new_id(&mut clip.pattern_id));
    for rows in [&mut song.row_order, &mut song.muted_rows, &mut song.solo_rows] {
        rows.iter_mut().for_each(new_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(text: &str) -> Library {
        Library::parse(text).unwrap().0
    }

    #[test]
    fn a_song_joins_the_library_with_its_patterns_in_one_undo_step() {
        let mine = library(
            r#"{"songs":[{"name":"Verse","clips":[{"pattern":"a"}]}],
                "patterns":[{"id":"a","name":"A"},{"id":"b","name":"B","beatCount":3},{"id":"x","name":"C"}]}"#,
        );
        let file = library(
            r#"{"songs":[{"name":"verse","clips":[{"pattern":"a"},{"pattern":"b","startMeasure":1},{"pattern":"c","startMeasure":2}],
                "rowOrder":["b","a","c"],"mutedRows":["b"]}],
                "patterns":[{"id":"a","name":"A"},{"id":"b","name":"B"},{"id":"c","name":"C"}]}"#,
        );
        let mut editor = Editor::new(mine.clone());
        let imported = editor.import_song(&file, None).unwrap();
        let expected = ImportedSong {
            song_index: 1,
            name: "verse 2".into(),
            added_pattern_count: 2,
            renamed: vec![("B".into(), "B 2".into()), ("C".into(), "C 2".into())],
        };
        assert_eq!(imported, expected);
        let library = editor.library();
        let ids: Vec<_> = library.patterns.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "x", "b-2", "c"], "A, the same, is played from the library");
        let song = &library.songs[1];
        let played: Vec<_> = song.clips.iter().map(|c| c.pattern_id.as_str()).collect();
        assert_eq!(played, ["a", "b-2", "c"]);
        assert_eq!(
            (song.row_order.as_slice(), song.muted_rows.as_slice()),
            (&["b-2".into(), "a".into(), "c".into()][..], &["b-2".into()][..])
        );
        assert_eq!(editor.selected_song(), 1);
        assert_eq!(editor.history().next_undo(), Some("Import song \"verse 2\""));
        editor.undo();
        assert_eq!(*editor.library(), mine);
        assert_eq!(
            Editor::new(Library::default()).import_song(&Library::default(), None),
            Err("no song in the file".into())
        );
    }
}

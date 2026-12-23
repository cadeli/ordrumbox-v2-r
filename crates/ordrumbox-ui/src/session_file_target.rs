//! What a file dialog's answer applies to: the pattern, the song, the kit or
//! the sample selected when it opened, found again when it is answered.

use super::Session;
use crate::file_request::FileTarget;
use crate::picker::{Export, Purpose};

impl Session {
    /// What `export` writes now: the pattern shown, the selected song or
    /// kit, or the whole; `None` when there is none.
    pub(super) fn export_target(&self, export: Export) -> Option<FileTarget> {
        match export {
            Export::PatternWav | Export::PatternStems | Export::PatternMidi | Export::PatternJson => {
                self.pattern().map(|pattern| FileTarget::Pattern(pattern.id.clone()))
            }
            Export::SongWav | Export::SongStems | Export::SongMidi | Export::Song => {
                self.song().map(|song| FileTarget::Song(song.id.clone()))
            }
            Export::KitMapping | Export::KitFolder => self.kit_target(),
            Export::Project | Export::Synths | Export::Library | Export::UserData => Some(FileTarget::Whole),
        }
    }

    /// What the file picked for `purpose` goes to now: the selected kit, one
    /// of its samples, or nothing in particular.
    pub(super) fn import_target(&self, purpose: Purpose) -> FileTarget {
        let sample = match purpose {
            Purpose::ReplaceSample => self.kit_editor.sample.map(|sample| (self.kit_index, sample)),
            Purpose::ReplaceTrackSample => self.editor_track().and_then(|t| self.track_kit_sample(t)),
            _ => None,
        };
        let target = match purpose {
            Purpose::AddSample => self.kit_target(),
            // No sample selected: the file is added to the kit.
            Purpose::ReplaceSample if sample.is_none() => self.kit_target(),
            _ => sample.and_then(|(kit, sample)| self.sample_target(kit, sample)),
        };
        target.unwrap_or(FileTarget::Whole)
    }

    fn kit_target(&self) -> Option<FileTarget> {
        self.kit().map(|kit| FileTarget::Kit(kit.name.clone()))
    }

    fn sample_target(&self, kit: usize, sample: usize) -> Option<FileTarget> {
        let path = self.kits.sample(kit, sample)?.path.clone();
        Some(FileTarget::Sample { kit: self.kits.kits().get(kit)?.name.clone(), sample, path })
    }

    /// Where `target` is now: the index of its pattern, song or kit (0 for
    /// the whole); an error when it is gone.
    pub(super) fn target_index(&self, target: &FileTarget) -> Result<usize, String> {
        let library = self.editor.library();
        let (found, what) = match target {
            FileTarget::Whole => (Some(0), "library"),
            FileTarget::Pattern(id) => (library.pattern_index(id), "pattern"),
            FileTarget::Song(id) => (library.song_index(id), "song"),
            FileTarget::Kit(name) | FileTarget::Sample { kit: name, .. } => (self.kit_named(name), "kit"),
        };
        found.ok_or_else(|| format!("the {what} chosen is no longer there"))
    }

    /// The kit and the sample of `target` now; an error when it is gone, or
    /// was no sample.
    pub(super) fn target_sample(&self, target: &FileTarget) -> Result<(usize, usize), String> {
        let FileTarget::Sample { sample, path, .. } = target else {
            return Err("no sample of the kits was chosen".into());
        };
        let kit = self.target_index(target)?;
        let samples = self.kits.kits().get(kit).map_or(&[][..], |kit| &kit.samples);
        let is_it = |i: &usize| samples.get(*i).is_some_and(|s| s.path == *path);
        let found = Some(*sample).filter(is_it).or_else(|| (0..samples.len()).find(is_it));
        found.map(|sample| (kit, sample)).ok_or_else(|| "the sample chosen is no longer in its kit".into())
    }

    /// The kit called `name`: the one used, when two are.
    fn kit_named(&self, name: &str) -> Option<usize> {
        let kits = self.kits.kits();
        let is_it = |i: &usize| kits.get(*i).is_some_and(|kit| kit.name == name);
        Some(self.kit_index).filter(is_it).or_else(|| (0..kits.len()).find(is_it))
    }
}

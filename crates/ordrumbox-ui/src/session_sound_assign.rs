//! The sounds of every track of one or several patterns at once: on synth
//! presets, back on auto-assign, or on random samples. In the song panel
//! the patterns are the song's (the KIT card, the Kit menu, Shift+H, J, K).

use ordrumbox_core::json::Value;
use ordrumbox_core::{SoundChoice, Track};
use ordrumbox_engine::assign::synth_for;
use ordrumbox_logic::Editor;

use super::{NO_PATTERN, Session};
use crate::menu::Command;

impl Session {
    /// A sound assignment command, on the pattern shown, in the song panel
    /// on every pattern of the song; whether `command` is one.
    pub(super) fn run_sound_command(&mut self, command: Command) -> bool {
        let assign: fn(&mut Self, &[usize]) = match command {
            Command::ConvertToSynth => Self::convert_to_synth_presets,
            Command::AutoAssignAll => Self::auto_assign_all_tracks,
            Command::RandomSamples => Self::assign_random_samples,
            _ => return false,
        };
        if !self.is_song_view_open() {
            assign(self, &[self.pattern_index]);
            return true;
        }
        let library = self.editor.library();
        let patterns: Vec<usize> = self.song_rows().iter().filter_map(|row| library.pattern_index(&row.id)).collect();
        if patterns.is_empty() {
            self.message = "the song has no clips: no pattern to change".into();
        } else {
            assign(self, &patterns);
        }
        true
    }

    /// Whether `patterns` holds at least one index, each a pattern of the
    /// library; when not, the message says so.
    fn check_patterns(&mut self, patterns: &[usize]) -> bool {
        let found = !patterns.is_empty() && patterns.iter().all(|&p| p < self.editor.library().patterns.len());
        if !found {
            self.message = NO_PATTERN.into();
        }
        found
    }

    /// H: every track of patterns `patterns` on the synth preset that matches its name, written to the
    /// track; a random preset for a name nothing matches.
    pub fn convert_to_synth_presets(&mut self, patterns: &[usize]) {
        if !self.check_patterns(patterns) {
            return;
        }
        let keys: Vec<String> = self.synths.presets.keys().into_iter().map(str::to_owned).collect();
        if keys.is_empty() {
            self.message = "no synth presets loaded".into();
            return;
        }
        let (rng, synths) = (&mut self.generators.rng, &self.synths.presets);
        let mut random = Vec::new();
        let changed = update_all(&mut self.editor, patterns, "Convert tracks to synth presets", |track| {
            let mut pick = |n: usize| rng.index_below(n);
            let matched = synth_for(&track.name, synths, &mut pick);
            // A name nothing matches is told once, however many patterns hold it.
            let key = matched.unwrap_or_else(|| {
                if !random.contains(&track.name) {
                    random.push(track.name.clone());
                }
                keys[pick(keys.len())].clone()
            });
            SoundChoice::Synth(Some(key)).updates()
        });
        if !changed {
            self.message = "every track already plays its synth preset".into();
            return;
        }
        self.edited();
        self.message = if random.is_empty() {
            "all tracks converted to synth presets".into()
        } else {
            format!("no synth preset for: {} (random)", random.join(", "))
        };
    }

    /// J: every track of patterns `patterns` back on auto-assign (the kit's
    /// sound for its name).
    pub fn auto_assign_all_tracks(&mut self, patterns: &[usize]) {
        if !self.check_patterns(patterns) {
            return;
        }
        let changed =
            update_all(&mut self.editor, patterns, "Auto sample on every track", |_| SoundChoice::AutoSample.updates());
        if !changed {
            self.message = "every track already on Auto sample".into();
            return;
        }
        self.edited();
        self.message = "every track on Auto sample".into();
    }

    /// K: a random sample, of any kit, on every track of patterns `patterns`.
    pub fn assign_random_samples(&mut self, patterns: &[usize]) {
        if !self.check_patterns(patterns) {
            return;
        }
        let mut paths: Vec<String> =
            self.kits.kits().iter().flat_map(|k| k.samples.iter().map(|s| s.path.clone())).collect();
        paths.sort_unstable();
        paths.dedup();
        if paths.is_empty() {
            self.message = "no samples loaded".into();
            return;
        }
        let rng = &mut self.generators.rng;
        let changed = update_all(&mut self.editor, patterns, "Random samples on all tracks", |_| {
            SoundChoice::Sample(rng.pick(&paths).cloned()).updates()
        });
        if !changed {
            self.message = "no sample changed: each track drew the one it plays".into();
            return;
        }
        self.edited();
        self.message = "random samples assigned".into();
    }
}

/// The tracks of `patterns` updated with what `updates` gives for each, one
/// undo step named `description`; whether one changed.
fn update_all(
    editor: &mut Editor,
    patterns: &[usize],
    description: &str,
    mut updates: impl FnMut(&Track) -> Vec<(&'static str, Value)>,
) -> bool {
    editor.batch(description, |editor| {
        let mut changed = false;
        for &p in patterns {
            changed |= editor.update_tracks(p, description, |_, track| updates(track));
        }
        changed
    })
}

#[cfg(test)]
#[path = "session_sound_assign/tests.rs"]
mod tests;

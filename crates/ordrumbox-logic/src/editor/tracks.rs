//! Editing tracks: add, move, paste, settings, loop, sound, name.

use super::names::free_track_name_from;
use super::{Editor, UndoStep, apply_updates, clean};
use ordrumbox_core::Track;
use ordrumbox_core::drum_taxonomy::{choke_group_from_track_name, mono_from_track_name};
use ordrumbox_core::json::Value;
use ordrumbox_core::names::normalize_name;
use ordrumbox_core::track::MAX_STEPS_PER_BEAT;

impl Editor {
    /// Append a new track named `name` (normalized; a name taken gets a
    /// number: `KICK 2`), a hi-hat in the hats' choke group; its index.
    /// Refused when the pattern is full or the name empty.
    pub fn add_track(&mut self, p: usize, name: &str, steps_per_beat: i32) -> Result<usize, String> {
        self.room_for_tracks(p, 1)?;
        let name = normalize_name(name);
        if name.is_empty() {
            return Err("a track name cannot be empty".into());
        }
        let name = free_track_name_from(&self.library.patterns[p].tracks, &name);
        let desc = format!("Add track {name}");
        self.edit(
            p,
            |_| desc,
            None,
            |pattern| {
                let track = Track::new(&name, pattern.beat_count(), steps_per_beat);
                pattern.tracks.push(Track { choke_group: choke_group_from_track_name(&name), ..track });
                pattern.tracks.len() - 1
            },
        )
        .ok_or_else(|| "No such pattern".into())
    }

    /// Remove track `t` of pattern `p`: refused for the last one, which a
    /// pattern keeps ([`Self::can_remove_track`]).
    pub fn remove_track(&mut self, p: usize, t: usize) -> Result<(), String> {
        self.can_remove_track(p)?;
        let name = self.library.patterns[p].tracks.get(t).ok_or("No such track")?.name.clone();
        self.edit(p, |_| format!("Remove track {name}"), None, |pattern| pattern.tracks.remove(t));
        Ok(())
    }

    /// Move track `from` so that it ends at index `to` (clamped), the others
    /// keeping their order; whether it moved.
    pub fn move_track(&mut self, p: usize, from: usize, to: usize) -> bool {
        let Some(pattern) = self.library.patterns.get(p) else { return false };
        let Some(name) = pattern.tracks.get(from).map(|t| t.name.clone()) else { return false };
        let to = to.min(pattern.tracks.len() - 1);
        if to == from {
            return false;
        }
        self.edit(
            p,
            |_| format!("Move track {name}"),
            None,
            |pattern| {
                let track = pattern.tracks.remove(from);
                pattern.tracks.insert(to, track);
            },
        )
        .is_some()
    }

    /// Insert a copy of `source` at `index` (clamped), named "`<name>` copy"
    /// (then "copy 2"…); its index. Refused when the pattern is full.
    pub fn paste_track(&mut self, p: usize, index: usize, source: &Track) -> Result<usize, String> {
        self.room_for_tracks(p, 1)?;
        let name = free_track_name_from(&self.library.patterns[p].tracks, &format!("{} copy", source.name));
        let desc = format!("Paste track {name}");
        self.edit(
            p,
            |_| desc,
            None,
            |pattern| {
                let index = index.min(pattern.tracks.len());
                pattern.tracks.insert(index, Track { name, ..source.clone() });
                index
            },
        )
        .ok_or_else(|| "No such pattern".into())
    }

    /// Set track settings by JSON key: only track settings,
    /// numbers clamped to their range, non-finite numbers and wrong types
    /// ignored. Joined (`undo`), repeated edits of the same settings of the
    /// same track are one undo step.
    pub fn update_track(
        &mut self,
        p: usize,
        t: usize,
        updates: &[(&str, Value)],
        desc: Option<&str>,
        undo: UndoStep,
    ) -> bool {
        let mut keys: Vec<&str> = updates.iter().map(|(k, _)| *k).filter(|k| Track::is_setting(k)).collect();
        keys.sort_unstable();
        let coalesce = undo.join_key(|| format!("track:{p}:{t}:{}", keys.join(",")));
        let updates = self.with_own_groove(p, t, updates);
        self.edit_track(
            p,
            t,
            |track| desc.map_or_else(|| format!("Update {}", track.name), str::to_owned),
            coalesce,
            |track| apply_updates(track, &updates),
        )
        .is_some()
    }

    /// `updates` of track `t` of pattern `p`, with the pattern's groove as
    /// the track's own when they set the groove amount of a track that plays
    /// the pattern's: the amount moved is the track's, and the groove heard
    /// stays the same.
    fn with_own_groove<'u>(&self, p: usize, t: usize, updates: &'u [(&'u str, Value)]) -> Vec<(&'u str, Value)> {
        let sets = |key: &str| updates.iter().any(|(k, _)| Track::canonical_key(k) == Some(key));
        let mut updates_with = updates.to_vec();
        let Some(pattern) = self.library.patterns.get(p) else { return updates_with };
        if sets("grooveAmount") && !sets("groove") && pattern.tracks.get(t).is_some_and(|track| track.groove.is_none())
        {
            updates_with.push(("groove", pattern.groove.to_value()));
        }
        updates_with
    }

    /// [`Self::update_track`] on every track of pattern `p`, `updates(t, track)`
    /// for each, as one undo step; whether it changed the pattern.
    pub fn update_tracks(
        &mut self,
        p: usize,
        desc: &str,
        mut updates: impl FnMut(usize, &Track) -> Vec<(&'static str, Value)>,
    ) -> bool {
        self.edit_changes(
            p,
            |_| desc.to_owned(),
            |pattern| {
                for (t, track) in pattern.tracks.iter_mut().enumerate() {
                    let updates = updates(t, track);
                    apply_updates(track, &updates);
                }
            },
        )
    }

    /// Flip a boolean setting (`mute`, `solo`…).
    pub fn toggle_track(&mut self, p: usize, t: usize, key: &str) -> bool {
        let Some(track) = self.library.patterns.get(p).and_then(|p| p.tracks.get(t)) else { return false };
        let on = track.field(key).and_then(|v| v.as_bool()) != Some(true);
        let desc = format!("{key} on {}", track.name);
        self.update_track(p, t, &[(key, Value::Bool(on))], Some(&desc), UndoStep::Own)
    }

    /// Set the steps per beat of a track, clamped to 1–8; notes keep their position in the
    /// beat (by percent), the loop point stays inside the track.
    pub fn set_steps_per_beat(&mut self, p: usize, t: usize, value: f64, undo: UndoStep) -> bool {
        let target = value.clamp(1.0, MAX_STEPS_PER_BEAT as f64).round() as i32;
        let Some(track) = self.library.patterns.get(p).and_then(|p| p.tracks.get(t)) else { return false };
        if !value.is_finite() || target == track.steps_per_beat() {
            return false;
        }
        let coalesce = undo.join_key(|| format!("track:{p}:{t}:stepsPerBeat"));
        self.edit_track(
            p,
            t,
            |track| format!("Steps per beat on {}", track.name),
            coalesce,
            |track| {
                let old = track.steps_per_beat();
                track.steps_per_beat = target;
                for note in &mut track.notes {
                    let percent = note.step_percent(old);
                    note.step_percent = Some(percent);
                    note.step = ((percent / 100.0 * f64::from(target)).round() as i32).min(target - 1);
                }
                let max_steps = track.beat_count() * target;
                if track.loop_steps.is_some_and(|l| l > max_steps) {
                    track.loop_steps = Some(max_steps);
                }
            },
        )
        .is_some()
    }

    /// Next grid: 1 → 2 … 8 → 1.
    pub fn incr_steps_per_beat(&mut self, p: usize, t: usize) -> bool {
        let Some(track) = self.library.patterns.get(p).and_then(|p| p.tracks.get(t)) else { return false };
        let next = if track.steps_per_beat() >= MAX_STEPS_PER_BEAT { 1 } else { track.steps_per_beat() + 1 };
        self.set_steps_per_beat(p, t, f64::from(next), UndoStep::Own)
    }

    /// The loop one step shorter, wrapping to the track end.
    pub fn shorten_loop(&mut self, p: usize, t: usize) -> bool {
        self.edit_track(
            p,
            t,
            |track| format!("Shorten loop on {}", track.name),
            None,
            |track| {
                let full = track.whole_loop_steps();
                let next = track.loop_steps.unwrap_or(full) - 1;
                track.loop_steps = Some(if next < 1 { full } else { next });
            },
        )
        .is_some()
    }

    /// Shorten track `t` to its shortest loop, when its notes repeat one; whether it changed.
    pub fn compact_track(&mut self, p: usize, t: usize) -> bool {
        self.edit_track(p, t, |track| format!("Compact {}", track.name), None, Track::compact_loop).unwrap_or(false)
    }

    /// Pattern > Compact tracks (the tools panel's button): every track of
    /// pattern `p`, as one undo step; how many changed.
    pub fn compact_pattern(&mut self, p: usize) -> usize {
        self.edit(
            p,
            |pattern| format!("Compact the tracks of \"{}\"", pattern.display_name()),
            None,
            |pattern| pattern.tracks.iter_mut().map(Track::compact_loop).filter(|&changed| changed).count(),
        )
        .unwrap_or(0)
    }

    /// Clean track `t`: no notes, loop over the whole track.
    pub fn clean_track(&mut self, p: usize, t: usize) -> bool {
        self.edit_track(p, t, |track| format!("Clean {}", track.name), None, clean).is_some()
    }

    /// Every track cleaned, as one undo step.
    pub fn clean_pattern(&mut self, p: usize) -> bool {
        self.edit(
            p,
            |pattern| format!("Clean \"{}\"", pattern.display_name()),
            None,
            |pattern| pattern.tracks.iter_mut().for_each(clean),
        )
        .is_some()
    }

    /// Play sample `sample_id`: auto-assign and synth off.
    pub fn change_track_sound(&mut self, p: usize, t: usize, sample_id: &str) -> bool {
        self.edit_track(
            p,
            t,
            |track| format!("Sound on {}", track.name),
            None,
            |track| {
                track.sample_path = Some(sample_id.to_owned());
                track.auto_assign = false;
                track.use_synth = false;
            },
        )
        .is_some()
    }

    /// Rename track `t`; a track renamed to a bass becomes mono, one renamed
    /// to a hi-hat joins the hats' choke group unless it is in one. The tracks
    /// of the pattern that took it as their sidechain key follow its name, in
    /// the same undo step. The name is normalized, and refused when empty
    /// or another track's ([`Editor::free_track_name`]); whether it changed.
    pub fn change_track_name(&mut self, p: usize, t: usize, name: &str) -> Result<bool, String> {
        let name = self.free_track_name(p, name, Some(t))?;
        let name = name.as_str();
        let pattern = &self.library().patterns[p];
        let old = pattern.tracks.get(t).map(|track| track.name.clone()).ok_or("No such track")?;
        if old == name {
            return Ok(false);
        }
        let keyed: Vec<usize> = pattern
            .tracks
            .iter()
            .enumerate()
            .filter(|(i, track)| *i != t && track.sidechain_source == old)
            .map(|(i, _)| i)
            .collect();
        Ok(self.batch(&format!("Rename track → {name}"), |editor| {
            let renamed = editor
                .edit_track(
                    p,
                    t,
                    |_| format!("Rename track → {name}"),
                    None,
                    |track| {
                        track.name = name.to_owned();
                        track.mono |= mono_from_track_name(name);
                        track.choke_group = track.choke_group.or(choke_group_from_track_name(name));
                    },
                )
                .is_some();
            for other in keyed {
                editor.edit_track(p, other, |_| String::new(), None, |track| track.sidechain_source = name.to_owned());
            }
            renamed
        }))
    }
}

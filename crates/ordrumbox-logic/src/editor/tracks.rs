//! Editing tracks: add, move, paste, settings, loop, sound, name; and how
//! many tracks a pattern holds.

use std::borrow::Cow;

use super::names::{free_track_name_from, track_name_given};
use super::{Editor, UndoStep, apply_updates, clear};
use ordrumbox_core::drum_taxonomy::{choke_group_from_track_name, mono_from_track_name};
use ordrumbox_core::json::Value;
use ordrumbox_core::track::{MAX_LOOP_STEPS, MAX_STEPS_PER_BEAT, MAX_TRACKS};
use ordrumbox_core::{Pattern, Track};

/// The settings of the equalizer: one set switches it on.
const EQ_CONTROLS: [&str; 4] = ["eqLowDb", "eqMidDb", "eqMidHz", "eqHighDb"];

impl Editor {
    /// `Ok` when pattern `p` can take `count` more tracks ([`MAX_TRACKS`]),
    /// else the message that says why not.
    pub fn room_for_tracks(&self, p: usize, count: usize) -> Result<(), String> {
        let track_count = self.library.patterns.get(p).ok_or("no such pattern")?.tracks.len();
        if track_count.saturating_add(count) > MAX_TRACKS {
            return Err(format!("a pattern holds at most {MAX_TRACKS} tracks"));
        }
        Ok(())
    }

    /// `Ok` when pattern `p` can lose a track: it keeps its last one; else
    /// the message that says why not.
    pub fn can_remove_track(&self, p: usize) -> Result<(), String> {
        let track_count = self.library.patterns.get(p).ok_or("no such pattern")?.tracks.len();
        if track_count <= 1 {
            return Err("the last track of a pattern stays".into());
        }
        Ok(())
    }

    /// Append a new track named `name` (normalized; a name taken gets a
    /// number: `KICK 2`), a hi-hat in the hats' choke group; its index.
    /// Refused when the pattern is full or the name empty.
    pub fn add_track(&mut self, p: usize, name: &str, steps_per_beat: i32) -> Result<usize, String> {
        self.room_for_tracks(p, 1)?;
        let name = free_track_name_from(&self.library.patterns[p].tracks, &track_name_given(name)?);
        let description = format!("Add track {name}");
        self.edit(
            p,
            |_| description,
            None,
            |pattern| {
                let track = Track::new(&name, pattern.beat_count(), steps_per_beat);
                pattern.tracks.push(Track { choke_group: choke_group_from_track_name(&name), ..track });
                pattern.tracks.len() - 1
            },
        )
        .ok_or_else(|| "no such pattern".into())
    }

    /// Remove track `t` of pattern `p`: refused for the last one, which a
    /// pattern keeps ([`Self::can_remove_track`]).
    pub fn remove_track(&mut self, p: usize, t: usize) -> Result<(), String> {
        self.can_remove_track(p)?;
        let name = self.library.patterns[p].tracks.get(t).ok_or("no such track")?.name.clone();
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

    /// Insert a copy of `source` at `index` (clamped; `None`: after the last
    /// track), named "`<name>` copy" (then "copy 2"…); its index. Refused when
    /// the pattern is full.
    pub fn paste_track(&mut self, p: usize, index: Option<usize>, source: &Track) -> Result<usize, String> {
        self.room_for_tracks(p, 1)?;
        let name = free_track_name_from(&self.library.patterns[p].tracks, &format!("{} copy", source.name));
        self.insert_track(p, index, source, name)
    }

    /// [`Self::paste_track`], the copy named `name` ([`Self::free_track_name`]),
    /// its settings the source's whatever the name says.
    pub fn paste_track_named(
        &mut self,
        p: usize,
        index: Option<usize>,
        source: &Track,
        name: &str,
    ) -> Result<usize, String> {
        self.room_for_tracks(p, 1)?;
        let name = self.free_track_name(p, name, None)?;
        self.insert_track(p, index, source, name)
    }

    /// `source` inserted at `index` (at the end without one) under `name`.
    fn insert_track(&mut self, p: usize, index: Option<usize>, source: &Track, name: String) -> Result<usize, String> {
        let description = format!("Paste track {name}");
        self.edit(
            p,
            |_| description,
            None,
            |pattern| {
                let index = index.map_or(pattern.tracks.len(), |i| i.min(pattern.tracks.len()));
                pattern.tracks.insert(index, Track { name, ..source.clone() });
                index
            },
        )
        .ok_or_else(|| "no such pattern".into())
    }

    /// Set track settings by JSON key: only track settings,
    /// numbers clamped to their range, non-finite numbers and wrong types
    /// ignored. Joined (`undo`), repeated edits of the same settings of the
    /// same track are one undo step. Whether it changed.
    pub fn update_track(
        &mut self,
        p: usize,
        t: usize,
        updates: &[(&str, Value)],
        description: Option<&str>,
        undo: UndoStep,
    ) -> bool {
        let mut keys: Vec<&str> = updates.iter().map(|(k, _)| *k).filter(|k| Track::is_setting(k)).collect();
        keys.sort_unstable();
        let coalesce = undo.join_key(|| format!("track:{p}:{t}:{}", keys.join(",")));
        let updates = self.with_implied(p, t, updates);
        let revision = self.revision;
        self.edit_track(
            p,
            t,
            |track| description.map_or_else(|| format!("Update {}", track.name), str::to_owned),
            coalesce,
            |track| apply_updates(track, &updates),
        );
        self.revision != revision
    }

    /// `updates` of track `t` of pattern `p`, with what they imply: the
    /// pattern's groove as the track's own when they set the groove amount of
    /// a track that plays the pattern's (the amount moved is the track's, and
    /// the groove heard stays the same); the equalizer on when they set one
    /// of its controls.
    fn with_implied<'u>(&self, p: usize, t: usize, updates: &'u [(&'u str, Value)]) -> Cow<'u, [(&'u str, Value)]> {
        let sets = |key: &str| updates.iter().any(|(k, _)| Track::canonical_key(k) == Some(key));
        let Some(pattern) = self.library.patterns.get(p) else { return Cow::Borrowed(updates) };
        let Some(track) = pattern.tracks.get(t) else { return Cow::Borrowed(updates) };
        let mut implied = Vec::new();
        if sets("grooveAmount") && !sets("groove") && track.groove.is_none() {
            implied.push(("groove", pattern.groove.to_json()));
        }
        if EQ_CONTROLS.into_iter().any(sets) && !sets("eqOn") && !track.eq_on {
            implied.push(("eqOn", Value::Bool(true)));
        }
        if implied.is_empty() { Cow::Borrowed(updates) } else { Cow::Owned([updates, &implied].concat()) }
    }

    /// Flip a boolean setting (`mute`, `solo`…).
    pub fn toggle_track(&mut self, p: usize, t: usize, key: &str) -> bool {
        let Some(track) = self.library.patterns.get(p).and_then(|p| p.tracks.get(t)) else { return false };
        let on = track.field(key).and_then(|v| v.as_bool()) != Some(true);
        let description = format!("{} {key} on {}", if on { "Set" } else { "Clear" }, track.name);
        self.update_track(p, t, &[(key, Value::Bool(on))], Some(&description), UndoStep::Own)
    }

    /// Set the steps per beat of a track, clamped to 1 to
    /// [`MAX_STEPS_PER_BEAT`] (not a number: refused); notes keep their
    /// position in the beat (by percent), and the loop its length in beats,
    /// to the nearest step.
    pub fn set_steps_per_beat(&mut self, p: usize, t: usize, value: f64, undo: UndoStep) -> bool {
        if !value.is_finite() {
            return false;
        }
        let target = value.clamp(1.0, MAX_STEPS_PER_BEAT as f64).round() as i32;
        let Some(track) = self.library.patterns.get(p).and_then(|p| p.tracks.get(t)) else { return false };
        if target == track.steps_per_beat() {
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
                if let Some(steps) = track.loop_steps.filter(|&steps| steps > 0) {
                    let steps = f64::from(steps) * f64::from(target) / f64::from(old);
                    track.loop_steps = Some(steps.round().clamp(1.0, MAX_LOOP_STEPS) as i32);
                }
            },
        )
        .is_some()
    }

    /// Next grid: 1 → 2 … 8 → 1.
    pub fn next_steps_per_beat(&mut self, p: usize, t: usize) -> bool {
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
        let Some(beats) = self.library.patterns.get(p).map(Pattern::beat_count) else { return false };
        self.edit_track(p, t, |track| format!("Compact {}", track.name), None, |track| track.compact_loop(beats))
            .unwrap_or(false)
    }

    /// Pattern > Compact tracks (the tools panel's button): every track of
    /// pattern `p`, as one undo step; how many changed.
    pub fn compact_pattern(&mut self, p: usize) -> usize {
        self.edit(
            p,
            |pattern| format!("Compact the tracks of \"{}\"", pattern.display_name()),
            None,
            |pattern| {
                let beats = pattern.beat_count();
                pattern.tracks.iter_mut().map(|track| track.compact_loop(beats)).filter(|&changed| changed).count()
            },
        )
        .unwrap_or(0)
    }

    /// Clear track `t`: no notes, loop over the whole track; whether it changed.
    pub fn clear_track(&mut self, p: usize, t: usize) -> bool {
        let revision = self.revision;
        self.edit_track(p, t, |track| format!("Clear {}", track.name), None, clear);
        self.revision != revision
    }

    /// Every track cleared, as one undo step; whether it changed.
    pub fn clear_pattern(&mut self, p: usize) -> bool {
        self.edit_changes(
            p,
            |pattern| format!("Clear \"{}\"", pattern.display_name()),
            |pattern| pattern.tracks.iter_mut().for_each(clear),
        )
    }

    /// Play the sample at `sample_path`: auto-assign and synth off.
    pub fn change_track_sound(&mut self, p: usize, t: usize, sample_path: &str) -> bool {
        self.edit_track(
            p,
            t,
            |track| format!("Sound on {}", track.name),
            None,
            |track| {
                track.sample_path = Some(sample_path.to_owned());
                track.auto_assign = false;
                track.use_synth = false;
            },
        )
        .is_some()
    }

    /// Rename track `t`; a track renamed to a bass becomes mono, one renamed
    /// to a hi-hat joins the hats' choke group unless it is in one. The tracks
    /// of the pattern that took it as their sidechain key follow its name, in
    /// the same undo step. In the song mode too, it is of pattern `p` alone,
    /// what it brings included: the other patterns keep the name. It is
    /// normalized, and refused when empty or another track's ([`Editor::free_track_name`]); whether it changed.
    pub fn change_track_name(&mut self, p: usize, t: usize, name: &str) -> Result<bool, String> {
        let name = self.free_track_name(p, name, Some(t))?;
        let name = name.as_str();
        let pattern = &self.library().patterns[p];
        let old = pattern.tracks.get(t).map(|track| track.name.clone()).ok_or("no such track")?;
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
            let rename = |pattern: &mut Pattern| {
                let track = &mut pattern.tracks[t];
                track.name = name.to_owned();
                track.mono |= mono_from_track_name(name);
                track.choke_group = track.choke_group.or(choke_group_from_track_name(name));
                for other in keyed {
                    pattern.tracks[other].sidechain_source = name.to_owned();
                }
            };
            // Not `edit_track`: the tracks linked are found by the name, which stays theirs.
            editor.edit_changes(p, |_| format!("Rename track → {name}"), rename)
        }))
    }
}

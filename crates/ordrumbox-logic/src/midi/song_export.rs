//! A song as a Standard MIDI File, once from its start to its end: the same
//! file as a pattern's (`export.rs`), in measures of 4/4 at the song's tempo,
//! an instrument of the same name in several patterns on one track.
//!
//! The notes are those the song plays: each clip's pattern over and over for
//! as long as the clip lasts, shaped by its energy, the silent rows and
//! tracks left out, and the automation lanes that decide of a note (mute,
//! solo, transpose, probability) followed. The lanes of the sound (volume,
//! pan, filter, sends) and the groove, which no pattern exports either, are not.

use std::collections::HashMap;

use ordrumbox_core::song::energy::shape_hits;
use ordrumbox_core::song::note_lanes::{NoteLanes, lane_pattern};
use ordrumbox_core::song::{BEATS_PER_MEASURE, playing_bpm};
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Hit, Hits, Library, Rng, Scales, Song, automation, expand_hits};

use super::export::{empty_tracks, file, note_event};

/// Song `song` of `library`; `None` when no clip of it has a pattern to
/// play. `roots` are the samples' root notes (key, MIDI note); `rng` and
/// `scales` feed the pattern engine as when it plays.
pub fn export_song(
    library: &Library,
    song: &Song,
    roots: &[(String, f64)],
    rng: &mut Rng,
    scales: &Scales,
) -> Option<Vec<u8>> {
    let patterns = &library.patterns;
    let placed = song.clips.iter().filter_map(|clip| patterns.iter().find(|p| p.id == clip.pattern_id));
    let names: Vec<&str> = placed.flat_map(|p| &p.tracks).map(|track| track.name.as_str()).collect();
    if names.is_empty() {
        return None;
    }
    let mut tracks = empty_tracks(&names, roots);
    let track_by_name: HashMap<String, usize> =
        tracks.iter().enumerate().map(|(i, (name, ..))| (name.clone(), i)).collect();

    // The hits of a repetition of a clip, drawn once: what of it is past is dropped.
    let mut played: HashMap<(usize, u64), Hits> = HashMap::new();
    for tick in 0..song_ticks(song) {
        let active = song.active_clips_at(patterns, tick);
        played.retain(|&(clip, pass), _| active.iter().any(|a| (a.clip_index, a.loop_index) == (clip, pass)));
        let step = song.automation_step_at(tick);
        for clip in active {
            let pattern = &patterns[clip.pattern_index];
            let hits = played.entry((clip.clip_index, clip.loop_index)).or_insert_with(|| {
                let pattern = lane_pattern(&song.automations, pattern);
                let pass = u32::try_from(clip.loop_index).unwrap_or(u32::MAX);
                let mut hits = expand_hits(&pattern, pass, rng, scales);
                shape_hits(&mut hits, &pattern, song.clips[clip.clip_index].energy);
                hits
            });
            let Ok(local_tick) = u32::try_from(clip.local_tick) else { continue };
            let is_heard = |hit: &&Hit| !automation::is_silent(&pattern.tracks, hit.track, &song.automations, step);
            for hit in hits.get(&local_tick).into_iter().flatten().filter(is_heard) {
                let track = &pattern.tracks[hit.track];
                let lanes = NoteLanes::at(&song.automations, track, step, tick);
                let Some(&index) = track_by_name.get(&track.name).filter(|_| lanes.plays(rng)) else { continue };
                let mut hit = hit.clone();
                hit.pitch += lanes.added_semitones(track);
                let (_, target, events) = &mut tracks[index];
                events.extend(note_event(&hit, track, target, tick));
            }
        }
    }
    // Four beats: a byte.
    Some(file(&song.name, playing_bpm(song.bpm), BEATS_PER_MEASURE as u8, tracks))
}

/// The ticks `song` lasts, a started one whole.
fn song_ticks(song: &Song) -> u64 {
    let ticks = song.length_measures() * f64::from(BEATS_PER_MEASURE * TICK);
    // Positive and far under `u64::MAX`: the cast is exact.
    ticks.ceil() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::smf::{self, EventKind};
    use ordrumbox_core::automation::{AutomationLane, AutomationStroke, AutomationTarget, STEPS_PER_MEASURE};

    /// Two patterns of one measure sharing KICK, `b` with a bass, in a song
    /// of `clips`.
    fn library(clips: &str) -> Library {
        let json = format!(
            r#"{{"bpm":90,"patterns":[
            {{"id":"a","name":"a","beatCount":4,"tracks":[{{"name":"KICK","beatCount":4,"notes":[{{"beat":0}},{{"beat":2}}]}}]}},
            {{"id":"b","name":"b","beatCount":4,"tracks":[
                {{"name":"BASS","beatCount":4,"notes":[{{"beat":1}}]}},
                {{"name":"KICK","beatCount":4,"notes":[{{"beat":3}}]}}]}}],
            "songs":[{{"name":"Tune","bpm":150,"clips":[{clips}]}}]}}"#
        );
        Library::parse(&json).unwrap().0
    }

    const TWO_CLIPS: &str = r#"{"patternId":"a","startMeasure":0,"measureCount":2},{"patternId":"b","startMeasure":2}"#;

    fn exported(library: &Library) -> smf::Midi {
        let song = &library.songs[0];
        smf::parse(&export_song(library, song, &[], &mut Rng::new(1), &Scales::default()).unwrap())
    }

    /// The beats the notes of track `t` start on, with their key.
    fn starts(midi: &smf::Midi, t: usize) -> Vec<(i64, u8)> {
        let on = |kind: &EventKind| match kind {
            EventKind::Note { note: Some(key), velocity, .. } if *velocity > 0 => Some(*key),
            _ => None,
        };
        midi.tracks[t].iter().filter_map(|e| Some((e.tick / 96, on(&e.kind)?))).collect()
    }

    fn beats(midi: &smf::Midi, t: usize) -> Vec<i64> {
        starts(midi, t).into_iter().map(|(beat, _)| beat).collect()
    }

    #[test]
    fn the_clips_follow_each_other_an_instrument_a_track() {
        let midi = exported(&library(TWO_CLIPS));
        assert_eq!(midi.tracks.len(), 3, "the tempo track, the kick of both patterns, the bass");
        assert_eq!(beats(&midi, 1), [0, 2, 4, 6, 11], "the first pattern twice, then the second");
        assert_eq!(beats(&midi, 2), [9]);
        let tempo = midi.tracks[0].iter().find_map(|e| match &e.kind {
            EventKind::Meta { meta_type: Some(0x51), data } => Some(data.clone()),
            _ => None,
        });
        assert_eq!(tempo.as_deref(), Some(&400_000_u32.to_be_bytes()[1..]), "the song's 150, not the library's 90");
    }

    #[test]
    fn what_the_song_silences_is_left_out() {
        let mut muted = library(TWO_CLIPS);
        muted.songs[0].toggle_row("a", ordrumbox_core::Switch::Mute);
        assert_eq!(beats(&exported(&muted), 1), [11]);
        let mut lanes = library(TWO_CLIPS);
        let mut mute = AutomationLane::new("KICK", AutomationTarget::Mute);
        mute.paint(STEPS_PER_MEASURE, 2 * STEPS_PER_MEASURE - 1, AutomationStroke::Fill(Some(1.0)));
        lanes.songs[0].automations.push(mute);
        assert_eq!(beats(&exported(&lanes), 1), [0, 2, 11], "the second measure muted by its lane");
    }

    #[test]
    fn a_transpose_lane_moves_the_keys() {
        let written = library(TWO_CLIPS);
        let mut moved = written.clone();
        let mut lane = AutomationLane::new("BASS", AutomationTarget::Transpose);
        let octave_up = AutomationTarget::Transpose.from_control(12.0);
        lane.paint(0, u32::MAX, AutomationStroke::Fill(Some(octave_up)));
        moved.songs[0].automations.push(lane);
        let key = |library: &Library| starts(&exported(library), 2)[0].1;
        assert_eq!(key(&moved), key(&written) + 12);
    }

    #[test]
    fn a_slow_lfo_goes_on_from_a_clip_s_repetition_to_the_next() {
        let mut library = library(TWO_CLIPS);
        // A square of two measures: up for the first repetition, down for the second.
        let lfo = r#"{"sync":"2/1","type":"square","phase":0.25,"min":0,"max":12}"#;
        library.patterns[0].tracks[0].transpose_lfo = ordrumbox_core::json::parse(lfo).unwrap().as_object().cloned();
        let keys: Vec<u8> = starts(&exported(&library), 1).into_iter().map(|(_, key)| key).collect();
        let own = keys[4];
        assert_eq!(keys, [own + 12, own + 12, own, own, own]);
    }

    #[test]
    fn a_song_without_a_pattern_to_play_has_no_file() {
        let library = library("");
        assert_eq!(export_song(&library, &library.songs[0], &[], &mut Rng::new(1), &Scales::default()), None);
    }
}

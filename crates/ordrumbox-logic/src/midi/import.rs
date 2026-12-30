//! Patterns from a MIDI file.
//!
//! Notes are grouped by channel, and each channel becomes tracks:
//! 1. a melodic channel whose program names a melodic instrument: one track
//!    of it, pitches relative to the sample's root note (C3 by default);
//! 2. otherwise, per note number, the drum instrument of that note (the
//!    catalog's MIDI mapping, else its GM drum name): one track each, pitch 0;
//! 3. otherwise the melodic instrument the track name names;
//! 4. otherwise the first catalog instrument, in alphabetical order, not used yet.
//!
//! A key of a drum channel that resolves to no instrument, beside keys that
//! do, gets the first instrument not used yet too, at pitch 0.
//! An instrument that already has a track gets another one, numbered
//! (`KICK 2`, `BASS 2`): no note is dropped for sharing an instrument. Notes
//! left with no instrument at all (the catalog used up) are left out, and the
//! message says so, as it says when notes fall past the 16th pattern. A note lasts until
//! the note-off its file pairs it with (2 decimals of a step); a note with
//! no note-off plays one step; one that starts off the grid goes to the nearest
//! step, and the message counts them. A channel with no program change plays
//! program 0, as General MIDI has it. The message counts the events the
//! reading could not take whole (`smf::Faults`). The tempo meta event
//! is never read (the library's tempo stays); every pattern is 32 beats long,
//! up to 16 patterns. A file timed in SMPTE frames or with a 0 division is
//! refused.

use ordrumbox_core::instruments::{Catalog, Instrument, catalog};
use ordrumbox_core::midi_keys::{C3_KEY, DRUM_CHANNEL};
use ordrumbox_core::names::{first_free, numbered};
use ordrumbox_core::track::MAX_TRACKS;
use ordrumbox_core::wording::count_label;
use ordrumbox_core::{Note, Pattern, Track};

use super::smf::{self, Faults, NoteOn};
use super::{Roots, is_midi_extension};

/// Beats of each imported pattern.
const PATTERN_BEATS: i32 = 32;
/// Patterns an import makes at most; the notes past them are left out.
const MAX_PATTERNS: i64 = 16;
/// Grid of the imported tracks.
const STEPS_PER_BEAT: i32 = 4;
/// The program of a channel that sets none (General MIDI).
const DEFAULT_PROGRAM: u8 = 0;

/// What an import made.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// New patterns (no id yet), named after the file.
    pub patterns: Vec<Pattern>,
    /// Tracks made, over all the patterns.
    pub track_count: usize,
    /// "MIDI imported: …".
    pub message: String,
}

#[derive(Debug, Clone)]
struct TrackDef {
    name: String,
    notes: Vec<NoteOn>,
    base_note: f64,
}

/// The track name of instrument `id`: `id`, else the first of `id 2`,
/// `id 3`… that `taken` leaves free.
fn free_name(id: &str, taken: impl Fn(&str) -> bool) -> String {
    first_free(numbered(id), taken)
}

fn has_track(defs: &[TrackDef], name: &str) -> bool {
    defs.iter().any(|d| d.name == name)
}

/// The notes of one key of a drum channel, and the instrument they play:
/// the catalog's mapping of the key (`is_mapped`), else its GM drum name.
#[derive(Debug)]
struct Resolved<'a> {
    key: u8,
    notes: Vec<NoteOn>,
    instrument: &'a Instrument,
    is_mapped: bool,
}

/// Notes no instrument was found for: a whole channel (`key` `None`), or one
/// key of a drum channel.
#[derive(Debug, Clone)]
struct Unplaced {
    notes: Vec<NoteOn>,
    key: Option<u8>,
}

/// One track per drum key the notes of `channel` resolve to an instrument,
/// named apart from the tracks of `before`, and the keys that resolve to none;
/// `None` when no key does.
fn drum_tracks(
    c: &Catalog,
    notes: &[NoteOn],
    channel: u8,
    before: &[TrackDef],
) -> Option<(Vec<TrackDef>, Vec<Unplaced>)> {
    let mut groups: Vec<(u8, Vec<NoteOn>)> = Vec::new();
    for note in notes {
        match groups.iter_mut().find(|(n, _)| *n == note.note) {
            Some((_, group)) => group.push(*note),
            None => groups.push((note.note, vec![*note])),
        }
    }
    // The catalog's mapping first: a key it maps claims its instrument's name.
    let instrument_of = |key: u8| -> Option<(&Instrument, bool)> {
        if let Some(mapped) = c.by_midi_key(channel, key) {
            return Some((mapped, true));
        }
        let (_, gm) = c.drum_names.iter().find(|(k, _)| *k == key)?;
        Some((c.from_file_name(gm)?, false))
    };
    let mut resolved: Vec<Resolved<'_>> = Vec::new();
    let mut unplaced: Vec<Unplaced> = Vec::new();
    for (key, notes) in groups {
        match instrument_of(key) {
            Some((instrument, is_mapped)) => resolved.push(Resolved { key, notes, instrument, is_mapped }),
            None => unplaced.push(Unplaced { notes, key: Some(key) }),
        }
    }
    let mut defs: Vec<TrackDef> = Vec::new();
    for Resolved { key, notes, instrument, is_mapped } in &resolved {
        // A key the mapping names claims its instrument's plain name; a key
        // named after an instrument another key plays ("Acoustic Bass Drum"
        // beside "Bass Drum 1") is another sound of it: a track of its own, numbered.
        let name = free_name(&instrument.id, |name| {
            has_track(before, name)
                || has_track(&defs, name)
                || (!is_mapped && resolved.iter().any(|r| r.is_mapped && r.instrument.id == name))
        });
        defs.push(TrackDef { name, notes: notes.clone(), base_note: f64::from(*key) });
    }
    (!defs.is_empty()).then_some((defs, unplaced))
}

/// The patterns of `bytes`, a MIDI file named `file_name`;
/// `Err` with the reason when nothing can be imported.
pub fn import(file_name: &str, bytes: &[u8], roots: &[(String, f64)]) -> Result<Imported, String> {
    let midi = smf::parse(bytes);
    let notes = midi.note_ons();
    if notes.is_empty() {
        return Err("no MIDI notes found in file".into());
    }
    // A set top bit means SMPTE frames, which this import does not convert.
    let division = midi.header.division;
    if division == 0 || division & 0x8000 != 0 {
        return Err(format!("MIDI timing not supported (division {division:#06x}): only ticks per beat are read"));
    }
    let programs = midi.program_changes();
    let c = catalog();

    let channels = channel_notes(&notes, &midi.track_names);

    let roots = Roots::new(roots);
    let root_or_c3 = |name: &str| roots.root_note(name).unwrap_or(C3_KEY);
    let mut defs: Vec<TrackDef> = Vec::new();
    let mut unplaced: Vec<Unplaced> = Vec::new();
    for (channel, list, track_name) in &channels {
        let program = programs.iter().find(|(ch, _)| ch == channel).and_then(|(_, p)| *p).unwrap_or(DEFAULT_PROGRAM);
        if *channel != DRUM_CHANNEL
            && let Some(instrument) = c.by_program(program).filter(|i| !i.is_drum)
        {
            let name = free_name(&instrument.id, |name| has_track(&defs, name));
            defs.push(TrackDef { name, notes: list.clone(), base_note: root_or_c3(&instrument.id) });
            continue;
        }
        if let Some((drums, keys)) = drum_tracks(c, list, *channel, &defs) {
            defs.extend(drums);
            unplaced.extend(keys);
            continue;
        }
        if let Some(track_name) = track_name
            && let Some(instrument) = c.by_name(track_name).filter(|i| !i.is_drum)
        {
            let name = free_name(&instrument.id, |name| has_track(&defs, name));
            defs.push(TrackDef { name, notes: list.clone(), base_note: root_or_c3(&instrument.id) });
            continue;
        }
        unplaced.push(Unplaced { notes: list.clone(), key: None });
    }
    let left_out = place_unplaced(c, &mut defs, unplaced, root_or_c3);
    if defs.is_empty() {
        return Err("no matching instruments found in MIDI file".into());
    }

    let base_name = strip_midi_extension(file_name);
    let (patterns, cut) = patterns_from(&defs, base_name, f64::from(division));
    let moved_count = moved_count(&defs, i64::from(division));
    let mut message = import_message(defs.len(), patterns.len(), cut, left_out, midi.faults);
    if moved_count > 0 {
        message
            .push_str(&format!(", {} off the 1/16 grid moved to the nearest step", count_label(moved_count, "note")));
    }
    Ok(Imported { patterns, track_count: defs.len(), message })
}

/// The notes no instrument was found for, each group on the first instrument
/// of `c` left, in alphabetical order, at its key or else at `root_note` of the
/// instrument; how many notes are left out, the catalog used up.
fn place_unplaced(
    c: &Catalog,
    defs: &mut Vec<TrackDef>,
    unplaced: Vec<Unplaced>,
    root_note: impl Fn(&str) -> f64,
) -> usize {
    let mut ids: Vec<&str> = c.instruments.iter().map(|i| i.id.as_str()).collect();
    ids.sort_unstable();
    let mut left_out = 0;
    for Unplaced { notes, key } in unplaced {
        let Some(id) = ids.iter().find(|id| !has_track(defs, id)) else {
            left_out += notes.len();
            continue;
        };
        let base_note = key.map_or_else(|| root_note(id), f64::from);
        defs.push(TrackDef { name: (*id).to_owned(), notes, base_note });
    }
    left_out
}

/// `notes` by channel, in the order channels first play, each with its name:
/// the name in `track_names` of the track its first note is in, if it has one.
fn channel_notes(notes: &[NoteOn], track_names: &[Option<String>]) -> Vec<(u8, Vec<NoteOn>, Option<String>)> {
    let mut channels: Vec<(u8, Vec<NoteOn>, Option<String>)> = Vec::new();
    for note in notes {
        match channels.iter_mut().find(|(ch, _, _)| *ch == note.channel) {
            Some((_, list, _)) => list.push(*note),
            None => {
                let name = track_names.get(note.track).cloned().flatten();
                channels.push((note.channel, vec![*note], name));
            }
        }
    }
    channels
}

/// What an import says: how many tracks into how many patterns, the notes
/// left out (past the last pattern when `cut`, `unplaced` without an
/// instrument left for them), and the events the file did not hold whole (`faults`).
fn import_message(track_count: usize, pattern_count: usize, cut: bool, unplaced: usize, faults: Faults) -> String {
    let mut message = if pattern_count > 1 {
        format!("MIDI imported: {} into {pattern_count} patterns", count_label(track_count, "track"))
    } else {
        format!("MIDI imported: {}", count_label(track_count, "track"))
    };
    if track_count > MAX_TRACKS {
        message.push_str(&format!(", only the first {MAX_TRACKS} play"));
    }
    if cut {
        message.push_str(&format!(", notes past beat {} left out", MAX_PATTERNS * i64::from(PATTERN_BEATS)));
    }
    if unplaced > 0 {
        message.push_str(&format!(", {} left out: no instrument left for them", count_label(unplaced, "note")));
    }
    if faults.truncated_count > 0 {
        message
            .push_str(&format!(", {} cut short by the end of the file", count_label(faults.truncated_count, "event")));
    }
    if faults.ignored_count > 0 {
        message.push_str(&format!(", {} without a status ignored", count_label(faults.ignored_count, "event")));
    }
    if faults.masked_count > 0 {
        message.push_str(&format!(
            ", {} with a value over 127 brought under it",
            count_label(faults.masked_count, "event")
        ));
    }
    message
}

/// The notes of `defs` that do not start on a step (triplets, a played
/// groove), at the file's `division`, but those past the last pattern.
fn moved_count(defs: &[TrackDef], division: i64) -> usize {
    let end = MAX_PATTERNS * i64::from(PATTERN_BEATS) * division;
    let is_moved = |n: &&NoteOn| n.tick < end && n.tick.saturating_mul(i64::from(STEPS_PER_BEAT)) % division != 0;
    defs.iter().flat_map(|def| &def.notes).filter(is_moved).count()
}

/// `name` without its MIDI extension, if it has one.
fn strip_midi_extension(name: &str) -> &str {
    name.rsplit_once('.').filter(|(_, extension)| is_midi_extension(extension)).map_or(name, |(base, _)| base)
}

/// The steps a note held `ticks` lasts, at the file's `division`, as the
/// file writes lengths (2 decimals); a note with no note-off, or ended on
/// its own tick, plays one step.
fn note_length(ticks: Option<i64>, division: f64) -> f64 {
    let Some(ticks) = ticks.filter(|&t| t > 0) else {
        return 1.0;
    };
    let steps = tick_value(ticks) * f64::from(STEPS_PER_BEAT) / division;
    ordrumbox_core::num::round2(steps.max(0.01))
}

/// A tick as a number: exact below 2^53 ticks, far past any file.
fn tick_value(tick: i64) -> f64 {
    tick as f64
}

/// A step of a pattern, or its beat, as a note holds it: below
/// `PATTERN_BEATS * STEPS_PER_BEAT`, it fits.
fn in_pattern(step: i64) -> i32 {
    step as i32
}

/// 32-beat patterns covering the notes, every
/// track in each of them, and whether notes fall past the last one.
fn patterns_from(defs: &[TrackDef], base_name: &str, division: f64) -> (Vec<Pattern>, bool) {
    // Each note goes to the step nearest its MIDI tick, rounded once: a note
    // just before a beat rounds to that beat's first step, never to a step
    // past the last one of the beat before.
    let step_of = |tick: i64| (tick_value(tick) * f64::from(STEPS_PER_BEAT) / division).round() as i64;
    let pattern_steps = i64::from(PATTERN_BEATS * STEPS_PER_BEAT);
    let last_step = defs.iter().flat_map(|d| &d.notes).map(|n| step_of(n.tick)).fold(0, i64::max);
    let wanted = last_step / pattern_steps + 1;
    let count = wanted.min(MAX_PATTERNS);
    let cut = wanted > MAX_PATTERNS;
    let patterns = (0..count)
        .map(|p| {
            let first_step = p * pattern_steps;
            let suffix = if count > 1 { format!(" {}/{count}", p + 1) } else { String::new() };
            let tracks = defs
                .iter()
                .map(|def| {
                    let mut track = Track::new(&def.name, PATTERN_BEATS, STEPS_PER_BEAT);
                    for note in &def.notes {
                        let step = step_of(note.tick) - first_step;
                        if !(0..pattern_steps).contains(&step) {
                            continue;
                        }
                        let steps_per_beat = i64::from(STEPS_PER_BEAT);
                        let (beat, beat_step) = (in_pattern(step / steps_per_beat), in_pattern(step % steps_per_beat));
                        let pitch = f64::from(note.note) - def.base_note;
                        let step_percent = ordrumbox_core::steps::step_percent(beat_step, STEPS_PER_BEAT);
                        track.notes.push(Note {
                            velocity: smf::velocity_to_unit(note.velocity),
                            beat,
                            step: beat_step,
                            pitch,
                            step_percent: Some(step_percent),
                            length_steps: note_length(note.duration, division),
                            ..Note::default()
                        });
                    }
                    track
                })
                .collect();
            Pattern {
                name: Some(format!("{base_name}{suffix}")),
                beat_count: PATTERN_BEATS,
                tracks,
                ..Pattern::default()
            }
        })
        .collect();
    (patterns, cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(ticks: &[i64]) -> TrackDef {
        let notes =
            ticks.iter().map(|&tick| NoteOn { tick, channel: 9, note: 36, velocity: 100, track: 0, duration: None });
        TrackDef { name: "KICK".into(), notes: notes.collect(), base_note: 36.0 }
    }

    fn places(pattern: &Pattern) -> Vec<(i32, i32)> {
        pattern.tracks[0].notes.iter().map(|n| (n.beat, n.step)).collect()
    }

    #[test]
    fn a_note_just_before_a_beat_starts_that_beat() {
        // 96 ticks a beat: tick 90 is 3.75 steps, the first step of beat 1,
        // never step 4 of beat 0.
        let (patterns, cut) = patterns_from(&[def(&[0, 30, 90])], "f", 96.0);
        assert!(!cut);
        assert_eq!(places(&patterns[0]), [(0, 0), (0, 1), (1, 0)]);
    }

    #[test]
    fn a_note_rounded_past_the_last_step_opens_the_next_pattern() {
        // 3.95 steps before the end of beat 31: it rounds to beat 32, the first
        // of a second pattern, where it would have been lost.
        let (patterns, cut) = patterns_from(&[def(&[0, 31 * 96 + 95])], "f", 96.0);
        assert!(!cut);
        assert_eq!(patterns.len(), 2);
        assert_eq!(places(&patterns[0]), [(0, 0)]);
        assert_eq!(places(&patterns[1]), [(0, 0)]);
    }

    #[test]
    fn two_channels_of_one_instrument_make_two_tracks() {
        // Channels 0 and 1, both program 33 (a bass), one note each.
        let events = [
            0x00, 0xc0, 33, 0x00, 0xc1, 33, //
            0x00, 0x90, 40, 100, 0x00, 0x91, 43, 100, //
            0x00, 0xff, 0x2f, 0x00,
        ];
        let imported = import("two.mid", &file(&events), &[]).unwrap();
        let names: Vec<&str> = imported.patterns[0].tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert_eq!(names[1], format!("{} 2", names[0]));
        assert!(imported.patterns[0].tracks.iter().all(|t| t.notes.len() == 1));
    }

    #[test]
    fn notes_past_the_last_pattern_are_cut() {
        let last_beat = MAX_PATTERNS * i64::from(PATTERN_BEATS);
        let (patterns, cut) = patterns_from(&[def(&[(last_beat - 1) * 96, last_beat * 96])], "f", 96.0);
        assert!(cut);
        assert_eq!(patterns.len(), 16);
        assert_eq!(places(&patterns[15]), [(31, 0)]);
    }

    #[test]
    fn a_note_lasts_until_its_note_off_and_one_step_without_one() {
        // A bass note from tick 0 to tick 144 (1.5 beats, 6 steps), then a
        // drum note with no note-off.
        let (patterns, _) = patterns_from(
            &[TrackDef {
                name: "BASS".into(),
                notes: vec![
                    NoteOn { tick: 0, channel: 0, note: 36, velocity: 100, track: 0, duration: Some(144) },
                    NoteOn { tick: 192, channel: 9, note: 36, velocity: 100, track: 0, duration: None },
                ],
                base_note: 36.0,
            }],
            "f",
            96.0,
        );
        let lengths: Vec<f64> = patterns[0].tracks[0].notes.iter().map(|n| n.length_steps).collect();
        assert_eq!(lengths, [6.0, 1.0]);
    }

    #[test]
    fn an_off_ends_the_note_struck_longest_ago() {
        // Two overlapping notes of one key: the first off ends the first on.
        let (patterns, _) = patterns_from(
            &[TrackDef {
                name: "BASS".into(),
                notes: vec![
                    NoteOn { tick: 0, channel: 0, note: 36, velocity: 100, track: 0, duration: Some(96) },
                    NoteOn { tick: 48, channel: 0, note: 36, velocity: 100, track: 0, duration: Some(144) },
                ],
                base_note: 36.0,
            }],
            "f",
            96.0,
        );
        let lengths: Vec<f64> = patterns[0].tracks[0].notes.iter().map(|n| n.length_steps).collect();
        assert_eq!(lengths, [4.0, 6.0]);
    }

    #[test]
    fn a_note_off_is_a_velocity_0_note_on_too() {
        // The same file, its second note ended by a note-on at velocity 0.
        let bytes = [
            0x00, 0xc0, 33, //
            0x00, 0x90, 40, 100, //
            0x60, 0x90, 40, 0, //
            0x00, 0xff, 0x2f, 0x00,
        ];
        let imported = import("off.mid", &file(&bytes), &[]).unwrap();
        let lengths: Vec<f64> = imported.patterns[0].tracks[0].notes.iter().map(|n| n.length_steps).collect();
        assert_eq!(lengths, [4.0]);
    }

    /// A format 0 file of one track of `events`, 96 ticks a beat.
    fn file(events: &[u8]) -> Vec<u8> {
        ordrumbox_test_support::smf(0, 1, 96, &[events])
    }

    #[test]
    fn a_drum_key_without_an_instrument_gets_a_track_beside_the_others() {
        // A kick (36) and a key no catalog nor GM name knows (127), on the drum channel.
        let unknown = 127;
        assert!(catalog().by_midi_key(9, unknown).is_none());
        let events = [0x00, 0x99, 36, 100, 0x00, 0x99, unknown, 90, 0x00, 0xff, 0x2f, 0x00];
        let imported = import("drums.mid", &file(&events), &[]).unwrap();
        let tracks = &imported.patterns[0].tracks;
        assert_eq!(tracks.len(), 2, "{:?}", tracks.iter().map(|t| &t.name).collect::<Vec<_>>());
        assert_eq!(tracks[1].notes.len(), 1);
        assert_eq!(tracks[1].notes[0].pitch, 0.0, "the key itself, at pitch 0");
        assert!(!imported.message.contains("left out"), "{}", imported.message);
    }

    #[test]
    fn a_note_ended_on_its_own_tick_plays_one_step() {
        assert_eq!([Some(0), None, Some(48)].map(|ticks| note_length(ticks, 96.0)), [1.0, 1.0, 2.0]);
    }
}

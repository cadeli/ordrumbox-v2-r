//! A pattern as a Standard MIDI File (a song: `song_export.rs`): type 1,
//! 96 ticks per quarter note, a tempo track then one track per instrument,
//! the notes the pattern engine plays (loops, every/pos, retriggers,
//! arpeggios, euclidean fills), loop after loop.
//!
//! Drums go on channel 10 at their GM key, melodic instruments each on the
//! next free channel at the sample's root note (else C3), past the 15th sharing them again from the first; a name the
//! catalog does not know is a bass drum. The velocity LFO
//! scales the velocity, the pitch LFO adds semitones; notes last their length
//! (a step of their track by default), or
//! end where their key is struck again on their track, so that no key is
//! struck while it sounds. The tempo track carries the time signature (a
//! pattern of 3 or 5 beats is a measure of 3/4 or 5/4; of a multiple of 4,
//! measures of 4/4) and a text event that says which program wrote it.
//!
//! A pattern whose tracks play in auto mode gets its new lines loop after
//! loop, as when it plays or is exported as WAV: the caller's `before_pass`.

use ordrumbox_core::instruments::catalog;
use ordrumbox_core::midi_bytes::{
    DATA_MASK, META, META_END_OF_TRACK, META_TEMPO, META_TEXT, META_TIME_SIGNATURE, META_TRACK_NAME, NOTE_OFF, NOTE_ON,
    PROGRAM_CHANGE, status,
};
use ordrumbox_core::midi_keys::{C3_KEY, DRUM_CHANNEL};
use ordrumbox_core::num::clamp;
use ordrumbox_core::song::BEATS_PER_MEASURE;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Hit, Pattern, Rng, Scales, Track, expand_hits, lfo};

use super::Roots;
use super::smf::encode_vlq;

/// Ticks per quarter note: the division of the file's header.
pub const PPQN: u16 = 96;
/// File ticks per pattern tick.
const MIDI_RATIO: f64 = PPQN as f64 / TICK as f64;
/// The channels left to melodic instruments: all 16 but the drums'.
const MELODIC_CHANNELS: [u8; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];
/// Bass Drum 1.
const DEFAULT_NOTE: f64 = 36.0;
/// The largest tempo event value, microseconds per beat (24 bits).
const MAX_TEMPO_US: f64 = 16_777_215.0;
/// The text event of the tempo track that tells which program wrote the file.
pub const SIGNATURE: &str = "Made with orDrumbox";

/// `x` as a MIDI data byte: the nearest one, as live notes go out (NaN is 0).
fn data_byte(x: f64) -> u8 {
    x.round().clamp(0.0, 127.0) as u8
}

/// A length as the file holds it, on 32 bits: an event's data or a chunk,
/// far below (a pattern's notes, a name); past it, saturated.
fn saturated_u32(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

/// A meta event of `kind` holding `data`, `delta` ticks after the last one.
fn meta(delta: u32, kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = encode_vlq(delta);
    out.extend([META, kind]);
    out.extend(encode_vlq(saturated_u32(data.len())));
    out.extend(data);
    out
}

fn chunk(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = tag.to_vec();
    out.extend(saturated_u32(body.len()).to_be_bytes());
    out.extend(body);
    out
}

/// The events, then end of track.
fn track_chunk(mut events: Vec<u8>) -> Vec<u8> {
    events.extend(meta(0, META_END_OF_TRACK, &[]));
    chunk(b"MTrk", &events)
}

/// Where a track name plays.
#[derive(Debug, Clone, Copy)]
pub(super) struct Target {
    note: f64,
    channel: u8,
    program: Option<u8>,
}

/// The channel of the `index`th melodic instrument (0-based): the melodic
/// channels in order, then again from the first.
fn melodic_channel(index: usize) -> u8 {
    MELODIC_CHANNELS[index % MELODIC_CHANNELS.len()]
}

/// Each name once, in the order the names first come, with where it plays.
fn assign(names: &[&str], roots: &[(String, f64)]) -> Vec<(String, Target)> {
    let roots = Roots::new(roots);
    let c = catalog();
    let mut targets: Vec<(String, Target)> = Vec::new();
    let mut melodic_count = 0;
    for &name in names {
        if targets.iter().any(|(n, _)| n == name) {
            continue;
        }
        let instrument = c.by_track_name(name).filter(|i| !i.midi.is_empty());
        let target = match instrument {
            Some(instrument) => {
                let Some(mapping) = instrument.midi.first() else { continue };
                let drum_key = instrument.gm_drum_key();
                if instrument.is_drum || drum_key.is_some() {
                    let note = drum_key.map_or(C3_KEY, f64::from);
                    // No program: on this channel it would change the drum kit of them all.
                    Target { note, channel: DRUM_CHANNEL, program: None }
                } else {
                    melodic_count += 1;
                    let note = roots.root_note(name).unwrap_or(C3_KEY);
                    Target { note, channel: melodic_channel(melodic_count - 1), program: mapping.program }
                }
            }
            None => Target { note: DEFAULT_NOTE, channel: DRUM_CHANNEL, program: None },
        };
        targets.push((name.to_owned(), target));
    }
    targets
}

/// A note as written: its tick, how long it lasts in ticks, its key and
/// velocity bytes.
#[derive(Debug, Clone, Copy)]
pub(super) struct NoteEvent {
    tick: f64,
    length_ticks: f64,
    key: u8,
    velocity: u8,
}

/// Name, program, then note on/off pairs.
fn instrument_track(name: &str, target: Target, mut events: Vec<NoteEvent>) -> Vec<u8> {
    events.sort_by(|a, b| a.tick.total_cmp(&b.tick).then(a.key.cmp(&b.key)));
    // Notes of one key at one tick are one note, at the loudest velocity and the longest length.
    events.dedup_by(|later, kept| {
        let same = later.tick == kept.tick && later.key == kept.key;
        if same {
            kept.velocity = kept.velocity.max(later.velocity);
            kept.length_ticks = kept.length_ticks.max(later.length_ticks);
        }
        same
    });
    // A note ends its length later (a whole tick at least), or where its key is struck again.
    let mut next_strike = [f64::INFINITY; 128];
    let mut ends = vec![0.0; events.len()];
    for (end, e) in ends.iter_mut().zip(&events).rev() {
        let key = usize::from(e.key & DATA_MASK);
        *end = (e.tick + e.length_ticks.round().max(1.0)).min(next_strike[key]);
        next_strike[key] = e.tick;
    }
    // (tick, on, key, velocity)
    let mut raw: Vec<(f64, bool, u8, u8)> = Vec::with_capacity(events.len() * 2);
    for (e, &end) in events.iter().zip(&ends) {
        raw.push((e.tick, true, e.key, e.velocity));
        raw.push((end, false, e.key, 0));
    }
    // By tick, the note-offs before the note-ons; the sort is stable, so the
    // ons, and the offs, of one tick keep the notes' order (by key).
    raw.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut bytes = meta(0, META_TRACK_NAME, name.as_bytes());
    if let Some(program) = target.program {
        bytes.extend([0x00, status(PROGRAM_CHANGE, target.channel), program]);
    }
    let (on, off) = (status(NOTE_ON, target.channel), status(NOTE_OFF, target.channel));
    let mut cursor = 0.0;
    for (tick, is_on, key, velocity) in raw {
        // Ticks after the last event, whole (the ticks are), saturated.
        bytes.extend(encode_vlq((tick - cursor) as u32));
        cursor = tick;
        bytes.extend([if is_on { on } else { off }, key, velocity]);
    }
    track_chunk(bytes)
}

/// The MIDI note `hit` of `track` plays at transport tick `tick`, counted from
/// the start of the file, where its LFOs are read as when it plays; keyed for
/// `target`. `None` for a silent one, since a note-on at velocity 0 is a
/// note-off.
pub(super) fn note_event(hit: &Hit, track: &Track, target: &Target, tick: u64) -> Option<NoteEvent> {
    // Far under 2^53: the cast is exact.
    let tick = tick as f64;
    let mut velocity = hit.velocity;
    if let Some(l) = &track.volume_lfo {
        velocity = clamp(velocity * lfo::value(l, tick), 0.0, 1.0);
    }
    let mut pitch = hit.pitch + track.transpose;
    if let Some(l) = &track.transpose_lfo {
        pitch += lfo::value(l, tick);
    }
    let key = clamp(target.note + pitch, 0.0, 127.0);
    let velocity = (velocity * 127.0).round();
    if velocity.is_nan() || velocity < 1.0 {
        return None;
    }
    let step_ticks = f64::from(PPQN) / f64::from(track.steps_per_beat());
    Some(NoteEvent {
        tick: tick * MIDI_RATIO,
        length_ticks: hit.length_steps * step_ticks,
        key: data_byte(key),
        velocity: data_byte(velocity),
    })
}

/// The numerator of the time signature of a pattern of `beat_count` beats
/// (quarter notes): 4 for a multiple of 4, else the pattern is one measure.
fn signature_beats(beat_count: i32) -> u8 {
    let beats = u32::try_from(beat_count.max(1)).unwrap_or(1);
    let measure = if beats % BEATS_PER_MEASURE == 0 { BEATS_PER_MEASURE } else { beats };
    u8::try_from(measure).unwrap_or(u8::MAX)
}

/// A track of the file: its name, where it plays, its notes.
pub(super) type NamedTrack = (String, Target, Vec<NoteEvent>);

/// A track without notes yet for each of `names`, once, with where it plays
/// ([`assign`]).
pub(super) fn empty_tracks(names: &[&str], roots: &[(String, f64)]) -> Vec<NamedTrack> {
    assign(names, roots).into_iter().map(|(name, target)| (name, target, Vec::new())).collect()
}

/// The file of `tracks`, those without a note left out, under the tempo
/// track: named `title`, at `bpm`, in measures of `measure_beats` beats.
pub(super) fn file(title: &str, bpm: f64, measure_beats: u8, tracks: Vec<NamedTrack>) -> Vec<u8> {
    let chunks: Vec<Vec<u8>> = tracks
        .into_iter()
        .filter(|(_, _, events)| !events.is_empty())
        .map(|(name, target, events)| instrument_track(&name, target, events))
        .collect();

    // Format 1, the track count, the PPQN.
    let mut header = vec![0x00, 0x01];
    header.extend(u16::try_from(1 + chunks.len()).unwrap_or(u16::MAX).to_be_bytes());
    header.extend(PPQN.to_be_bytes());
    let mut bytes = chunk(b"MThd", &header);
    // Microseconds per beat, on the 24 bits of the tempo event (NaN is 0).
    let us = (60_000_000.0 / bpm).round().clamp(0.0, MAX_TEMPO_US) as u32;
    // The signature: beats a measure, a quarter note a beat, 24 clocks a beat, 8 32nds a quarter.
    let mut tempo = meta(0, META_TIME_SIGNATURE, &[measure_beats, 0x02, 0x18, 0x08]);
    tempo.extend(meta(0, META_TEMPO, &us.to_be_bytes()[1..]));
    tempo.extend(meta(0, META_TRACK_NAME, title.as_bytes()));
    tempo.extend(meta(0, META_TEXT, SIGNATURE.as_bytes()));
    bytes.extend(track_chunk(tempo));
    for chunk in chunks {
        bytes.extend(chunk);
    }
    bytes
}

/// Pattern `pattern` played `loops` times at `bpm` (the library's tempo).
/// `roots` are the samples' root notes (key, MIDI note); `rng` and `scales`
/// feed the pattern engine as when it plays. `before_pass` is called on the
/// export's own copy of the pattern before each loop, with its number from
/// 0: where the tracks in auto mode get their new lines.
pub fn export(
    pattern: &Pattern,
    bpm: f64,
    loops: u32,
    roots: &[(String, f64)],
    rng: &mut Rng,
    scales: &Scales,
    mut before_pass: impl FnMut(&mut Pattern, u64),
) -> Vec<u8> {
    let pattern_ticks = u64::from(TICK) * u64::from(pattern.beat_count().unsigned_abs());
    let any_solo = pattern.tracks.iter().any(|t| t.solo);
    let plays = |t: &Track| if any_solo { t.solo } else { !t.mute };
    let names: Vec<&str> = pattern.tracks.iter().filter(|t| plays(t)).map(|t| t.name.as_str()).collect();
    let mut tracks = empty_tracks(&names, roots);

    let mut played = pattern.clone();
    for pass in 0..loops {
        before_pass(&mut played, u64::from(pass));
        let flat = expand_hits(&played, pass, rng, scales);
        let first_tick = u64::from(pass) * pattern_ticks;
        for (&tick, notes) in &flat {
            let tick = first_tick + u64::from(tick);
            // A silent track may share its name with one that plays.
            for note in notes.iter().filter(|note| plays(&played.tracks[note.track])) {
                let track = &played.tracks[note.track];
                let plays_now = track.plays_by_lfo(tick, rng);
                let Some((_, target, events)) =
                    tracks.iter_mut().find(|(n, _, _)| *n == track.name).filter(|_| plays_now)
                else {
                    continue;
                };
                events.extend(note_event(note, track, target, tick));
            }
        }
    }

    file(pattern.display_name(), bpm, signature_beats(pattern.beat_count()), tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::{Note, Track};

    /// A pattern of one melodic track with notes of `lengths` steps.
    fn pattern(name: &str, lengths: &[f64]) -> Pattern {
        let mut track = Track::new(name, 2, 4);
        for (i, &length) in lengths.iter().enumerate() {
            track.notes.push(Note {
                beat: (i as i32) / 4,
                step: (i as i32) % 4,
                length_steps: length,
                pitch: 12.0 * f64::from(i as i32),
                ..Note::default()
            });
        }
        Pattern { name: Some("p".into()), beat_count: 2, tracks: vec![track], ..Pattern::default() }
    }

    /// The (tick, key, velocity) note events of `bytes`, in file order.
    fn note_events(bytes: &[u8]) -> Vec<(i64, u8, u8, bool)> {
        let midi = crate::midi::smf::parse(bytes);
        midi.tracks
            .iter()
            .flat_map(|events| events.iter())
            .filter_map(|e| match e.kind {
                crate::midi::smf::EventKind::Note { status, note, velocity, .. } => {
                    note.map(|n| (e.tick, n, velocity, status == NOTE_ON && velocity > 0))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_note_is_written_its_length_long() {
        let c = catalog();
        let name = c
            .instruments
            .iter()
            .map(|i| i.id.as_str())
            .find(|id| c.by_name(id).is_some_and(|i| !i.is_drum && !i.midi.is_empty()))
            .unwrap();
        let pattern = pattern(name, &[1.0, 2.5]);
        let bytes = export(&pattern, 120.0, 1, &[], &mut Rng::new(1), &Scales::default(), |_, _| {});
        // 2.5 steps at 4 a beat are 2.5 * 24 = 60 ticks.
        let events = note_events(&bytes);
        let ons: Vec<i64> = events.iter().filter(|(.., on)| *on).map(|(t, ..)| *t).collect();
        let offs: Vec<i64> = events.iter().filter(|(.., on)| !*on).map(|(t, ..)| *t).collect();
        assert_eq!(ons, [0, 24]);
        assert_eq!(offs, [24, 84]);
    }

    #[test]
    fn melodic_channels_skip_the_drums_and_stay_in_range() {
        let channels: Vec<u8> = (0..40).map(melodic_channel).collect();
        assert!(channels.iter().all(|&c| c < 16 && c != DRUM_CHANNEL));
        assert_eq!(&channels[..15], &MELODIC_CHANNELS);
        assert_eq!(channels[15], 0);
        assert_eq!(channels[9], 10);
    }

    #[test]
    fn a_repeated_name_keeps_its_channel() {
        let c = catalog();
        let melodic: Vec<&str> = c
            .instruments
            .iter()
            .map(|i| i.id.as_str())
            .filter(|id| c.by_name(id).is_some_and(|i| !i.is_drum && !i.midi.is_empty()))
            .take(2)
            .collect();
        assert_eq!(melodic.len(), 2);
        let names = [melodic[0], melodic[1], melodic[0]];
        let targets = assign(&names, &[]);
        let channels: Vec<u8> = targets.iter().map(|(_, t)| t.channel).collect();
        assert_eq!(channels, [0, 1]);
    }

    /// The data of the time signature event of `bytes`.
    fn signature(bytes: &[u8]) -> Vec<u8> {
        let midi = crate::midi::smf::parse(bytes);
        midi.tracks[0]
            .iter()
            .find_map(|e| match &e.kind {
                crate::midi::smf::EventKind::Meta { meta_type: Some(META_TIME_SIGNATURE), data } => Some(data.clone()),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn the_time_signature_follows_the_beats_of_the_pattern() {
        for (beat_count, numerator) in [(3, 3), (4, 4), (5, 5), (7, 7), (8, 4), (16, 4)] {
            let pattern = Pattern { beat_count, ..pattern("KICK", &[1.0]) };
            let bytes = export(&pattern, 120.0, 1, &[], &mut Rng::new(1), &Scales::default(), |_, _| {});
            assert_eq!(signature(&bytes), [numerator, 2, 24, 8], "{beat_count} beats");
        }
    }

    #[test]
    fn a_slow_lfo_goes_on_from_loop_to_loop() {
        // Loops of 2 beats: a square of two measures is up for 2 loops, then down for 2.
        let square = |min: f64, max: f64| {
            let json = format!(r#"{{"sync":"2/1","type":"square","phase":0.25,"min":{min},"max":{max}}}"#);
            ordrumbox_core::json::parse(&json).unwrap().as_object().cloned()
        };
        let mut pattern = pattern("KICK", &[1.0]);
        pattern.tracks[0].volume_lfo = square(0.5, 1.0);
        pattern.tracks[0].transpose_lfo = square(0.0, 12.0);
        let bytes = export(&pattern, 120.0, 4, &[], &mut Rng::new(1), &Scales::default(), |_, _| {});
        let ons: Vec<(u8, u8)> =
            note_events(&bytes).iter().filter(|(.., on)| *on).map(|&(_, key, velocity, _)| (key, velocity)).collect();
        let (up, down) = (ons[0], ons[2]);
        assert_eq!(ons, [up, up, down, down]);
        assert_eq!(up.0, down.0 + 12, "the octave of the transpose LFO");
        assert!(up.1 > down.1, "louder while the volume LFO is up");
    }

    #[test]
    fn each_loop_plays_the_pattern_as_before_pass_leaves_it() {
        // The hook moves the note one step further each loop, as auto mode changes a line.
        let mut numbers = Vec::new();
        let bytes =
            export(&pattern("KICK", &[1.0]), 120.0, 3, &[], &mut Rng::new(1), &Scales::default(), |p, number| {
                numbers.push(number);
                p.tracks[0].notes[0].step = i32::try_from(number).unwrap();
            });
        assert_eq!(numbers, [0, 1, 2]);
        let ons: Vec<i64> = note_events(&bytes).iter().filter(|(.., on)| *on).map(|(t, ..)| *t).collect();
        // A loop is 2 beats (192 ticks), a step 24 ticks.
        assert_eq!(ons, [0, 192 + 24, 384 + 48]);
    }
}

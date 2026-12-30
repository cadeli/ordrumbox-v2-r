//! MIDI files against `tests/fixtures/midi_rust.txt`: the parser's events of
//! the files in `tests/fixtures/midi/`, the exporter's bytes of the patterns
//! in `tests/fixtures/midi_exports.json`, and the patterns an import creates.
//! `cargo test -p ordrumbox-logic --test midi -- --ignored` writes the
//! snapshot, only when one of them changes on purpose.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ordrumbox_core::instruments::catalog;
use ordrumbox_core::json::{self, Object, Value};
use ordrumbox_core::midi_bytes::{META, META_TEXT, META_TRACK_NAME, NOTE_OFF, NOTE_ON, channel_of, kind_of};
use ordrumbox_core::midi_keys::C3_KEY;
use ordrumbox_core::names::normalize_name;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Hit, Library, Pattern, Rng, Scales, Track, expand_hits, lfo};
use ordrumbox_logic::midi::{self, PPQN, smf};

mod strict_smf;

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// The sample root notes and the patterns to export, with their loop count.
fn exports() -> Value {
    let text = std::fs::read_to_string(fixture_path("midi_exports.json")).expect("tests/fixtures/midi_exports.json");
    json::parse(&text).expect("fixture parses")
}

/// The MIDI files of `tests/fixtures/midi/`, by name.
fn files() -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(fixture_path("midi"))
        .expect("tests/fixtures/midi/")
        .map(|entry| {
            let path = entry.expect("entry").path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            (name, std::fs::read(&path).expect("read"))
        })
        .filter(|(name, _)| name.ends_with(".mid"))
        .collect();
    files.sort();
    files
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(fixture_path("midi").join(name)).expect("a fixture file")
}

fn items<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).unwrap_or_else(|| panic!("no {key}"))
}

fn num(n: impl Into<f64>) -> Value {
    Value::Number(n.into())
}

fn roots(exports: &Value) -> Vec<(String, f64)> {
    items(exports, "sounds")
        .iter()
        .filter_map(|s| Some((s.get("key")?.as_str()?.to_owned(), s.get("rootMidi")?.as_f64()?)))
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// An event, its unset fields left out.
fn event_out(event: &smf::Event) -> Value {
    let mut o = Object::new();
    o.insert("absTick", num(event.tick as f64));
    match &event.kind {
        smf::EventKind::Meta { meta_type, data } => {
            o.insert("type", Value::from("meta"));
            if let Some(t) = meta_type {
                o.insert("metaType", num(*t));
            }
            o.insert("data", Value::Array(data.iter().map(|&b| num(b)).collect()));
        }
        smf::EventKind::Program { status, channel, program } => {
            o.insert("type", Value::from("midi"));
            o.insert("status", num(*status));
            o.insert("channel", num(*channel));
            if let Some(p) = program {
                o.insert("program", num(*p));
            }
        }
        smf::EventKind::Note { status, channel, note, velocity } => {
            o.insert("type", Value::from("midi"));
            o.insert("status", num(*status));
            o.insert("channel", num(*channel));
            if let Some(n) = note {
                o.insert("note", num(*n));
            }
            o.insert("velocity", num(*velocity));
        }
    }
    Value::Object(o)
}

/// What the parser reads of a file: header, events, names, note-ons, programs.
fn parsed(bytes: &[u8]) -> Value {
    let midi = smf::parse(bytes);
    let mut header = Object::new();
    header.insert("format", num(midi.header.format));
    header.insert("trackCount", num(midi.header.track_count));
    header.insert("division", num(midi.header.division));
    let tracks = midi.tracks.iter().map(|events| Value::Array(events.iter().map(event_out).collect())).collect();
    // A track with no name is written "", as the snapshot has it.
    let names = midi.track_names.iter().map(|n| Value::from(n.as_deref().unwrap_or(""))).collect();
    let notes = midi
        .note_ons()
        .iter()
        .map(|n| {
            let mut o = Object::new();
            o.insert("absTick", num(n.tick as f64));
            o.insert("channel", num(n.channel));
            o.insert("note", num(n.note));
            o.insert("velocity", num(n.velocity));
            o.insert("trackIdx", num(n.track as f64));
            Value::Object(o)
        })
        .collect();
    let programs =
        midi.program_changes().iter().map(|(c, p)| Value::Array(vec![num(*c), p.map_or(Value::Null, num)])).collect();
    let mut o = Object::new();
    o.insert("header", Value::Object(header));
    o.insert("tracks", Value::Array(tracks));
    o.insert("trackNames", Value::Array(names));
    o.insert("notes", Value::Array(notes));
    o.insert("programs", Value::Array(programs));
    Value::Object(o)
}

/// What an import makes of a file: its patterns and message, or its warning.
fn imported(name: &str, bytes: &[u8], roots: &[(String, f64)]) -> Value {
    let mut o = Object::new();
    match midi::import(name, bytes, roots) {
        Err(warning) => {
            o.insert("warning", Value::from(warning.as_str()));
        }
        Ok(imported) => {
            o.insert("message", Value::from(imported.message.as_str()));
            o.insert("patterns", Value::Array(imported.patterns.iter().map(|p| p.to_json()).collect()));
        }
    }
    Value::Object(o)
}

/// The parser, the importer and the exporter as this code runs them, one line each.
fn rust_snapshot() -> Vec<String> {
    let exports = exports();
    let roots = roots(&exports);
    let files = files();
    let mut lines = Vec::new();
    for (name, bytes) in &files {
        lines.push(format!("parse {name} {}", parsed(bytes).to_json()));
    }
    for (name, bytes) in &files {
        lines.push(format!("import {name} {}", imported(name, bytes, &roots).to_json()));
    }
    for (pattern, bpm, loops) in export_cases(&exports) {
        let bytes = export(&pattern, bpm, loops, &roots);
        lines.push(format!("export {} x{loops} {}", pattern.id, hex(&bytes)));
    }
    lines
}

/// Writes `midi_rust.txt` from the code as it is: `cargo test -p
/// ordrumbox-logic --test midi -- --ignored`, when the parser, the import or
/// the export changes on purpose (`DEVELOPMENT.md`, "Snapshots").
#[test]
#[ignore = "writes the snapshot"]
fn write_the_snapshot() {
    std::fs::write(fixture_path("midi_rust.txt"), rust_snapshot().join("\n") + "\n").expect("written");
}

#[test]
fn parser_import_and_export_match_the_snapshot() {
    let text = std::fs::read_to_string(fixture_path("midi_rust.txt")).expect("tests/fixtures/midi_rust.txt");
    let expected: Vec<&str> = text.lines().collect();
    let actual = rust_snapshot();
    assert!(actual.len() > 120, "{} lines", actual.len());
    assert_eq!(actual.len(), expected.len(), "snapshot lines");
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual, expected);
    }
}

/// The export cases of `midi_exports.json`. Each one: its pattern, its
/// tempo (the source's, which the library takes) and its loops.
fn export_cases(exports: &Value) -> Vec<(Pattern, f64, u32)> {
    items(exports, "exports")
        .iter()
        .map(|case| {
            let mut wrapper = Object::new();
            wrapper.insert("patterns", Value::Array(vec![case.get("source").unwrap().clone()]));
            let (mut library, _) = Library::from_json(&Value::Object(wrapper));
            let loops = case.get("loops").and_then(Value::as_f64).unwrap() as u32;
            (library.patterns.remove(0), library.bpm, loops)
        })
        .collect()
}

#[test]
fn the_notes_of_one_tick_are_written_offs_first_then_by_key() {
    let exports = exports();
    let roots = roots(&exports);
    for (pattern, bpm, _) in export_cases(&exports) {
        let bytes = export(&pattern, bpm, 3, &roots);
        for events in smf::parse(&bytes).tracks {
            // (tick, on, key) of each note event, in file order.
            let notes: Vec<(u64, bool, u8)> = events
                .iter()
                .filter_map(|e| match e.kind {
                    smf::EventKind::Note { status, note: Some(note), .. } => {
                        Some((e.tick as u64, kind_of(status) == NOTE_ON, note))
                    }
                    _ => None,
                })
                .collect();
            assert!(notes.is_sorted(), "{}: {notes:?}", pattern.id);
        }
    }
}

/// One event of a track chunk: its absolute tick and its bytes, status first
/// (a meta event: 0xff, its type, then its data, without the length).
type RawEvent = (u64, Vec<u8>);

/// The track chunks of an export, once `strict_smf` accepts the file, and
/// what the exporter writes past the spec: format 1 at 96 PPQN, a first track
/// of meta events only (the tempo map) signed by orDrumbox, then instrument
/// tracks of a name at tick 0 and channel messages, no key struck while it
/// sounds on its channel.
fn strict_tracks(bytes: &[u8]) -> Result<Vec<Vec<RawEvent>>, String> {
    let file = strict_smf::validate(bytes)?;
    if (file.format, file.division) != (1, PPQN) {
        return Err(format!("format {}, division {}", file.format, file.division));
    }
    let signature = strict_smf::Kind::Meta { meta_type: META_TEXT, data: midi::SIGNATURE.as_bytes().to_vec() };
    if !file.tracks[0].iter().any(|e| e.tick == 0 && e.kind == signature) {
        return Err("no orDrumbox signature at tick 0 of the tempo track".into());
    }
    let mut tracks = Vec::new();
    for (index, events) in file.tracks.into_iter().enumerate() {
        let raw: Vec<RawEvent> = events
            .into_iter()
            .map(|e| match e.kind {
                strict_smf::Kind::Channel(message) if index > 0 => Ok((e.tick, message)),
                strict_smf::Kind::Meta { meta_type, data } => Ok((e.tick, [vec![META, meta_type], data].concat())),
                other => Err(format!("track {index}: {other:x?}")),
            })
            .collect::<Result<_, _>>()?;
        if index > 0 && !matches!(raw.first(), Some((0, e)) if e[..2] == [META, META_TRACK_NAME]) {
            return Err(format!("track {index} does not start with its name"));
        }
        let mut sounding = [[false; 128]; 16];
        for (tick, e) in raw.iter().filter(|(_, e)| matches!(kind_of(e[0]), NOTE_ON | NOTE_OFF)) {
            let key = &mut sounding[usize::from(channel_of(e[0]))][usize::from(e[1])];
            let is_struck = kind_of(e[0]) == NOTE_ON && e[2] > 0;
            if is_struck && *key {
                return Err(format!("track {index}: key {} struck again while it sounds, at tick {tick}", e[1]));
            }
            *key = is_struck;
        }
        tracks.push(raw);
    }
    Ok(tracks)
}

/// Where the notes of track name `name` go, by the rules of `docs/user-manual.html`
/// ("MIDI in and out"): a drum on channel 10 at its GM key; a melodic instrument on
/// the next channel but 10 (the 16th melodic one shares channel 1 again) at
/// the sample's root note, else C3; an unknown name a bass drum. Channel (0-based), base note.
fn target(name: &str, roots: &[(String, f64)], melodic_count: &mut u8) -> (u8, f64) {
    let upper = normalize_name(name);
    let c = catalog();
    let named = c.by_exact_id(&upper).filter(|i| !i.midi.is_empty()).or_else(|| c.by_name(&upper));
    match named.filter(|i| !i.midi.is_empty()) {
        Some(instrument) if instrument.is_drum || instrument.midi[0].key.is_some() => {
            (9, instrument.midi[0].key.map_or(C3_KEY, |k| k as f64))
        }
        Some(_) => {
            let channel = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15][usize::from(*melodic_count) % 15];
            *melodic_count += 1;
            let root = roots.iter().find(|(key, _)| upper.contains(&key.to_uppercase())).map(|r| r.1);
            (channel, root.unwrap_or(C3_KEY))
        }
        None => (9, 36.0),
    }
}

/// A note as a file holds it: tick, key, velocity.
type FileNote = (u64, u8, u8);
/// How long the note of a key struck at a tick lasts, in ticks.
type Lengths = BTreeMap<(u64, u8), u64>;

/// The notes an instrument track of a file must hold.
struct ExpectedTrack {
    name: String,
    /// The channel, 0-based.
    channel: u8,
    notes: Vec<FileNote>,
    lengths: Lengths,
}

/// The notes the engine plays on the tracks of one name, the file's track.
struct Played {
    name: String,
    /// The channel, 0-based.
    channel: u8,
    /// The key of pitch 0.
    base: f64,
    /// The notes, with their lengths in file ticks.
    notes: Vec<(FileNote, u64)>,
}

/// The notes each instrument track of the file must hold, straight from the
/// pattern engine: by track name, in the order the names first come, the
/// flat notes of every playing track of that name, pass after pass, on that
/// name's channel; the notes of one key at one tick as one, at the loudest
/// velocity and the longest length (a note lasts its `lengthSteps` steps of
/// its track, a whole tick at least).
fn expected_tracks(pattern: &Pattern, loops: u32, roots: &[(String, f64)]) -> Vec<ExpectedTrack> {
    let any_solo = pattern.tracks.iter().any(|t| t.solo);
    let plays: Vec<bool> = pattern.tracks.iter().map(|t| if any_solo { t.solo } else { !t.mute }).collect();
    let mut melodic_count = 0;
    let mut by_name: Vec<Played> = Vec::new();
    for track in pattern.tracks.iter().zip(&plays).filter(|(_, plays)| **plays).map(|(t, _)| t) {
        // A repeated name keeps the channel it was given first.
        if !by_name.iter().any(|played| played.name == track.name) {
            let (channel, base) = target(&track.name, roots, &mut melodic_count);
            by_name.push(Played { name: track.name.clone(), channel, base, notes: Vec::new() });
        }
    }
    let mut rng = Rng::new(1);
    let midi_ratio = u64::from(PPQN) / u64::from(TICK);
    for pass in 0..loops {
        let first_tick = u64::from(pass) * u64::from(TICK) * u64::try_from(pattern.beat_count).unwrap();
        for (&tick, hits) in &expand_hits(pattern, pass, &mut rng, &Scales::default()) {
            for hit in hits.iter().filter(|h| plays[h.track]) {
                let track = &pattern.tracks[hit.track];
                let played = by_name.iter_mut().find(|played| played.name == track.name).unwrap();
                let tick = first_tick + u64::from(tick);
                if let Some(((key, velocity), length)) = file_note(track, hit, tick, played.base) {
                    played.notes.push(((tick * midi_ratio, key, velocity), length));
                }
            }
        }
    }
    by_name
        .into_iter()
        .filter(|played| !played.notes.is_empty())
        .map(|Played { name, channel, notes, .. }| {
            let (notes, lengths) = merged(notes);
            ExpectedTrack { name, channel, notes, lengths }
        })
        .collect()
}

/// The key, velocity and length in file ticks of `hit` of `track` at transport
/// tick `tick`, its key from the track's `base` note, its LFOs applied;
/// `None` for a silent note, which is not written (a note-on at velocity 0
/// would be a note-off).
fn file_note(track: &Track, hit: &Hit, tick: u64, base: f64) -> Option<((u8, u8), u64)> {
    let mut velocity = hit.velocity;
    if let Some(l) = &track.volume_lfo {
        velocity = (velocity * lfo::value(l, tick as f64)).clamp(0.0, 1.0);
    }
    let mut pitch = hit.pitch + track.transpose;
    if let Some(l) = &track.transpose_lfo {
        pitch += lfo::value(l, tick as f64);
    }
    let key = (base + pitch).round().clamp(0.0, 127.0) as u8;
    let velocity = (velocity * 127.0).round() as u8;
    let step_ticks = f64::from(PPQN) / f64::from(track.steps_per_beat());
    let length = (hit.length_steps * step_ticks).round().max(1.0) as u64;
    (velocity > 0).then_some(((key, velocity), length))
}

/// `notes` with their lengths, those of one key at one tick as one, at the
/// loudest velocity and the longest length.
fn merged(notes: Vec<(FileNote, u64)>) -> (Vec<FileNote>, Lengths) {
    let mut loudest: BTreeMap<(u64, u8), u8> = BTreeMap::new();
    let mut lengths = Lengths::new();
    for ((tick, key, velocity), length) in notes {
        let v = loudest.entry((tick, key)).or_default();
        *v = (*v).max(velocity);
        let l = lengths.entry((tick, key)).or_default();
        *l = (*l).max(length);
    }
    let notes = loudest.into_iter().map(|((tick, key), velocity)| (tick, key, velocity)).collect();
    (notes, lengths)
}

#[test]
fn every_export_is_a_strict_file_of_the_notes_the_engine_plays() {
    let exports = exports();
    let roots = roots(&exports);
    let cases = export_cases(&exports);
    assert!(cases.len() > 80);
    let mut failures = Vec::new();
    for (pattern, bpm, loops) in &cases {
        let at = format!("{} × {loops}", pattern.id);
        let bytes = export(pattern, *bpm, *loops, &roots);
        let tracks = match strict_tracks(&bytes) {
            Ok(tracks) => tracks,
            Err(e) => {
                failures.push(format!("{at}: {e}"));
                continue;
            }
        };
        let expected = expected_tracks(pattern, *loops, &roots);
        let names: Vec<String> = tracks[1..]
            .iter()
            .map(|events| match events.first() {
                Some((0, e)) if e[..2] == [META, META_TRACK_NAME] => {
                    String::from_utf8(e[2..].to_vec()).unwrap_or_default()
                }
                _ => String::new(),
            })
            .collect();
        let want: Vec<&String> = expected.iter().map(|e| &e.name).collect();
        if names.iter().collect::<Vec<_>>() != want {
            failures.push(format!("{at}: tracks {names:?}, want {want:?}"));
            continue;
        }
        for (events, expected) in tracks[1..].iter().zip(&expected) {
            compare_track(&at, events, expected, &mut failures);
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// Compare the events of a file's track with the `expected` one: its
/// channel, its note-ons, its note-offs; what differs goes to `failures`,
/// said at `at`.
fn compare_track(at: &str, events: &[RawEvent], expected: &ExpectedTrack, failures: &mut Vec<String>) {
    let ExpectedTrack { name, channel, notes: want, lengths } = expected;
    let mut ons: Vec<FileNote> = Vec::new();
    let mut offs: Vec<(u64, u8)> = Vec::new();
    for (tick, e) in events.iter().filter(|(_, e)| e[0] != META) {
        if channel_of(e[0]) != *channel {
            failures.push(format!("{at} {name}: {e:x?} on channel {}, want {channel}", channel_of(e[0])));
        }
        match kind_of(e[0]) {
            NOTE_ON if e[2] > 0 => ons.push((*tick, e[1], e[2])),
            NOTE_ON | NOTE_OFF => offs.push((*tick, e[1])),
            _ => {}
        }
    }
    let mut want = want.clone();
    want.sort_unstable();
    ons.sort_unstable();
    if ons != want {
        let first = ons.iter().zip(&want).position(|(a, b)| a != b).unwrap_or(ons.len().min(want.len()));
        failures.push(format!(
            "{at} {name}: {} notes, want {}; first difference at {first}: {:?} vs {:?}",
            ons.len(),
            want.len(),
            ons.get(first),
            want.get(first)
        ));
    }
    // A note lasts its length, or ends where its key is struck again.
    let mut ends: Vec<(u64, u8)> = want
        .iter()
        .map(|&(tick, key, _)| {
            let next = want.iter().filter(|n| n.1 == key && n.0 > tick).map(|n| n.0).min();
            let end = tick + lengths[&(tick, key)];
            (next.map_or(end, |next| next.min(end)), key)
        })
        .collect();
    ends.sort_unstable();
    offs.sort_unstable();
    if offs != ends {
        failures.push(format!("{at} {name}: {} note-offs, want {}", offs.len(), ends.len()));
    }
}

#[test]
fn track_names_are_written_in_utf8_and_read_in_utf8_or_latin1() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"tracks":[{"name":"Caisse claire é ☃","notes":[{}]}]}]}"#).unwrap();
    let bytes = export(&library.patterns[0], library.bpm, 1, &[]);
    assert_eq!(smf::parse(&bytes).track_names[1].as_deref(), Some("Caisse claire é ☃"));
    // An older file's Latin-1 name: 0xe9 alone is not UTF-8.
    let mut latin1 =
        ordrumbox_test_support::smf(0, 1, 96, &[&[0, 0xff, 0x03, 0x03, b'c', b'a', 0xe9, 0, 0xff, 0x2f, 0]]);
    assert_eq!(smf::parse(&latin1).track_names, [Some("caé".to_owned())]);
    latin1[28] = b'f';
    assert_eq!(smf::parse(&latin1).track_names, [Some("caf".to_owned())]);
}

/// `pattern` exported at `bpm`, `loops` times, with `roots`, the
/// generator's seed 1 and the shipped scales.
fn export(pattern: &Pattern, bpm: f64, loops: u32, roots: &[(String, f64)]) -> Vec<u8> {
    midi::export(pattern, bpm, loops, roots, &mut Rng::new(1), &Scales::default(), |_, _| {})
}

/// The import message says so when notes past beat 512 are left out.
const CUT_NOTE: &str = ", notes past beat 512 left out";

/// A type 0 file of `division` holding a kick on beat 0 and one at `last_tick`.
fn two_kicks(division: u16, last_tick: u32) -> Vec<u8> {
    let mut events = vec![0x00, 0x99, 36, 100];
    events.extend(smf::encode_vlq(last_tick));
    events.extend([0x99, 36, 100, 0x00, 0xff, 0x2f, 0x00]);
    ordrumbox_test_support::smf(0, 1, division, &[&events])
}

#[test]
fn a_file_not_timed_in_ticks_per_beat_is_refused() {
    for division in [0u16, 0xe728, 0xe250] {
        let refused = midi::import("smpte.mid", &two_kicks(division, 96), &[]).unwrap_err();
        assert!(refused.starts_with("MIDI timing not supported"), "{division:#x}: {refused}");
    }
    assert!(midi::import("ppqn.mid", &two_kicks(96, 96), &[]).is_ok());
}

#[test]
fn notes_past_the_last_pattern_are_announced() {
    let last_beat = |imported: &midi::Imported| {
        let kicks = imported.patterns.iter().enumerate().flat_map(|(p, pattern)| {
            pattern.tracks[0].notes.iter().map(move |n| i32::try_from(p).unwrap() * pattern.beat_count + n.beat)
        });
        kicks.max().unwrap()
    };
    let fits = midi::import("fits.mid", &two_kicks(PPQN, 511 * u32::from(PPQN)), &[]).unwrap();
    assert_eq!(fits.patterns.len(), 16);
    assert_eq!(last_beat(&fits), 511);
    assert!(!fits.message.ends_with(CUT_NOTE), "{}", fits.message);

    let cut = midi::import("cut.mid", &two_kicks(PPQN, 512 * u32::from(PPQN)), &[]).unwrap();
    assert_eq!(cut.patterns.len(), 16);
    assert_eq!(last_beat(&cut), 0, "the kick on beat 512 has no pattern");
    assert_eq!(cut.message, format!("MIDI imported: 1 track into 16 patterns{CUT_NOTE}"));
}

#[test]
fn a_damaged_file_is_imported_or_refused_never_a_panic() {
    // A drum channel, melodic programs and running status; a format 0 file;
    // sysex and meta events: most of the parser's paths.
    for name in ["band-format1.mid", "drums-format0.mid", "sysex-and-oddities.mid"] {
        let bytes = file(name);
        let mut damaged: Vec<Vec<u8>> = (0..bytes.len()).map(|n| bytes[..n].to_vec()).collect();
        for at in 0..bytes.len() {
            for value in [0x00, 0x7f, 0x80, 0xff] {
                let mut copy = bytes.clone();
                copy[at] = value;
                damaged.push(copy);
            }
        }
        let mut rng = Rng::new(7);
        for _ in 0..2000 {
            let mut copy = bytes.clone();
            for _ in 0..4 {
                let at = (rng.next_u64() % copy.len() as u64) as usize;
                copy[at] = rng.next_u64() as u8;
            }
            damaged.push(copy);
        }
        for (case, file) in damaged.iter().enumerate() {
            let outcome = std::panic::catch_unwind(|| midi::import("damaged.mid", file, &[]));
            assert!(outcome.is_ok(), "{name}, case {case} panics: {file:?}");
        }
    }
}

/// The keys a pattern strikes and when, as an export writes them, whatever their track.
fn struck_keys(pattern: &Pattern, roots: &[(String, f64)]) -> Vec<(u64, u8)> {
    let mut keys: Vec<(u64, u8)> = expected_tracks(pattern, 1, roots)
        .into_iter()
        .flat_map(|track| track.notes)
        .map(|(tick, key, _)| (tick, key))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

#[test]
fn an_imported_file_exported_and_imported_again_strikes_the_same_keys() {
    let roots = roots(&exports());
    let mut patterns = 0;
    for (name, bytes) in files() {
        let Ok(first) = midi::import(&name, &bytes, &roots) else { continue };
        for (p, pattern) in first.patterns.iter().enumerate() {
            if pattern.tracks.iter().all(|track| track.notes.is_empty()) {
                continue;
            }
            let at = format!("{name}, pattern {p}");
            let exported = export(pattern, 120.0, 1, &roots);
            let again = midi::import(&name, &exported, &roots).unwrap_or_else(|e| panic!("{at}: {e}"));
            assert_eq!(again.patterns.len(), 1, "{at}: one pattern out, one pattern in");
            // The tracks may differ: several instruments share a key, and a
            // key comes back as one track.
            assert_eq!(struck_keys(&again.patterns[0], &roots), struck_keys(pattern, &roots), "{at}");
            patterns += 1;
        }
    }
    assert!(patterns > 20, "{patterns} patterns went round");
}

#[test]
fn an_import_of_more_tracks_than_play_says_so() {
    // Two channels of drum programs, a track per key.
    let mut events = Vec::new();
    for channel in 0..4_u8 {
        events.extend([0x00, 0xc0 | channel, 118]);
        for key in 35..=81_u8 {
            events.extend([0x00, 0x90 | channel, key, 100]);
        }
    }
    let imported = midi::import("many.mid", &ordrumbox_test_support::smf(0, 1, 96, &[&events]), &[]).unwrap();
    assert!(imported.track_count > 64, "{}", imported.track_count);
    assert!(imported.message.contains("only the first 64 play"), "{}", imported.message);
}

/// The file of the pattern of `tracks` (JSON), played once.
fn exported(tracks: &str) -> Vec<u8> {
    let (library, _) = Library::parse(&format!(r#"{{"patterns":[{{"name":"p","tracks":[{tracks}]}}]}}"#)).unwrap();
    export(&library.patterns[0], 120.0, 1, &[])
}

/// The keys struck in `bytes`, in file order.
fn keys(bytes: &[u8]) -> Vec<u8> {
    smf::parse(bytes).note_ons().iter().map(|n| n.note).collect()
}

#[test]
fn a_drum_goes_out_at_its_own_key_and_comes_back_as_itself() {
    // Every instrument with a key of its own: the others share one (BONGOS, HI_BONGOS).
    let c = catalog();
    let mut count = 0;
    for instrument in &c.instruments {
        let Some(key) = instrument.gm_drum_key() else { continue };
        let bytes = exported(&format!(r#"{{"name":"{}","notes":[{{}}]}}"#, instrument.id));
        assert_eq!(keys(&bytes), [key], "{}", instrument.id);
        if c.by_midi_key(9, key).is_some_and(|i| i.id == instrument.id) {
            let back = midi::import("a.mid", &bytes, &[]).unwrap();
            assert_eq!(back.patterns[0].tracks[0].name, instrument.id);
            count += 1;
        }
    }
    assert!(count >= 28, "{count}");
    let numbered = r#"{"name":"RIMSHOT 2","notes":[{}]},{"name":"CHHK","notes":[{"beat":1}]}"#;
    assert_eq!(keys(&exported(numbered)), [37, 44]);
    // A program on the drum channel would change the kit of every drum.
    let programs = smf::parse(&exported(r#"{"name":"SCRATCH","notes":[{}]}"#)).program_changes();
    assert!(programs.iter().all(|(channel, _)| *channel != 9), "{programs:?}");
}

#[test]
fn a_muted_track_stays_out_beside_one_of_its_name() {
    let tracks = r#"{"name":"KICK","notes":[{}]},{"name":"KICK","mute":true,"notes":[{"beat":1},{"beat":2}]}"#;
    assert_eq!(keys(&exported(tracks)).len(), 1);
    assert_eq!(keys(&exported(&tracks.replace("mute", "solo"))).len(), 2, "the one in solo alone");
    let both = tracks.replace(r#""mute":true"#, r#""mute":true,"solo":true"#);
    assert_eq!(keys(&exported(&both)).len(), 2, "its solo wins over its mute");
}

#[test]
fn a_fractional_pitch_goes_to_the_nearest_key() {
    let notes = r#"{"name":"BASS","notes":[{"pitch":0.9},{"beat":1,"pitch":-0.1},{"beat":2,"pitch":-0.9}]}"#;
    assert_eq!(keys(&exported(notes)), [49, 48, 47]);
}

#[test]
fn an_import_says_how_many_notes_leave_their_place() {
    let triplets = exported(r#"{"name":"KICK","stepsPerBeat":3,"notes":[{},{"step":1},{"step":2},{"beat":1}]}"#);
    let message = midi::import("a.mid", &triplets, &[]).unwrap().message;
    assert_eq!(message, "MIDI imported: 1 track, 2 notes off the 1/16 grid moved to the nearest step");
    let straight = exported(r#"{"name":"KICK","notes":[{},{"step":1},{"step":3}]}"#);
    assert_eq!(midi::import("a.mid", &straight, &[]).unwrap().message, "MIDI imported: 1 track");
}

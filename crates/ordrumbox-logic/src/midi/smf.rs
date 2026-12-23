//! Reading Standard MIDI Files, with its
//! leniency: chunks are walked by their declared lengths, reads past the end
//! of the file give `None`, sysex events are skipped by their length, and only
//! meta, program and note events are known (any other status is read as a
//! two-byte event). What the leniency reads past or leaves out is counted
//! (`Faults`).

use ordrumbox_core::midi_bytes::{
    CHANNEL_PRESSURE, DATA_MASK, KEY_COUNT, META, META_TRACK_NAME, NOTE_OFF, NOTE_ON, PROGRAM_CHANGE, SYSEX,
    SYSEX_ESCAPE, channel_of, kind_of,
};
use std::collections::{HashMap, VecDeque};

/// Bytes read past the end of a track the file does not hold: beyond this,
/// a declared length is taken as garbage.
const MAX_PHANTOM_BYTES: usize = 64 * 1024;

/// The header chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub format: u16,
    pub track_count: u16,
    /// Ticks per quarter note.
    pub division: u16,
}

/// What an event is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventKind {
    /// `FF type length data` (`type` missing at the end of the file).
    Meta { meta_type: Option<u8>, data: Vec<u8> },
    /// A one-data-byte event (`0xC0` program change, `0xD0` channel pressure).
    Program { status: u8, channel: u8, program: Option<u8> },
    /// Any other status, read as two data bytes (note on/off, controllers…).
    Note { status: u8, channel: u8, note: Option<u8>, velocity: u8 },
}

/// One event of a track, at its absolute tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub tick: i64,
    pub kind: EventKind,
}

/// The events a lenient reading did not read whole, over all tracks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Faults {
    /// Events that start in the file and end past it, or past their track for
    /// a meta event (their missing bytes
    /// read as 0, or as missing). The events of a track declared longer than
    /// the file that start past its end are read too, but not counted: no
    /// byte of theirs is in the file.
    pub truncated_count: usize,
    /// Data bytes with no running status to read them by, skipped as
    /// two-byte events.
    pub ignored_count: usize,
    /// Note and program events with a data byte over 127, read without its
    /// high bit.
    pub masked_count: usize,
}

/// A parsed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Midi {
    pub header: Header,
    pub tracks: Vec<Vec<Event>>,
    /// Each track's first name event (`FF 03`), as UTF-8 or Latin-1, if it has one.
    pub track_names: Vec<Option<String>>,
    pub faults: Faults,
}

/// A note-on with a velocity and, when the file pairs it with a note-off,
/// how long it lasts in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteOn {
    pub tick: i64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub track: usize,
    /// Ticks from the note-on to the matching note-off, `None` without one.
    pub duration: Option<i64>,
}

fn byte(bytes: &[u8], at: usize) -> Option<u8> {
    bytes.get(at).copied()
}

/// The 7 bits of the data byte at `at`.
fn data_byte(bytes: &[u8], at: usize) -> Option<u8> {
    byte(bytes, at).map(|b| b & DATA_MASK)
}

/// Value and bytes read (a missing byte reads as 0 and ends it).
#[must_use]
pub fn decode_vlq(bytes: &[u8], offset: usize) -> (u32, usize) {
    let (mut value, mut read) = (0u32, 0usize);
    loop {
        let b = byte(bytes, offset + read).unwrap_or(0);
        // Past 4 bytes (28 bits, the most a file may use) the high bits drop out.
        value = (value << 7) | u32::from(b & 0x7f);
        read += 1;
        if b & 0x80 == 0 {
            return (value, read);
        }
    }
}

/// `value` as a MIDI variable-length quantity.
#[must_use]
pub fn encode_vlq(mut value: u32) -> Vec<u8> {
    // Seven bits a byte, the lowest first, then reversed: the highest goes first.
    let mut bytes = vec![(value & 0x7f) as u8];
    value >>= 7;
    while value > 0 {
        bytes.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    bytes.reverse();
    bytes
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    (0..4).fold(0u32, |v, i| (v << 8) | u32::from(byte(bytes, at + i).unwrap_or(0)))
}

fn read_u16(bytes: &[u8], at: usize) -> u16 {
    (u16::from(byte(bytes, at).unwrap_or(0)) << 8) | u16::from(byte(bytes, at + 1).unwrap_or(0))
}

/// The events of a track chunk's `length` bytes, with what they leave
/// unread added to `faults`.
fn parse_track(bytes: &[u8], start: usize, length: usize, faults: &mut Faults) -> Vec<Event> {
    let end = start.saturating_add(length).min(bytes.len().max(start) + MAX_PHANTOM_BYTES);
    let mut events = Vec::new();
    let (mut pos, mut tick, mut running) = (start, 0i64, None);
    while pos < end {
        let is_in_file = pos < bytes.len();
        let (delta, read) = decode_vlq(bytes, pos);
        pos += read;
        tick += i64::from(delta);
        let status = match byte(bytes, pos) {
            Some(b) if b & 0x80 != 0 => {
                pos += 1;
                running = Some(b);
                b
            }
            _ => match running {
                Some(status) => status,
                None => {
                    // A data byte with no status to read it by.
                    pos += 2;
                    count_skipped(pos, bytes.len(), is_in_file, faults);
                    continue;
                }
            },
        };
        let (kind, next) = event_body(bytes, (pos, end), status);
        if matches!(kind, Some(EventKind::Note { .. } | EventKind::Program { .. })) {
            let data = bytes.get(pos.min(bytes.len())..next.min(bytes.len())).unwrap_or_default();
            faults.masked_count += usize::from(data.iter().any(|b| b & !DATA_MASK != 0));
        }
        if matches!(kind, Some(EventKind::Meta { .. }) | None) {
            // Meta and sysex events cancel running status.
            running = None;
        }
        events.extend(kind.map(|kind| Event { tick, kind }));
        pos = next;
        let is_meta_cut = matches!(events.last(), Some(Event { kind: EventKind::Meta { .. }, .. })) && pos > end;
        if is_in_file && (pos > bytes.len() || is_meta_cut) {
            faults.truncated_count += 1;
        }
    }
    events
}

/// Data skipped for want of a status, up to `pos`: ignored inside the file,
/// a truncation when the track ends past it.
fn count_skipped(pos: usize, file_length: usize, is_in_file: bool, faults: &mut Faults) {
    if pos <= file_length {
        faults.ignored_count += 1;
    } else if is_in_file {
        faults.truncated_count += 1;
    }
}

/// The event of `status` whose data starts at `pos`, in a track that ends at
/// `end`, `None` for a sysex (skipped by its length), and the position past
/// it. A data byte keeps its low 7 bits, and a meta event the data its track
/// holds: declared longer, it would copy the rest of the file.
fn event_body(bytes: &[u8], (pos, end): (usize, usize), status: u8) -> (Option<EventKind>, usize) {
    if status == META {
        let meta_type = byte(bytes, pos);
        let (len, read) = decode_vlq(bytes, pos + 1);
        let from = pos + 1 + read;
        let to = from.saturating_add(usize::try_from(len).unwrap_or(usize::MAX));
        let data = bytes
            .get(from.min(bytes.len())..to.min(end).min(bytes.len()).max(from.min(bytes.len())))
            .unwrap_or_default()
            .to_vec();
        return (Some(EventKind::Meta { meta_type, data }), to);
    }
    if status == SYSEX || status == SYSEX_ESCAPE {
        // A sysex: `F0 length data` (or `F7 length data`, a continued or
        // escaped packet).
        let (len, read) = decode_vlq(bytes, pos);
        return (None, (pos + read).saturating_add(usize::try_from(len).unwrap_or(usize::MAX)));
    }
    let (hi, channel) = (kind_of(status), channel_of(status));
    if hi == PROGRAM_CHANGE || hi == CHANNEL_PRESSURE {
        let program = data_byte(bytes, pos);
        return (Some(EventKind::Program { status: hi, channel, program }), pos + 1);
    }
    let note = data_byte(bytes, pos);
    // A missing velocity reads as 0; the event is counted as truncated.
    let velocity = data_byte(bytes, pos + 1).unwrap_or(0);
    (Some(EventKind::Note { status: hi, channel, note, velocity }), pos + 2)
}

/// The header and the tracks, chunk by chunk.
#[must_use]
pub fn parse(bytes: &[u8]) -> Midi {
    let mut header = Header { format: 0, track_count: 0, division: 96 };
    let mut tracks = Vec::new();
    let mut faults = Faults::default();
    let mut i = 0usize;
    while i + 8 <= bytes.len() {
        let tag = &bytes[i..i + 4];
        let length = usize::try_from(read_u32(bytes, i + 4)).unwrap_or(usize::MAX);
        if tag == b"MThd" {
            header = Header {
                format: read_u16(bytes, i + 8),
                track_count: read_u16(bytes, i + 10),
                division: read_u16(bytes, i + 12),
            };
        } else if tag == b"MTrk" {
            tracks.push(parse_track(bytes, i + 8, length, &mut faults));
        }
        i = i.saturating_add(8).saturating_add(length);
    }
    let track_names = tracks
        .iter()
        .map(|events| {
            events.iter().find_map(|e| match &e.kind {
                EventKind::Meta { meta_type: Some(META_TRACK_NAME), data } => Some(text(data)),
                _ => None,
            })
        })
        .collect();
    Midi { header, tracks, track_names, faults }
}

/// A text event: UTF-8, as this app writes it, else Latin-1, as older files
/// often are.
fn text(data: &[u8]) -> String {
    match std::str::from_utf8(data) {
        Ok(text) => text.to_owned(),
        Err(_) => data.iter().map(|&b| char::from(b)).collect(),
    }
}

impl Midi {
    /// The note-ons with a velocity, of every track (track 0 of a format 1
    /// file too: it is the tempo track by custom only, and some sequencers
    /// write notes there), each with the
    /// duration its matching note-off gives (first in first out on its key:
    /// an off ends the note struck longest ago; no off, no duration).
    pub fn note_ons(&self) -> Vec<NoteOn> {
        let mut notes = Vec::new();
        for (track, events) in self.tracks.iter().enumerate() {
            // The note-ons of each key played still waiting for their note-off.
            let mut open: HashMap<usize, VecDeque<(usize, i64)>> = HashMap::new();
            for event in events {
                let EventKind::Note { status, channel, note, velocity } = event.kind else { continue };
                let Some(note) = note else { continue };
                let slot = usize::from(channel) * KEY_COUNT + usize::from(note & DATA_MASK);
                let is_off = status == NOTE_OFF || (status == NOTE_ON && velocity == 0);
                if status == NOTE_ON && velocity > 0 {
                    notes.push(NoteOn { tick: event.tick, channel, note, velocity, track, duration: None });
                    open.entry(slot).or_default().push_back((notes.len() - 1, event.tick));
                } else if is_off && let Some((index, on_tick)) = open.get_mut(&slot).and_then(VecDeque::pop_front) {
                    notes[index].duration = Some((event.tick - on_tick).max(0));
                }
            }
        }
        notes
    }

    /// The last program of each channel, in the order channels first got
    /// one, read from every track.
    pub fn program_changes(&self) -> Vec<(u8, Option<u8>)> {
        let mut programs: Vec<(u8, Option<u8>)> = Vec::new();
        for events in &self.tracks {
            for event in events {
                let EventKind::Program { status: PROGRAM_CHANGE, channel, program } = event.kind else { continue };
                match programs.iter_mut().find(|(c, _)| *c == channel) {
                    Some(slot) => slot.1 = program,
                    None => programs.push((channel, program)),
                }
            }
        }
        programs
    }
}

/// 0–127 to 0–1, 2 decimals.
#[must_use]
pub fn velocity_to_unit(velocity: u8) -> f64 {
    ordrumbox_core::num::round2(f64::from(velocity) / f64::from(DATA_MASK))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlq_round_trip() {
        for v in [0, 1, 127, 128, 0x3fff, 0x4000, 0x0fff_ffff] {
            let bytes = encode_vlq(v);
            assert_eq!(decode_vlq(&bytes, 0), (v, bytes.len()));
        }
        assert_eq!(encode_vlq(0x80), [0x81, 0x00]);
        assert_eq!(decode_vlq(&[0x81], 0), (0x80, 2)); // the missing byte reads as 0
    }

    /// A file of one track of `events`, in `format`.
    fn file(format: u16, events: &[u8]) -> Vec<u8> {
        ordrumbox_test_support::smf(format, 1, 96, &[events])
    }

    #[test]
    fn a_sysex_is_skipped_by_its_length() {
        // GM reset (F0 05 7E 7F 09 01 F7), then a kick at tick 0 and an
        // escaped packet (F7 02 xx xx) before a snare at tick 96.
        let bytes = file(
            0,
            &[
                0x00, 0xf0, 0x05, 0x7e, 0x7f, 0x09, 0x01, 0xf7, //
                0x00, 0x99, 36, 100, //
                0x00, 0xf7, 0x02, 0x12, 0x34, //
                0x60, 0x99, 38, 90, //
                0x00, 0xff, 0x2f, 0x00,
            ],
        );
        let notes: Vec<_> = parse(&bytes).note_ons().iter().map(|n| (n.tick, n.note)).collect();
        assert_eq!(notes, [(0, 36), (96, 38)]);
    }

    #[test]
    fn the_notes_and_programs_of_track_0_of_a_format_1_file_are_read() {
        // Its first track holds the music: no tempo track before it.
        let events = [0x00, 0xc1, 33, 0x00, 0x91, 40, 100, 0x00, 0xff, 0x2f, 0x00];
        let midi = parse(&file(1, &events));
        assert_eq!(midi.note_ons().iter().map(|n| n.note).collect::<Vec<_>>(), [40]);
        assert_eq!(midi.program_changes(), [(1, Some(33))]);
    }

    #[test]
    fn the_programs_of_a_format_0_file_are_read() {
        let events = [0x00, 0xc1, 33, 0x00, 0x91, 40, 100, 0x00, 0xff, 0x2f, 0x00];
        assert_eq!(parse(&file(0, &events)).program_changes(), [(1, Some(33))]);
    }

    #[test]
    fn a_data_byte_with_no_running_status_is_ignored_and_counted() {
        // 24 64 before any status, then a kick.
        let midi = parse(&file(0, &[0x00, 36, 100, 0x00, 0x99, 36, 100, 0x00, 0xff, 0x2f, 0x00]));
        assert_eq!(midi.tracks[0].len(), 2, "{:?}", midi.tracks[0]);
        assert_eq!(midi.faults, Faults { truncated_count: 0, ignored_count: 1, masked_count: 0 });
        // A meta event cancels running status: 26 64 after it is ignored too.
        let midi = parse(&file(0, &[0x00, 0x99, 36, 100, 0x00, 0xff, 0x01, 0x00, 0x00, 38, 100]));
        assert_eq!(midi.faults.ignored_count, 1);
    }

    #[test]
    fn an_event_cut_by_the_end_of_the_file_is_counted() {
        // A kick, then a note-on missing its velocity.
        let midi = parse(&file(0, &[0x00, 0x99, 36, 100, 0x00, 0x99, 38]));
        assert_eq!(midi.faults, Faults { truncated_count: 1, ignored_count: 0, masked_count: 0 });
        let notes: Vec<_> = midi.note_ons().iter().map(|n| (n.note, n.duration)).collect();
        assert_eq!(notes, [(36, None)]);
        // The track declared 2000 bytes longer than the file: what is read
        // past its end is not counted.
        let mut bytes = file(0, &[0x00, 0x99, 36, 100, 0x00, 0x99, 38]);
        bytes[18..22].copy_from_slice(&2007_u32.to_be_bytes());
        assert_eq!(parse(&bytes).faults, Faults { truncated_count: 1, ignored_count: 0, masked_count: 0 });
    }

    #[test]
    fn a_sound_file_has_no_faults_and_its_unnamed_track_no_name() {
        let midi = parse(&file(0, &[0x00, 0x99, 36, 100, 0x60, 0x89, 36, 0, 0x00, 0xff, 0x2f, 0x00]));
        assert_eq!(midi.faults, Faults::default());
        assert_eq!(midi.track_names, [None]);
        assert_eq!(midi.note_ons()[0].duration, Some(96));
    }

    #[test]
    fn a_meta_event_holds_the_bytes_of_its_track_alone() {
        // Tracks of 7 bytes whose text event is declared 2 MB long: each took
        // the rest of the file.
        let chunk = [b"MTrk".as_slice(), &[0, 0, 0, 7, 0x00, 0xff, 0x01, 0xff, 0xff, 0xff, 0x7f]].concat();
        let midi = parse(&chunk.repeat(5000));
        assert_eq!((midi.tracks.len(), midi.faults.truncated_count), (5000, 5000));
        let held = |event: &Event| matches!(&event.kind, EventKind::Meta { data, .. } if data.is_empty());
        assert!(midi.tracks.iter().flatten().all(held));
    }

    #[test]
    fn a_data_byte_over_127_loses_its_high_bit_and_is_counted() {
        let midi = parse(&file(0, &[0x00, 0x99, 36, 0xff, 0x60, 0x99, 38, 100, 0x00, 0xff, 0x2f, 0x00]));
        assert_eq!(midi.note_ons().iter().map(|n| (n.note, n.velocity)).collect::<Vec<_>>(), [(36, 127), (38, 100)]);
        assert_eq!(midi.faults, Faults { truncated_count: 0, ignored_count: 0, masked_count: 1 });
    }
}

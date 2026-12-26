//! Live MIDI notes, in and out, one place per track: where a track's notes
//! are sent is where they play it from. A drum track is on the drum channel,
//! at its instrument's GM key, whatever the note's pitch. Any other track
//! (melodic, unknown names, a second track of one drum) has a channel of its
//! own, its notes on the key of their pitch: the track's pitch 0 is the
//! sample's root note (C3 without one, and for a synth). Past the 14 channels,
//! the tracks left take spare keys of the drum channel, from
//! [`FIRST_SPARE_KEY`] up.
//!
//! Built on the UI side (it allocates); the audio thread only reads it.

use ordrumbox_core::instruments::catalog;
use ordrumbox_core::midi_bytes::{CHANNEL_COUNT, KEY_COUNT, MAX_DATA};
use ordrumbox_core::midi_keys::{DRUM_CHANNEL, semitone_ratio};

use crate::pass::Pass;

/// The channel whose notes choose the pattern (channel 16): key 0 is the
/// first pattern, key 1 the second... No track is on it.
pub const PATTERN_CHANNEL: u8 = 15;
/// The channels given to tracks that are not drums: all 16 but the drums' and the patterns'.
const MELODIC_CHANNELS: [u8; CHANNEL_COUNT - 2] = melodic_channels();

/// Every channel but [`DRUM_CHANNEL`] and [`PATTERN_CHANNEL`], in order.
const fn melodic_channels() -> [u8; CHANNEL_COUNT - 2] {
    let mut channels = [0; CHANNEL_COUNT - 2];
    let (mut channel, mut taken) = (0, 0);
    while taken < channels.len() {
        if channel != DRUM_CHANNEL && channel != PATTERN_CHANNEL {
            channels[taken] = channel;
            taken += 1;
        }
        channel += 1;
    }
    channels
}
/// The first drum-channel key given to a track with no GM drum key and no
/// channel left: above the GM drum keys (35–81), so that none takes the place of a drum.
pub const FIRST_SPARE_KEY: u8 = 84;

/// Where a track's notes go out, and come in from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// One key of the drum channel, whatever the pitch.
    Drum(u8),
    /// A channel of its own, a note on the key of its pitch above `root`
    /// (the key of pitch 0).
    Melodic { channel: u8, root: f64 },
}

/// A MIDI note's place: its channel and key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNote {
    pub channel: u8,
    pub key: u8,
}

/// The notes MIDI has: every key of every channel.
pub const NOTE_COUNT: usize = CHANNEL_COUNT * KEY_COUNT;

impl MidiNote {
    /// Its place among the [`NOTE_COUNT`] notes; `None` out of the MIDI range.
    #[must_use]
    pub fn index(self) -> Option<usize> {
        let (channel, key) = (usize::from(self.channel), usize::from(self.key));
        (channel < CHANNEL_COUNT && key < KEY_COUNT).then_some(channel * KEY_COUNT + key)
    }
}

impl Target {
    /// Where a note `pitch` semitones above the track's pitch 0 goes: the
    /// nearest key, kept in the MIDI range.
    #[must_use]
    pub fn note(self, pitch: f64) -> MidiNote {
        match self {
            Self::Drum(key) => MidiNote { channel: DRUM_CHANNEL, key },
            Self::Melodic { channel, root } => MidiNote { channel, key: nearest_key(root + pitch) },
        }
    }

    /// The same target with its pitch 0 `semitones` higher (a track's transpose).
    #[must_use]
    pub fn transposed(self, semitones: f64) -> Self {
        match self {
            Self::Drum(_) => self,
            Self::Melodic { channel, root } => Self::Melodic { channel, root: root + semitones },
        }
    }
}

/// The key nearest to `key`, in 0–127 (NaN is 0).
fn nearest_key(key: f64) -> u8 {
    key.round().clamp(0.0, f64::from(MAX_DATA)) as u8
}

/// The GM drum key of a track named `name`, if its instrument has one.
fn drum_key(name: &str) -> Option<u8> {
    catalog().by_track_name(name)?.gm_drum_key().filter(|&k| usize::from(k) < KEY_COUNT)
}

/// The target of each track, given as its name and root note, in order;
/// `None` once every channel and key is taken.
pub fn track_targets<'a>(tracks: impl IntoIterator<Item = (&'a str, f64)>) -> Vec<Option<Target>> {
    let mut taken = [false; KEY_COUNT];
    let tracks: Vec<(Option<u8>, f64)> = tracks
        .into_iter()
        .map(|(name, root)| {
            let key = drum_key(name).filter(|&k| !taken[usize::from(k)]);
            if let Some(key) = key {
                taken[usize::from(key)] = true;
            }
            (key, root)
        })
        .collect();
    let mut channels = MELODIC_CHANNELS.iter();
    let mut spare = (FIRST_SPARE_KEY..=MAX_DATA).chain(0..FIRST_SPARE_KEY).filter(|&k| !taken[usize::from(k)]);
    tracks
        .into_iter()
        .map(|(key, root)| match key {
            Some(key) => Some(Target::Drum(key)),
            None => match channels.next() {
                Some(&channel) => Some(Target::Melodic { channel, root }),
                None => spare.next().map(Target::Drum),
            },
        })
        .collect()
}

/// What each MIDI note plays live: the tracks of a pattern, one event each
/// at full velocity and pitch 0 (the note's velocity scales it, its key
/// pitches it), through the pattern's strips.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyMap {
    /// One event per track that plays something; its strips are the pattern's.
    pass: Pass,
    /// The event each key of the drum channel starts.
    drums: [Option<usize>; KEY_COUNT],
    /// The event each channel's notes start, and the key of its pitch.
    channels: [Option<(usize, f64)>; CHANNEL_COUNT],
}

impl Default for KeyMap {
    fn default() -> Self {
        Self { pass: Pass::default(), drums: [None; KEY_COUNT], channels: [None; CHANNEL_COUNT] }
    }
}

impl KeyMap {
    /// The keymap of `pass`'s events, for tracks going to `targets` (their
    /// pitch 0 that of the events).
    pub fn new(pass: Pass, targets: &[Option<Target>]) -> Self {
        let mut drums = [None; KEY_COUNT];
        let mut channels = [None; CHANNEL_COUNT];
        for (index, event) in pass.events.iter().enumerate() {
            match targets.get(event.sound.track()).copied().flatten() {
                Some(Target::Drum(key)) => drums[usize::from(key)] = Some(index),
                Some(Target::Melodic { channel, root }) => channels[usize::from(channel)] = Some((index, root)),
                None => {}
            }
        }
        Self { pass, drums, channels }
    }

    /// The pass whose events the keys start.
    #[must_use]
    pub fn pass(&self) -> &Pass {
        &self.pass
    }

    /// The event key `key` on channel `channel` starts, and the pitch ratio
    /// it plays at. A channel no track has plays the drum keys.
    #[must_use]
    pub fn event(&self, channel: u8, key: u8) -> Option<(usize, f64)> {
        if let Some(&Some((event, root))) = self.channels.get(usize::from(channel)) {
            return Some((event, semitone_ratio(f64::from(key) - root)));
        }
        self.drums.get(usize::from(key)).copied().flatten().map(|event| (event, 1.0))
    }
}

/// The pattern (from 0) a note on `channel` at `key` chooses, if it is on the pattern channel.
#[must_use]
pub fn pattern_key(channel: u8, key: u8) -> Option<usize> {
    (channel == PATTERN_CHANNEL).then_some(usize::from(key))
}

/// A note sent out, at an engine clock frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteOut {
    /// Frames rendered since the engine was made, when the note starts or ends.
    pub clock: u64,
    pub note: MidiNote,
    /// The velocity (0–1) of a note-on; `None` for a note-off.
    pub velocity: Option<f32>,
}

/// A note sent out, timed in the block it falls in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockNote {
    /// Frames from the start of the block.
    pub frame: u32,
    pub note: MidiNote,
    /// The velocity (0–1) of a note-on; `None` for a note-off.
    pub velocity: Option<f32>,
}

/// The MIDI velocity (1–127) of a note-on at `velocity` (0–1); `None` when
/// it rounds to 0, which MIDI reads as a note-off: such a note is not sent.
#[inline]
#[must_use]
pub fn midi_velocity(velocity: f32) -> Option<u8> {
    let scaled = (velocity.clamp(0.0, 1.0) * f32::from(MAX_DATA)).round();
    // Whole and in 1–127: the conversion loses nothing.
    (scaled >= 1.0).then_some(scaled as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::midi_keys::C3_KEY;

    fn named(names: &[&'static str]) -> Vec<Option<Target>> {
        track_targets(names.iter().map(|&n| (n, C3_KEY)))
    }

    #[test]
    fn drums_have_their_gm_key_and_the_others_a_channel() {
        let targets = track_targets([("KICK", 48.0), ("SNARE", 48.0), ("BASS", 60.0), ("KICK", 36.0), ("?", 48.0)]);
        assert_eq!(targets[0], Some(Target::Drum(36)), "Bass Drum 1");
        assert_eq!(targets[1], Some(Target::Drum(38)), "Acoustic Snare");
        assert_eq!(targets[2], Some(Target::Melodic { channel: 0, root: 60.0 }));
        assert_eq!(targets[3], Some(Target::Melodic { channel: 1, root: 36.0 }), "a second KICK too");
        assert_eq!(targets[4], Some(Target::Melodic { channel: 2, root: 48.0 }));
        // Its own id, not the first instrument whose patterns fit (a HIT, the congas).
        let keys = [("RIMSHOT 2", 37), ("CABA", 69), ("LO_CONGAS", 64), ("CHHK", 44), ("PERC", 67)];
        for ((name, key), target) in keys.iter().zip(named(&keys.map(|(name, _)| name))) {
            assert_eq!(target, Some(Target::Drum(*key)), "{name}");
        }
    }

    #[test]
    fn past_the_channels_tracks_take_spare_drum_keys_until_none_is_left() {
        let targets = named(&vec!["BASS"; MELODIC_CHANNELS.len() + KEY_COUNT + 1]);
        let (melodic, rest) = targets.split_at(MELODIC_CHANNELS.len());
        let channels: Vec<u8> = melodic
            .iter()
            .map(|t| match t {
                Some(Target::Melodic { channel, .. }) => *channel,
                _ => panic!("{t:?}"),
            })
            .collect();
        assert_eq!(channels, MELODIC_CHANNELS, "every channel but the drums'");
        assert_eq!(rest[0], Some(Target::Drum(FIRST_SPARE_KEY)));
        let mut keys: Vec<u8> = rest[..KEY_COUNT]
            .iter()
            .map(|t| match t {
                Some(Target::Drum(key)) => *key,
                _ => panic!("{t:?}"),
            })
            .collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), KEY_COUNT, "each key once");
        assert_eq!(rest[KEY_COUNT], None);
    }

    #[test]
    fn a_note_goes_to_the_key_of_its_pitch_and_a_drum_note_to_its_key() {
        let melodic = Target::Melodic { channel: 3, root: 48.0 };
        assert_eq!(melodic.note(7.0), MidiNote { channel: 3, key: 55 });
        assert_eq!(melodic.note(-0.4).key, 48, "the nearest key");
        assert_eq!(melodic.note(200.0).key, 127);
        assert_eq!(melodic.transposed(12.0).note(0.0).key, 60);
        assert_eq!(Target::Drum(38).note(5.0), MidiNote { channel: DRUM_CHANNEL, key: 38 });
    }
}

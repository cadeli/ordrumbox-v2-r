//! A pattern's MIDI key map: which strip each track takes its sidechain key
//! from, the MIDI target of each track, and what each key plays live.

use ordrumbox_core::midi_bytes::{CHANNEL_COUNT, KEY_COUNT};
use ordrumbox_core::midi_keys::semitone_ratio;
use ordrumbox_core::{Hit, Pattern, Track};

use super::{Event, Pass, PassContext, Voice, heard_strips, root_key, sound_for};
use crate::assign::TrackSound;
use crate::kit::SampleBank;
use crate::midi::{Target, track_targets};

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
        self.played(channel, key).map(|(event, semitones)| (event, semitone_ratio(semitones)))
    }

    /// The track key `key` on channel `channel` is heard on, and the pitch it
    /// has there, in semitones: what the note is recorded as.
    #[must_use]
    pub fn track(&self, channel: u8, key: u8) -> Option<(usize, f64)> {
        let (event, semitones) = self.played(channel, key)?;
        Some((self.pass.events.get(event)?.sound.track(), semitones))
    }

    /// The event the key starts, and its pitch in semitones.
    #[inline]
    fn played(&self, channel: u8, key: u8) -> Option<(usize, f64)> {
        if let Some(&Some((event, root))) = self.channels.get(usize::from(channel)) {
            return Some((event, f64::from(key) - root));
        }
        self.drums.get(usize::from(key)).copied().flatten().map(|event| (event, 0.0))
    }
}

/// The strip each of `tracks` takes its sidechain key from: the one named by
/// its `sidechain_source`, none when the name is empty, unknown, or its own.
/// A track is named by its instrument, so a key follows its track through a
/// reorder, a removal or another pattern of a song.
pub fn key_strips<'a>(tracks: impl Iterator<Item = &'a Track>) -> Vec<Option<usize>> {
    let tracks: Vec<&Track> = tracks.collect();
    tracks
        .iter()
        .enumerate()
        .map(|(i, track)| {
            if track.sidechain_source.is_empty() {
                return None;
            }
            tracks.iter().position(|key| key.name == track.sidechain_source).filter(|&key| key != i)
        })
        .collect()
}

/// Whether strip `strip`, silent, is still played as the sidechain key
/// (`keys`) of a strip that is heard.
pub fn keys_a_heard_strip(keys: &[Option<usize>], strip: usize, is_silent: impl Fn(usize) -> bool) -> bool {
    keys.iter().enumerate().any(|(listener, &key)| key == Some(strip) && !is_silent(listener))
}

/// The MIDI target of each track of `pattern` with the sounds `sounds`: where
/// its notes go out, and which keys play it live. The events of a key map play
/// pitch 0 with the track's transpose: so does their key.
fn keymap_targets(pattern: &Pattern, sounds: &[TrackSound], bank: &SampleBank) -> Vec<Option<Target>> {
    track_targets(
        pattern.tracks.iter().enumerate().map(|(t, track)| (track.name.as_str(), root_key(sounds.get(t), bank))),
    )
    .into_iter()
    .zip(&pattern.tracks)
    .map(|(target, track)| target.map(|target| target.transposed(track.transpose)))
    .collect()
}

/// What each MIDI key plays live in `pattern` at tempo `bpm`: every track
/// at full velocity and its own pan, through the pattern's strips (silent
/// where the track is).
pub fn build_keymap(pattern: &Pattern, context: PassContext<'_>, bpm: f64) -> KeyMap {
    let mut patches = Vec::new();
    let mut events = Vec::new();
    for (t, track) in pattern.tracks.iter().enumerate() {
        let hit = Hit { track: t, pan: track.pan, ..Hit::default() };
        let voice = Voice::new(t, track, context.first_tick, bpm);
        let sound = context.sounds.get(t).and_then(|a| sound_for(pattern, &hit, a, voice, &context, &mut patches));
        if let Some(sound) = sound {
            events.push(Event {
                frame: 0,
                sound,
                note_pan: 0.0,
                mono: track.mono,
                choke_group: track.choke(),
                velocity: 1.0,
                note: None,
                note_frames: 0,
                lock: None,
                place: None,
                is_key_only: false,
            });
        }
    }
    let strips = heard_strips(pattern, bpm);
    let targets = keymap_targets(pattern, context.sounds, context.bank);
    let keys = key_strips(pattern.tracks.iter());
    KeyMap::new(Pass { frames: 1, ticks: 1, events, strips, keys, patches, ..Pass::default() }, &targets)
}

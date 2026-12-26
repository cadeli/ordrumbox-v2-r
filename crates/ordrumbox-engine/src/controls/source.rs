//! What of a MIDI controller moves a control: a knob or a button that sends
//! control changes, or a pad or a key that sends notes.

use std::fmt;

use ordrumbox_core::json::{Object, Value};

use crate::midi::{MidiNote, NOTE_COUNT};

/// The highest controller number that is a knob's: those above are channel modes.
const MAX_CONTROLLER: f64 = 119.0;

/// A MIDI control change's origin: its channel (0–15) and controller number (0–119).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Knob {
    pub channel: u8,
    pub controller: u8,
}

/// What of a MIDI controller moves a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSource {
    /// A knob, a fader or a button: it sends control changes.
    Knob(Knob),
    /// A pad or a key: it sends notes.
    Pad(MidiNote),
}

impl fmt::Display for ControlSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Knob(Knob { channel, controller }) => write!(f, "CC {controller}, channel {}", channel + 1),
            Self::Pad(MidiNote { channel, key }) => write!(f, "note {key}, channel {}", channel + 1),
        }
    }
}

impl ControlSource {
    /// Its keys in a binding of the settings file, written into `entry`.
    pub(super) fn write(self, entry: &mut Object) {
        let (channel, key, number) = match self {
            Self::Knob(knob) => (knob.channel, "controller", knob.controller),
            Self::Pad(note) => (note.channel, "key", note.key),
        };
        entry.insert("channel", Value::Number(f64::from(channel)));
        entry.insert(key, Value::Number(f64::from(number)));
    }

    /// The source a settings file's `entry` names; the key that cannot be
    /// read when it names none.
    pub(super) fn read(entry: &Value) -> Result<Self, &'static str> {
        let number = |key: &'static str, max: f64| {
            let n = entry.get(key).and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && (0.0..=max).contains(n));
            // Whole and in 0–`max` (at most 127): the conversion loses nothing.
            n.map(|n| n as u8).ok_or(key)
        };
        let channel = number("channel", 15.0)?;
        if entry.get("key").is_some() {
            return Ok(Self::Pad(MidiNote { channel, key: number("key", 127.0)? }));
        }
        Ok(Self::Knob(Knob { channel, controller: number("controller", MAX_CONTROLLER)? }))
    }
}

/// How many notes a word of a [`NoteSet`] holds.
const WORD_NOTES: usize = u64::BITS as usize;
/// The words of a [`NoteSet`].
pub const NOTE_WORDS: usize = NOTE_COUNT / WORD_NOTES;

/// A set of MIDI notes, a bit each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoteSet([u64; NOTE_WORDS]);

impl NoteSet {
    /// Every note of every channel.
    pub const EVERY: Self = Self([u64::MAX; NOTE_WORDS]);

    /// The word of `note` and its bit there.
    #[must_use]
    pub fn place(note: MidiNote) -> Option<(usize, u64)> {
        note.index().map(|index| (index / WORD_NOTES, 1 << (index % WORD_NOTES)))
    }

    /// Add `note`; one out of the MIDI range is no note.
    pub fn insert(&mut self, note: MidiNote) {
        if let Some((word, bit)) = Self::place(note) {
            self.0[word] |= bit;
        }
    }

    /// Whether it holds `note`.
    #[must_use]
    pub fn contains(&self, note: MidiNote) -> bool {
        Self::place(note).is_some_and(|(word, bit)| self.0[word] & bit != 0)
    }

    /// Its bits, for a copy shared between threads.
    #[must_use]
    pub const fn words(&self) -> &[u64; NOTE_WORDS] {
        &self.0
    }
}

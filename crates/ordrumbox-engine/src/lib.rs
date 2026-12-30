//! Playback engine of orDrumbox: WAV decoding, drum kits, synth presets,
//! passes (a pattern pass as sample-accurate events, strip settings and LFO
//! steps) and the engine that plays them through strips and the master bus.
//!
//! Threads: the UI side ([`Controller`]) builds passes; the audio side
//! ([`AudioSide`]) renders them without allocating, locking or blocking.

pub mod analysis;
pub mod assign;
pub mod clock_in;
pub mod controller;
pub mod controls;
pub mod engine;
pub mod fft;
pub mod kit;
pub mod kit_folders;
pub mod metronome;
pub mod midi;
pub mod midi_clock;
pub mod offline;
pub mod pass;
pub mod renamed_samples;
pub mod spectrum;
pub mod strip_settings;
pub mod synth_model;
pub mod synth_preset;
pub mod wav;

pub use assign::TrackSound;
pub use clock_in::ClockFollower;
pub use controller::{
    AudioSide, Controller, Mode, PatternLoop, PatternPlaying, SCOPE_SAMPLE_COUNT, SongLoop, TriedSample,
};
pub use controls::{
    Action, Control, ControlMap, ControlSource, ControlTrack, Gesture, Knob, NOTE_WORDS, NoteSet, Turn,
};
pub use engine::{Engine, HOST_TRACKS, HostMix, HostTrack, HostTransport, Position, Surface, host_muted};
pub use kit::{Kit, KitSample, KitsRead, SampleBank, kits_from_json, kits_to_json};
pub use kit_folders::{KitFolder, kits_from_folders, update_root_notes};
pub use midi::{BlockNote, MidiNote, PATTERN_CHANNEL, pattern_key};
pub use midi_clock::{BlockClock, ClockMessage};
pub use pass::{KeyMap, Pass};
pub use synth_preset::SynthPresets;

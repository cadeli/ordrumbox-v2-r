//! Measures what a sound does, for whoever cannot only listen to it: levels,
//! envelope, spectrum, harmonics, and how pitch and brightness move. A synth
//! preset is rendered by the real voice, before the channel strip and the
//! master bus; a WAV file is measured as it is.

pub mod balance;
pub mod choke;
pub mod fft;
pub mod fix;
pub mod kit;
pub mod kit_files;
pub mod measure;
pub mod mix;
pub mod plot;
pub mod render;
pub mod report;
pub mod sample_tables;

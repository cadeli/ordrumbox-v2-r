//! Core of orDrumbox: data model, `song.json` compatibility layer and pattern
//! engine. No I/O, no audio, no third-party dependency.
//!
//! It reads the files of the web version as well (`tests/fixtures/`).

pub mod arp;
pub mod auto_values;
pub mod automation;
pub mod chance;
pub mod drum_taxonomy;
pub mod effect_types;
pub mod euclidean;
pub mod groove;
pub mod hit;
pub mod ids;
pub mod instruments;
pub mod json;
pub mod lfo;
pub mod library;
pub mod midi_bytes;
pub mod midi_keys;
pub mod names;
pub mod note;
pub mod note_positions;
pub mod num;
pub mod pattern;
pub mod pattern_engine;
pub mod pattern_macros;
pub mod perform;
mod record;
pub mod retrigger_spacing;
pub mod rng;
pub mod scales;
pub mod song;
pub mod sound_choice;
pub mod spans;
pub mod steps;
pub mod style;
pub mod sub_events;
pub mod switch;
pub mod tags;
pub mod track;
mod variation;
pub mod wording;

pub use auto_values::{AutoDensity, LineSeed};
pub use automation::{AutomationKind, AutomationLane, AutomationPoint, AutomationStroke, AutomationTarget};
pub use chance::Chance;
pub use effect_types::{DelayType, FilterSlope, FilterType, ReverbType, SaturationType};
pub use groove::Groove;
pub use hit::{Hit, Hits};
pub use library::{Library, LoadReport, ProjectRecord};
pub use note::Note;
pub use pattern::Pattern;
pub use pattern_engine::expand_hits;
pub use pattern_macros::{Macro, Macros};
pub use perform::{Cue, LoopVariation, Move, MoveKind, Stutter, Trigger, TriggerReach};
pub use record::{Issue, JsonField, SetField, TableField, issues_line, refusal};
pub use retrigger_spacing::RetriggerSpacing;
pub use rng::Rng;
pub use scales::Scales;
pub use song::{ActiveClip, DropReason, DroppedClip, Song, SongClip};
pub use sound_choice::SoundChoice;
pub use style::{Style, StylePart, Styles};
pub use switch::Switch;
pub use track::Track;

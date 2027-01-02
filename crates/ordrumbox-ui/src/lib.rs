//! orDrumbox user interface, independent of the window and of the sound
//! device: the session (the library being edited, playback, saving), its
//! software-rendered views and the input that drives them.
//!
//! A program gives it a sound output ([`AudioOutput`]), translates its window
//! events into [`ui_input`] and hands [`Ui`] a pixel buffer to draw in. The
//! app does it with winit, softbuffer and cpal.

mod action_log;
#[cfg(test)]
mod assign_tests;
mod audio_output;
mod breed_view;
mod canvas;
mod character;
mod chord_view;
mod command;
mod control;
mod control_help;
mod demo_browser;
mod done_message;
mod edge;
mod editors;
mod face_record;
mod file_request;
mod font;
mod frame;
mod gesture;
mod image;
mod jam_view;
mod kit_editor;
mod lfo_popup;
mod lfo_wave;
mod loop_marks;
mod master;
mod mcp_catalog;
mod menu;
mod menu_action;
mod meter;
mod midi_settings;
mod mixer;
mod note_drag;
mod note_lane;
mod note_look;
mod orbit_view;
mod output;
mod overlay_key;
mod panel;
mod pattern_ruler;
mod pedal_view;
mod piano_roll;
mod picker;
mod play_mode;
mod playhead;
mod popup_list;
mod rect;
mod returns;
mod roll_state;
mod sample_overlay;
mod scale;
mod screenshot;
mod scroll;
mod session;
mod settings_section;
mod shortcut_list;
mod shown_part;
mod song_button;
mod song_panel;
mod song_view;
mod sound_map;
mod spectrum_bars;
mod stage_view;
mod synth_bar;
mod synth_card;
mod synth_cells;
mod synth_column;
mod synth_control;
mod synth_editor;
mod synth_faders;
mod synth_family;
mod synth_fields;
mod synth_filters;
mod synth_fold;
mod synth_matrix;
mod synth_paint;
mod synth_rows;
mod synth_spread;
mod synth_strip;
mod synth_view;
mod synths;
#[cfg(test)]
mod test_support;
mod text_size;
mod theme;
mod track_list;
mod track_state;
mod track_switches;
mod tries_view;
mod ui;
pub mod ui_input;
mod version;
mod view;
mod zone_grips;

pub use crate::version::BUILD;
pub use audio_output::{AudioOutput, HandedOutput, NameList, StartOutput, StartedOutput, chosen_device, handed_output};
pub use command::Command;
pub use file_request::{FileKind, FileRequest};
pub use font::load as load_font;
pub use mcp_catalog::{GENERATION_RULE, OFFER as MCP_OFFER};
pub use midi_settings::{MidiPort, MidiSettings};
pub use panel::Id as PanelId;
pub use scale::Scale;
pub use screenshot::save as save_screenshot;
pub use scroll::MIN_WINDOW;
pub use session::{LibrarySource, Session};
pub use ui::{Idle, Ui};
pub use view::{Shown, min_window_size};

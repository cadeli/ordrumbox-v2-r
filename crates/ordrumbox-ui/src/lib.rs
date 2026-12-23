//! orDrumbox user interface, independent of the window and of the sound
//! device: the session (the library being edited, playback, saving), its
//! software-rendered views and the input that drives them.
//!
//! A program gives it a sound output ([`AudioOutput`]), translates its window
//! events into [`ui_input`] and hands [`Ui`] a pixel buffer to draw in. The
//! app does it with winit, softbuffer and cpal.

mod action_log;
mod assets;
#[cfg(test)]
mod assign_tests;
mod audio_output;
mod breed_view;
mod canvas;
mod character;
mod chord_view;
mod control;
mod control_help;
mod crash_log;
mod demo_browser;
mod edge;
mod editors;
mod face_record;
mod file_request;
mod font;
mod frame;
mod gesture;
mod image;
mod kits;
mod loop_marks;
mod master;
mod mcp;
mod mcp_link;
mod menu;
mod menu_action;
mod meter;
mod midi_settings;
mod mixer;
mod note_drag;
mod note_look;
mod orbit_view;
mod output;
mod panel;
mod pattern_ruler;
mod piano_roll;
mod picker;
mod process;
mod returns;
mod sample_overlay;
mod scale;
mod screenshot;
mod scroll;
mod scroll_thumb;
mod session;
mod settings_section;
mod shortcut_list;
mod single_instance;
mod song_button;
mod song_view;
mod sound_map;
mod spectrum;
mod spectrum_bars;
mod stage_view;
mod startup_error;
mod store;
mod synth_bar;
mod synth_cells;
mod synth_column;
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
#[cfg(test)]
mod test_support;
mod text_size;
mod theme;
mod track_list;
mod track_state;
mod tries_view;
mod ui;
pub mod ui_input;
mod update;
mod user_data;
mod version;
mod view;
mod waker;
mod zone_grips;

pub use crate::version::BUILD;
pub use audio_output::{AudioOutput, HandedOutput, NameList, StartOutput, StartedOutput, chosen_device, handed_output};
pub use crash_log::{CrashLog, install as install_crash_log};
pub use file_request::{FileKind, FileRequest};
pub use font::load as load_font;
pub use mcp::GENERATION_RULE;
pub use mcp_link::run_bridge as run_mcp_bridge;
pub use menu::Command;
pub use midi_settings::{MidiPort, MidiSettings};
pub use panel::Id as PanelId;
pub use scale::Scale;
pub use screenshot::save as save_screenshot;
pub use scroll::MIN_WINDOW;
pub use session::{LibrarySource, Session};
pub use single_instance::{Entry as InstanceEntry, enter as enter_single_instance};
pub use startup_error::report as report_startup_error;
pub use store::settings_path;
pub use ui::{Idle, Ui};
pub use view::{Shown, min_window_size};
pub use waker::Waker;

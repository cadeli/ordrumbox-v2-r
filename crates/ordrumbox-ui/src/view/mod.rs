//! The screen: header (pattern, generation, tempo, length, kit, transport,
//! undo), then the main view: the pattern grid, one row per track (mute and
//! solo boxes, name — violet in auto mode —, steps with their notes, the grid
//! cursor, the selected note, the playhead), the piano roll (`piano_roll`),
//! the song panel (`song_view`), the synth editor (`synth_view`), the mixer
//! (`mixer`) or the kit editor; then the messages and the key help.
//!
//! [`Layout`] places everything; drawing and finding what is under the mouse both use it.

use ordrumbox_core::Pattern;
use ordrumbox_engine::kit::{file_name, folder};
use ordrumbox_logic::block::{StepAt, Zone};

use crate::lfo_wave::LaneLfo;
use crate::pattern_ruler::RulerMarks;
use crate::piano_roll::RollView;
use crate::song_view::{GroundCache, SongView};
use crate::theme;
use crate::theme::Rgb;
use std::cell::RefCell;

/// The fewest beats a page of the pattern grid shows; a wide grid shows 8
/// or 16 ([`page_beats`]).
pub const BEATS_PER_PAGE: i32 = 4;
/// The beats a page of the grid may show, the most first: whole measures of 4/4.
const PAGE_BEATS: [i32; 3] = [16, 8, BEATS_PER_PAGE];
/// The narrowest step, at scale 1, of a track of [`PAGE_STEPS_PER_BEAT`]
/// steps per beat, for a page of more than [`BEATS_PER_PAGE`] beats.
const MIN_STEP_WIDTH: i32 = 16;
/// The steps per beat a page's width is reckoned for (the default): the
/// beats of a page depend on the window only, not on the tracks.
const PAGE_STEPS_PER_BEAT: i32 = 4;

/// A sample's envelope in the kit editor: the sound's shape.
const ENVELOPE: Rgb = theme::LIVE;
const PLAYING: Rgb = theme::LIVE;
/// A track in auto mode (a new line every loop).
const AUTO: Rgb = theme::CHANCE;
const LOOP_MARK: Rgb = theme::VALUE;
const CURSOR: Rgb = theme::FOCUS;
const MUTE_ON: Rgb = theme::ALERT;
/// A track the MIDI controls mute: a mute, dimmed.
fn mute_live_color() -> Rgb {
    theme::mix(theme::ALERT, theme::bg(), 0.5)
}
const SOLO_ON: Rgb = theme::VALUE;

/// The key help line under the grid (every command is in the menus, with
/// its shortcut; Help > Keyboard shortcuts lists them all).
const HELP: &str = concat!(
    "F1: all keys   F10 or Alt: menus   Arrows: cursor   Enter or click: add / select   double-click: delete   ",
    "Shift+Arrows: select   Alt+Arrows: nudge   Tab: track editor",
);
/// The same in the song panel.
const SONG_HELP: &str = concat!(
    "SONG   click: act   right-click: menu   Shift+Space: play the song   Arrows: cursor, rows   - =: tempo   ",
    "Delete: the clips selected   F3 or Esc: grid",
);
/// The same in the piano roll.
const ROLL_HELP: &str = "PIANO ROLL   click: add / select   double-click: delete   drag, Alt+Arrows: move   right-click: menu   F4 or Esc: grid";
/// The same in the synth editor.
const SYNTH_HELP: &str = concat!(
    "SYNTH   keyboard: play   Left/Right: octave   Tab: controls   drag, wheel: knobs   ",
    "click: waves, lists, power   F6 or Esc: grid",
);
/// The same while the synth editor shows a preset's family.
const BREED_HELP: &str = concat!(
    "BREED   mouse on a child: hear it   keyboard: play it   click: the parent   Tab, Enter: the same   ",
    "Esc: cards",
);
/// The same in Orbit.
const ORBIT_HELP: &str = concat!(
    "ORBIT   click: add / hear   double-click: delete   drag: move, to any ring   right-click: menu   ",
    "wheel: beats   Ctrl+2 or Esc: grid",
);
/// The same on the stage.
const STAGE_HELP: &str = concat!(
    "STAGE   drag: pan, volume   its grips: reverb, echo   click a name: mute   ",
    "Arrows: track   Alt+Arrows: move it   Ctrl+J: pads   Ctrl+6 or Esc: grid",
);
/// The same in JAM.
const JAM_HELP: &str = concat!(
    "JAM   pads 1-7, Q-Y: hold or tap   U-P: stutter   8: perform   9: evolve   surface: drag   ",
    "a player: drag   its name: mute   Ctrl+J or Esc: fold the pads",
);
/// The same on the pedals.
const PEDALS_HELP: &str = concat!(
    "PEDALS   click a switch: on, off   drag, wheel: a knob   click a track: its pedals   ",
    "Arrows: track   its name: mute   Esc: stage",
);
/// The same in the mixer.
const MIXER_HELP: &str = "MIXER   drag, wheel: knobs and faders   wheel on a strip: scroll   a name: click: edit, right-click: menu   F12 or Esc: grid";
/// The same while the kit editor shows Try others.
const MAP_HELP: &str = concat!(
    "TRY OTHERS   mouse on a face: hear it   click: the track plays it   Up/Down: track   keyboard: play it   ",
    "Esc: kit",
);
/// The same in the kit editor.
const KIT_HELP: &str = concat!(
    "KIT EDITOR   Up/Down: sample   keyboard: play   Left/Right: octave   Enter: hear   Delete: remove   ",
    "Shift+N: normalize   Shift+E: export mapping   Ctrl+K or Esc: grid",
);

/// Characters of a track name shown.
pub(crate) const LABEL_CHARS: usize = 10;
/// Width of a row's volume slider, per scale unit.
const VOLUME_WIDTH: i32 = 48;

/// What a track plays, in the two small lines under its name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundLabel {
    /// Where the sound comes from: its kit (after `for CONGAS:` when it
    /// stands in for the track's instrument), `synth`; empty for none.
    pub source: String,
    /// The sample's file name without its extension, the synth preset, or
    /// `no sound`.
    pub name: String,
}

impl SoundLabel {
    /// The label of the sample at `path` (`kit/file.wav`): the kit above, the
    /// file without its extension below.
    #[must_use]
    pub fn sample(path: &str) -> Self {
        let (kit, file) = (folder(path), file_name(path));
        let name = file.rsplit_once('.').map_or(file, |(stem, _)| if stem.is_empty() { file } else { stem });
        Self { source: kit.to_owned(), name: name.to_owned() }
    }
}

impl View<'_> {
    /// Which tracks are heard.
    fn heard(&self) -> Heard<'_> {
        Heard { switches: &self.switches, live_muted: self.live_muted }
    }
}

/// A track's mute and solo switches, as shown or as taken back from their lanes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MuteSolo {
    pub mute: bool,
    pub solo: bool,
}

/// The editor in the main place (top-left), with what it shows.
#[derive(Debug)]
pub enum MainView<'a> {
    Kit(KitView<'a>),
    /// The song panel, and where its ground is kept while the song plays.
    Song(SongView<'a>, &'a RefCell<GroundCache>),
    /// The piano roll and its title.
    PianoRoll(RollView<'a>),
    /// The synth editor (the session paints it).
    Synth,
    /// The synth editor, on the family of its preset.
    Breed,
    /// The mixer (the session paints it).
    Mixer,
    /// The pattern on a record (the session paints it).
    Orbit,
    /// The tracks on a stage, over its drawer of pads or not (the session paints it).
    Stage {
        has_pads: bool,
    },
    /// The effects of a track as pedals (the session paints them).
    Pedals,
    Grid,
}

/// The footer's song: the one selected, or the one playing and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongLine {
    pub text: String,
    pub is_playing: bool,
}

/// What to show.
#[derive(Debug)]
pub struct View<'a> {
    pub pattern: Option<&'a Pattern>,
    /// Playhead, as a fraction of the beats shown.
    pub playhead: Option<f64>,
    /// The selected song, or the song playing and where.
    pub song: Option<&'a SongLine>,
    pub cursor: Option<StepAt>,
    /// Selected note: track and index in its notes.
    pub selected: Option<(usize, usize)>,
    /// The zone drawn over the grid (Shift+drag).
    pub zone: Option<Zone>,
    /// Outcome of the last action while it is news; empty after: the help takes its place.
    pub message: &'a str,
    /// Problems to show above the key help, most important first.
    pub status: &'a [String],
    /// The editor in the main place (top-left).
    pub main: MainView<'a>,
    /// What each track plays (its sample, its synth preset), under its name.
    pub sounds: Vec<SoundLabel>,
    /// Width kept on the right (for the track editor).
    pub right: i32,
    /// Where the grid is: its beats, its lane's height, its first track row.
    pub grid: GridPlace,
    /// The step a note dragged in the grid would go to.
    pub note_drop: Option<StepAt>,
    /// The loop and the play cursor on the ruler.
    pub ruler_marks: RulerMarks,
    /// The note editor is under the main editor (the grid, the piano roll).
    pub note_editor: bool,
    /// The track the lane under the grid shows, and the lane (an index in
    /// `editors::LANES`).
    pub lane: (Option<usize>, usize),
    /// The LFO that moves the lane's setting on that track.
    pub lane_lfo: Option<LaneLfo>,
    /// Per-track levels (0–1) for the VU meter stripe, when playing.
    pub levels: Vec<f32>,
    /// A track being dragged by its name: from which row to which.
    pub track_drop: Option<(usize, usize)>,
    /// The tracks the MIDI controls mute, bit `t` for track `t`.
    pub live_muted: u64,
    /// Mute and solo as shown, by track: while the song plays, what its
    /// automation lanes set; empty, or past its end, the tracks' own.
    pub switches: Vec<MuteSolo>,
    /// The help line for what is under the pointer; `None`: the view's keys.
    pub hint: Option<&'a str>,
    /// The track whose name is under the pointer: drawn lighter, with the mark of its menu.
    pub hovered_track: Option<usize>,
    /// Mute and solo taken back from their lanes, by track: marked on their boxes.
    pub switches_taken_back: Vec<MuteSolo>,
}

mod beat_window;
mod body;
pub(crate) mod control_list;
mod draw;
mod grid;
mod grid_place;
mod header;
mod kit;
mod layout;
mod live_bar;
mod modal;
mod note_cells;
mod notice;
mod repeats;
mod row_colors;
mod row_window;
mod silence;
#[cfg(test)]
mod tests;

pub use beat_window::{BarHold, BeatWindow};
#[cfg(test)]
pub use body::TRACK_EDITOR_HEIGHT;
pub use body::{Body, Shown, TRACK_EDITOR_WIDTH, min_window_size};
pub(crate) use body::{MIN_STATUS_LINES, NOTE_GAP};
pub use draw::draw;
pub(crate) use grid::{flat_note_color, note_color};
pub use grid_place::GridPlace;
#[cfg(test)]
pub use header::SPECTRUM_TITLE;
pub use header::{
    GROOVE_AMOUNT_LABEL, HeaderCard, HeaderControls, LOGO_OPACITY, MACROS, SONG_BADGE, after_badge, badge_chip,
    header_controls, right_badge_x, waiting_badge,
};
pub use kit::{KIT_DESC_LINES, KIT_FACTS, KitLayout, KitView};
pub use layout::{Layout, Spot, TrackBox, page_beats};
pub use live_bar::{
    ARRANGE_TITLE, EVOLVE_LABEL, GATE, GenerateControls, KEEP_LABEL, LiveBar, PERFORM_LABEL, STUTTER_LABEL,
    TRIES_TITLE, TRIGGER_GROUPS, TryControls, generate_title, led_label_x, live_bar,
};
pub use modal::{Field, Hit as ModalHit, Modal};
pub use note_cells::{lock_marks, note_slice, slice_at, step_notes};
pub use notice::{
    NoticeButton, draw_notice_scrolled, draw_notice_with_image, draw_toast, draw_tooltip, notice_rows, toast_gap,
    toast_rect,
};
pub(crate) use repeats::repeats;
pub use row_window::RowWindow;
pub use silence::{Heard, silent_color};

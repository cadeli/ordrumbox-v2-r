//! What is done in the window under the music, drawn at random from a seed:
//! the same seed draws the same steps for a library.

use ordrumbox_core::{Rng, Stutter, Trigger};
use ordrumbox_ui::Command;

/// The chance that a step holds JAM's surface too.
const SURFACE_CHANCE: f64 = 0.1;
/// The chance that a step follows the MIDI clock, or lets it go.
const CLOCK_CHANCE: f64 = 0.2;
/// Window updates after a step, from the least to the most.
const UPDATES: (usize, usize) = (10, 110);

/// The commands that change what plays. None opens a dialog, a file or
/// another program, nor draws at random itself (which no seed here replays).
/// One written twice is drawn twice as often.
const COMMANDS: [Command; 45] = [
    Command::PlayPattern,
    Command::PlayPattern,
    Command::PlaySong,
    Command::PlaySong,
    Command::Rewind,
    Command::NextPattern,
    Command::NextPattern,
    Command::PreviousPattern,
    Command::NextSong,
    Command::PreviousSong,
    Command::NextKit,
    Command::NextKit,
    Command::PreviousKit,
    Command::Mute,
    Command::Solo,
    Command::TempoUp,
    Command::TempoDown,
    Command::LengthUp,
    Command::LengthDown,
    Command::ToggleLoop,
    Command::ClearLoop,
    Command::Metronome,
    Command::Binaural,
    Command::Record,
    Command::RecordAutomation,
    Command::ResumeAutomation,
    Command::PreviewTrack,
    Command::Panic,
    Command::PerformAuto,
    Command::AutoAll,
    Command::ClearPattern,
    Command::DuplicatePattern,
    Command::AddTrack,
    Command::RemoveTrack,
    Command::CopyTrack,
    Command::PasteTrack,
    Command::ShortenLoop,
    Command::CompactTracks,
    Command::ConvertToSynth,
    Command::AutoAssignAll,
    Command::Undo,
    Command::Undo,
    Command::Undo,
    Command::Redo,
    Command::ToggleAccent,
];

/// One thing done in the window.
#[derive(Debug, Clone, Copy)]
pub struct Step {
    pub command: Command,
    /// JAM's surface is held there, before the command.
    pub surface: Option<(i32, i32)>,
    pub toggles_clock: bool,
    /// Window updates before the next step.
    pub update_count: usize,
}

/// The steps of a library, without end: the first one plays.
#[derive(Debug)]
pub struct Steps {
    rng: Rng,
    is_first: bool,
}

impl Steps {
    /// Those of `seed` for the library at `path`, whichever others are played.
    pub fn new(seed: u64, path: &str) -> Self {
        let seed = path.bytes().fold(seed, |seed, byte| seed.wrapping_mul(31).wrapping_add(byte.into()));
        Self { rng: Rng::new(seed), is_first: true }
    }

    /// One of [`COMMANDS`], of the Perform triggers or of the stutters, each as likely.
    fn command(&mut self) -> Command {
        let (triggers, stutters) = (Trigger::ALL.len(), Stutter::ALL.len());
        let drawn = self.rng.index_below(COMMANDS.len() + triggers + stutters);
        match drawn.checked_sub(COMMANDS.len()) {
            None => COMMANDS[drawn],
            Some(at) if at < triggers => Command::Perform(Trigger::ALL[at]),
            Some(at) => Command::Stutter(Stutter::ALL[at - triggers]),
        }
    }
}

impl Iterator for Steps {
    type Item = Step;

    fn next(&mut self) -> Option<Step> {
        let command = if self.is_first { Command::PlayPattern } else { self.command() };
        self.is_first = false;
        // On the surface as it is drawn in a window of 1500 x 1000 (`play.rs`).
        let surface = self.rng.chance(SURFACE_CHANCE);
        let at = (1100 + self.rng.index_below(200) as i32, 700 + self.rng.index_below(200) as i32);
        let toggles_clock = self.rng.chance(CLOCK_CHANCE);
        let update_count = UPDATES.0 + self.rng.index_below(UPDATES.1 - UPDATES.0 + 1);
        Some(Step { command, surface: surface.then_some(at), toggles_clock, update_count })
    }
}

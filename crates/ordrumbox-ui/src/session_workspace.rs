//! Which view is shown under the header (the grid, Orbit, the piano roll, the song
//! panel, the synth editor, the mixer, the stage) and, apart from it, the play mode the
//! mode switch chose.

use super::Session;
use super::session_types::Workspace;
use crate::panel::ViewButton;
use crate::play_mode::PlayMode;
use ordrumbox_core::ActiveClip;
use ordrumbox_engine::Mode;

impl Workspace {
    /// The view button that shows it.
    pub(super) const fn view_button(self) -> ViewButton {
        match self {
            Self::Grid => ViewButton::Grid,
            Self::PianoRoll => ViewButton::PianoRoll,
            Self::Song => ViewButton::Song,
            Self::Synth => ViewButton::Synth,
            Self::Mixer => ViewButton::Mixer,
            Self::Orbit => ViewButton::Orbit,
            Self::Stage => ViewButton::Stage,
        }
    }
}

impl Session {
    /// The view button of the workspace shown, if nothing is over it.
    pub(super) fn shown_view_button(&self) -> Option<ViewButton> {
        (self.main_editor() == self.workspace.into()).then(|| self.workspace.view_button())
    }

    /// The command of `workspace`: show it, or the grid when it is up
    /// already; under the pedals, it is not.
    pub(super) fn toggle_workspace(&mut self, workspace: Workspace) {
        let is_up = self.workspace == workspace && !self.chrome.has_pedals;
        self.set_workspace(if is_up { Workspace::Grid } else { workspace });
    }

    /// A view button pressed: show that view, or the grid when it is shown, as
    /// its key does.
    pub(super) fn press_view_button(&mut self, button: ViewButton) {
        if self.shown_view_button() == Some(button) {
            self.show_grid();
        } else {
            self.show_view(button);
        }
    }

    /// Show the view of `button`, unless it is shown. KIT toggles the kit
    /// editor over the main editor.
    pub(super) fn show_view(&mut self, button: ViewButton) {
        // KIT is the one button that shows no workspace.
        let Some(target) = Workspace::ALL.into_iter().find(|w| w.view_button() == button) else {
            self.toggle_kit_editor();
            return;
        };
        if self.workspace == target {
            // The button of the view under the kit editor or the pedals closes them.
            self.close_pedals();
            return self.kit_editor.close();
        }
        // Another view is shown: its toggle shows this one.
        match target {
            Workspace::Grid => self.show_grid(),
            Workspace::PianoRoll => self.toggle_piano_roll(),
            Workspace::Song => self.toggle_song_view(),
            Workspace::Synth => self.toggle_synth(),
            Workspace::Mixer => self.toggle_mixer(),
            Workspace::Orbit => self.toggle_orbit(),
            Workspace::Stage => self.toggle_stage(),
        }
    }

    /// A mode button: the pattern or the song mode, and the view of that
    /// mode: the song panel, or the grid in its place (another view is left
    /// as it is for the pattern mode).
    pub(super) fn show_mode(&mut self, mode: PlayMode) {
        self.set_mode(mode);
        let song = mode == PlayMode::Song;
        if song != (self.workspace == Workspace::Song) || self.kit_editor.is_open() {
            self.show_view(if song { ViewButton::Song } else { ViewButton::Grid });
        }
    }

    /// The mode switch: `mode` and its view. From the song to the pattern
    /// while the song plays, the pattern it plays now is shown and played.
    pub(super) fn switch_mode(&mut self, mode: PlayMode) {
        if mode == PlayMode::Pattern
            && self.mode == PlayMode::Song
            && let Some(clip) = self.song_clip_playing()
        {
            self.show_pattern(clip.pattern_index);
        }
        self.show_mode(mode);
    }

    /// The play mode is `mode`. While playing, what the mode plays is heard
    /// from its start, unless it is already: a pattern playing for the
    /// pattern mode, the selected song for the song mode.
    pub(super) fn set_mode(&mut self, mode: PlayMode) {
        self.choose_mode(mode);
        let target = self.play_mode();
        let is_heard = match mode {
            PlayMode::Pattern => self.playback.is_pattern_mode(),
            PlayMode::Song => self.playback.plays(target),
        };
        if self.is_playing() && !is_heard {
            self.playback.play(&self.editor, target);
        }
    }

    /// The play mode is `mode`, what plays left as it is. From the song to
    /// the pattern, the pattern takes the song's tempo, unless it is the one
    /// playing: it keeps its own.
    pub(super) fn choose_mode(&mut self, mode: PlayMode) {
        if self.mode == mode {
            return;
        }
        let is_pattern_playing = self.play_mode_heard() == Some(PlayMode::Pattern);
        let song_tempo = self.tempo_song().map(|_| self.tempo()).filter(|_| !is_pattern_playing);
        self.set_play_mode(mode);
        if let (PlayMode::Pattern, Some(bpm)) = (mode, song_tempo) {
            self.set_tempo_of(None, bpm);
        }
    }

    /// The play mode is `mode`, and the editor links the song's tracks in
    /// the song mode: an edit of one goes to every track of its instrument.
    pub(super) fn set_play_mode(&mut self, mode: PlayMode) {
        self.mode = mode;
        self.editor.set_song_linked(mode == PlayMode::Song);
    }

    /// The song mode is chosen (the mode switch), whatever the view.
    pub(super) fn is_song_mode(&self) -> bool {
        self.mode == PlayMode::Song
    }

    /// Show the grid (View > Grid, F5).
    pub(super) fn show_grid(&mut self) {
        self.set_workspace(Workspace::Grid);
    }

    /// Show `workspace`. What plays goes on: the view does not change the mode.
    pub(super) fn set_workspace(&mut self, workspace: Workspace) {
        self.workspace = workspace;
        self.chrome.learn = None;
        self.chrome.has_pedals = false;
        if workspace == Workspace::Song {
            self.song_panel.unpin_pattern();
        }
        if workspace != Workspace::Synth {
            self.synth_editor.close();
        }
        self.kit_editor.close();
        self.chrome.widgets.focus = None;
        self.chrome.widgets.close_dropdown();
        self.song_panel.leave();
        self.roll.abandon(&mut self.selection.roll_zone);
    }

    /// What Space plays: the selected song in song mode, else the pattern.
    fn play_mode(&self) -> Mode {
        self.mode_of(self.mode)
    }

    /// What `mode` plays: the selected song, or the selected pattern.
    pub(super) fn mode_of(&self, mode: PlayMode) -> Mode {
        match mode {
            PlayMode::Song => Mode::Song(self.editor.selected_song()),
            PlayMode::Pattern => Mode::Pattern(self.pattern_index),
        }
    }

    /// The clip the song plays now, if a song plays: the first of the clips
    /// sounding at the playhead (`None` when stopped or between clips).
    pub(super) fn song_clip_playing(&self) -> Option<ActiveClip> {
        let Some(Mode::Song(s)) = self.playback.mode().filter(|_| self.is_playing()) else {
            return None;
        };
        let library = self.editor.library();
        let tick = self.playback.tick()?;
        library.songs.get(s)?.active_clips_at(&library.patterns, tick).into_iter().next()
    }

    /// While a song plays, the grid, Orbit and the piano roll show the pattern it
    /// plays now, once the user holds nothing and has nothing open; called
    /// every frame (`Session::update`).
    pub(super) fn follow_song_pattern(&mut self) {
        if !matches!(self.workspace, Workspace::Grid | Workspace::Orbit | Workspace::PianoRoll)
            || self.song_panel.is_pattern_pinned()
            || self.is_busy()
        {
            return;
        }
        let Some(clip) = self.song_clip_playing().filter(|clip| clip.pattern_index != self.pattern_index) else {
            return;
        };
        self.set_shown_pattern(clip.pattern_index);
    }

    /// Pattern `index` is the one shown, from its first beat, nothing
    /// selected but, in song mode, the track of the same instrument; what was
    /// held or open for another is dropped.
    pub(super) fn set_shown_pattern(&mut self, index: usize) {
        let instrument = self.is_song_mode().then(|| self.current_instrument()).flatten();
        if index != self.pattern_index {
            self.drop_targets();
            self.note_pattern_left();
        }
        self.pattern_index = index;
        self.deselect();
        if let Some(name) = instrument {
            self.select_instrument(name);
        }
        self.chrome.beat_window.rewind();
    }

    /// The pattern shown is about to be left: kept as the latest of those
    /// shown before, once.
    fn note_pattern_left(&mut self) {
        let Some(id) = self.pattern().map(|p| p.id.clone()) else { return };
        self.patterns_before.retain(|before| *before != id);
        self.patterns_before.push(id);
    }

    /// The latest pattern shown before that the library still holds.
    pub(super) fn pattern_before(&self) -> Option<usize> {
        self.patterns_before.iter().rev().find_map(|id| self.editor.library().pattern_index(id))
    }
}

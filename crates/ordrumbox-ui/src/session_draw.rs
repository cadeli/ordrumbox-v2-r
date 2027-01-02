//! The session drawn: the window split and what it shows, and the frame.

use super::Session;
use super::session_chrome::EditorPane;
use super::session_drag_preview::DragPreview;
use super::session_overlay::Overlay;
use super::session_types::{MainEditor, Workspace};
use crate::action_log::LogLayout;
use crate::canvas::Canvas;
use crate::demo_browser::{self, DemoLayout};
use crate::image::ScaledCache;
use crate::menu::search::SearchLayout;
use crate::panel::Item;
use crate::picker::PickerLayout;
use crate::render_caches::RenderCaches;
use crate::scale::Scale;
use crate::shown_part::{Bands, ShownPart};
use crate::song_view::Row;
use crate::theme::{Ground, Look};
use crate::view::{MainView, SongLine, View};
use crate::{action_log, frame, image, menu, picker, theme, view};
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Library, Pattern, Song};
use ordrumbox_engine::Mode;
use ordrumbox_engine::pass::song_strips;
use std::time::Instant;

/// A pattern chosen while another plays: it starts when that one's loop ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Waiting {
    /// The pattern heard until then.
    pub(crate) pattern_heard: usize,
    /// The beats left to it, the one playing included.
    pub(crate) beats_left: i32,
    /// The blink of the marker: on in the first half of each beat.
    pub(crate) is_lit: bool,
}

impl Session {
    /// The window split for `size` (a real window size): the main editor
    /// region (top-left) and the note editor under it.
    pub(crate) fn body(&self, size: (i32, i32, Scale)) -> view::Body {
        let (width, height, scale) = size;
        let right = self.track_editor_width(width, scale);
        view::Body::new(width, height, scale, right, self.status.len(), self.note_editor_shown())
    }

    /// The view shown edits notes: the grid, Orbit or the piano roll.
    pub(super) fn edits_notes(&self) -> bool {
        matches!(self.main_editor(), MainEditor::Grid | MainEditor::Orbit | MainEditor::PianoRoll)
    }

    /// The note editor is shown, under a view that edits notes.
    pub(crate) fn note_editor_shown(&self) -> bool {
        self.chrome.panes.is_shown(EditorPane::Note) && self.edits_notes()
    }

    /// What the window shows that sets the room the layout needs.
    pub fn shown(&self) -> view::Shown {
        view::Shown {
            track_editor: self.is_track_editor_shown(),
            // JAM is laid out for the smallest window of the grid alone.
            grid: self.is_grid_shown() || self.is_jam_open(),
            note_editor: self.chrome.panes.is_shown(EditorPane::Note) && !self.is_jam_open(),
        }
    }

    /// The wait of the pattern shown while another one plays its loop to the end.
    pub(crate) fn waiting(&self) -> Option<Waiting> {
        let heard = self.playback.pattern_playing()?;
        let (playing, at) = (heard.pattern_index(), heard.position());
        if playing == self.pattern_index {
            return None;
        }
        let beat_count = self.editor.library().patterns.get(playing).map_or(1, |p| p.beat_count());
        let beat = at.frame as f64 / at.frames.max(1) as f64 * f64::from(beat_count);
        Some(Waiting {
            pattern_heard: playing,
            beats_left: (beat_count - beat.floor() as i32).max(1),
            is_lit: beat.fract() < 0.5,
        })
    }

    /// The window's size and scale (where the lists opened from the menus go).
    pub fn set_size(&mut self, size: (i32, i32, Scale)) {
        self.chrome.panel_size = size;
    }

    /// Before a frame of `size` is drawn at `now`: the actions and messages
    /// noted (toasts), the grid and the piano roll brought to the playhead or
    /// the cursor, the meters and the spectrums fallen by the time since the
    /// last frame.
    pub fn update_view(&mut self, size: (i32, i32, Scale), now: Instant) {
        self.close_stale_lfo_popup();
        self.note_actions();
        self.note_message();
        let elapsed = self.chrome.frame_elapsed(now);
        self.update_scope(elapsed);
        self.follow_beats(size, self.played_fraction());
        if self.piano_roll_open() {
            self.roll_follow_playhead();
        }
        self.follow_rows(size);
        let levels = self.playback.levels();
        self.chrome.smooth_levels(&levels, elapsed);
    }

    /// The window shows `part` of the UI.
    pub(crate) fn set_shown_part(&mut self, part: ShownPart, window: (i32, i32)) {
        self.chrome.set_part(part, window);
    }

    /// What stays in place as the middle of the UI, `height` high, scrolls.
    pub(crate) fn fixed_bands(&self, height: i32, scale: Scale) -> Bands {
        frame::fixed_bands(height, scale, self.status.len(), self.is_jam_open())
    }

    /// Draw the window as [`Self::update_view`] left it, when it shows the
    /// whole UI, with what `caches` kept of the frame before.
    pub(crate) fn draw(&self, canvas: &mut Canvas, caches: &mut RenderCaches, scale: Scale) {
        self.draw_view(canvas, caches, scale);
        self.draw_over_view(canvas, (canvas.width(), canvas.height(), scale));
    }

    /// Draw the UI, without what opens over it.
    pub(crate) fn draw_view(&self, canvas: &mut Canvas, caches: &mut RenderCaches, scale: Scale) {
        self.set_colors();
        let size = (canvas.width(), canvas.height(), scale);
        let layout = self.panel_layout(size.0, size.1, scale);
        let played = self.played_fraction();
        let shown_beats = self.shown_beats(size);
        let library = self.editor.library();
        let playing = self.playing_song(library).zip(self.playback.tick());
        let song = self.song_line(playing);
        let preview = self.drag_preview();
        let pattern = preview.as_ref().map(|preview| &preview.pattern).or_else(|| self.pattern());
        // Smoothed per-track levels for the VU meter stripe (peak-hold + decay).
        let levels = self.levels_of(library, pattern);
        let selected = preview.as_ref().map_or(self.selection.selected, |preview| preview.selected);
        let rows = if self.workspace == Workspace::Song { self.song_rows() } else { Vec::new() };
        let main = self.main_view(size, (pattern, preview.as_ref()), &rows, &levels);
        let view = View {
            pattern,
            sounds: pattern.map_or_else(Vec::new, |p| (0..p.tracks.len()).map(|t| self.track_sound_lines(t)).collect()),
            main: main.unwrap_or(MainView::Grid),
            right: layout.right,
            grid: self.grid_place(),
            note_drop: self.grid_note_drop(),
            ruler_marks: self.ruler_marks(),
            lane: (self.editor_track(), usize::from(self.editors.lane)),
            lane_lfo: self.lane_lfo(),
            note_editor: self.note_editor_shown(),
            levels,
            live_muted: self.followed.muted,
            switches: self.every_switch(),
            switches_taken_back: self.switches_taken_back(),
            hint: self.hint(),
            hovered_track: self.hovered_track(),
            track_drop: self.track_drop(size),
            playhead: played.map(|played| self.playhead(played, shown_beats)),
            song: song.as_ref(),
            cursor: self.selection.cursor,
            selected,
            zone: self.selection.zone,
            message: self.message_shown(),
            status: &self.status,
        };
        view::draw(canvas, &view, &mut caches.song_ground, scale);
        let (items, over) = layout.items.split_at(layout.over);
        self.draw_editors((canvas, caches), scale, items, &view.levels);
        self.draw_learn(canvas, &layout, scale);
        // The LFO popup, beside its control.
        crate::panel::draw(canvas, over, self.chrome.widgets.focus, scale);
    }

    /// The main editor and its layout, in a window of `size`: the song's `rows`, the roll of
    /// `pattern` (the one of `preview` while a drag is shown, with its note selected) and the kit played at `levels`.
    fn main_view<'a>(
        &'a self,
        size: (i32, i32, Scale),
        (pattern, preview): (Option<&'a Pattern>, Option<&DragPreview>),
        rows: &'a [Row],
        levels: &[f32],
    ) -> Option<MainView<'a>> {
        match self.main_editor() {
            MainEditor::Kit => {
                let layout = self.kit_layout(size);
                self.kit_view(self.kit_first(&layout), levels).map(|view| MainView::Kit(view, layout))
            }
            MainEditor::Song => {
                let layout = self.song_layout(size);
                Some(MainView::Song(self.song_view_data(rows, &layout), layout))
            }
            MainEditor::PianoRoll => {
                let layout = self.roll_layout(size);
                let mut view = self.roll_view_of(&layout, pattern?)?;
                if let Some(preview) = preview {
                    view.selected = preview.selected.filter(|&(t, _)| Some(t) == self.editor_track()).map(|(_, n)| n);
                }
                Some(MainView::PianoRoll(view, layout))
            }
            editor => Some(self.painted_view(editor)),
        }
    }

    /// The colours of the frame to draw: the scheme, and the ground of the main editor.
    fn set_colors(&self) {
        // The scheme is per thread (`theme.rs`): set where the frame is drawn.
        // Always one: the settings' number is checked when read (`session_color.rs`).
        let is_scheme = theme::set_scheme(self.chrome.color_scheme);
        debug_assert!(is_scheme, "colour scheme {}", self.chrome.color_scheme);
        theme::set_ground(ground_of(self.main_editor()));
    }

    /// The view of an `editor` the session paints itself; the grid for the others.
    fn painted_view(&self, editor: MainEditor) -> MainView<'static> {
        match editor {
            MainEditor::Synth if self.synth_editor.breed().is_some() => MainView::Breed,
            MainEditor::Synth => MainView::Synth,
            MainEditor::Mixer => MainView::Mixer,
            MainEditor::Orbit => MainView::Orbit,
            MainEditor::Pedals => MainView::Pedals,
            MainEditor::Stage => MainView::Stage,
            MainEditor::Grid | MainEditor::PianoRoll | MainEditor::Kit | MainEditor::Song => MainView::Grid,
        }
    }

    /// The song at the right of the info line, `playing` at a tick or not.
    fn song_line(&self, playing: Option<(&Song, u64)>) -> Option<SongLine> {
        let library = self.editor.library();
        match self.waiting().and_then(|waiting| library.patterns.get(waiting.pattern_heard)) {
            // The grid shows the next one: the name of the one heard.
            Some(heard) => Some(SongLine { text: format!("PATT {}", heard.display_name()), is_playing: true }),
            None => song_text(library, playing, self.editor.selected_song()),
        }
    }

    /// The song of `library` playing, if one is.
    fn playing_song<'a>(&self, library: &'a Library) -> Option<&'a Song> {
        match self.playback.mode() {
            Some(Mode::Song(s)) => library.songs.get(s),
            _ => None,
        }
    }

    /// The smoothed levels, one per track of `pattern`. The engine meters
    /// its strips: the tracks of the pattern playing, or while a song plays
    /// one per instrument of the song (`song_strips`), whose level each
    /// track of that instrument shows.
    pub(super) fn levels_of(&self, library: &Library, pattern: Option<&Pattern>) -> Vec<f32> {
        let levels = self.chrome.track_levels();
        let (Some(song), Some(pattern)) = (self.playing_song(library), pattern) else { return levels.to_vec() };
        let strips = song_strips(song, &library.patterns);
        let strip_of = |name: &str| strips.iter().position(|&(p, t)| library.patterns[p].tracks[t].name == name);
        pattern
            .tracks
            .iter()
            .map(|track| strip_of(&track.name).and_then(|i| levels.get(i).copied()).unwrap_or(0.0))
            .collect()
    }

    /// The track whose name the mouse is over.
    fn hovered_track(&self) -> Option<usize> {
        match self.chrome.hover {
            Some(crate::view::Spot::Name(t)) => Some(t),
            _ => None,
        }
    }

    /// Where the playhead is in the beats shown (`shown_beats` from the
    /// window's first), the pattern `played` that far.
    fn playhead(&self, played: f64, shown_beats: i32) -> f64 {
        let total_beats = self.pattern().map_or(1, |pat| pat.beat_count());
        let first = self.chrome.beat_window.first().clamp(0, total_beats - 1);
        playhead_in_window(played, total_beats, first, shown_beats)
    }

    /// What goes over the view: the synth, the map of sounds, the mixer, Orbit, the stage, its pads or its pedals, the panel's
    /// controls, the header's and the live bar's pictures.
    fn draw_editors(
        &self,
        (canvas, caches): (&mut Canvas, &mut RenderCaches),
        scale: Scale,
        items: &[Item],
        levels: &[f32],
    ) {
        self.draw_synth(canvas, caches, scale);
        self.draw_sound_map(canvas, caches, scale);
        self.draw_mixer(canvas, scale, levels);
        self.draw_orbit(canvas, caches, scale, levels);
        self.draw_stage(canvas, caches, scale, levels);
        self.draw_jam(canvas, scale);
        self.draw_pedals(canvas, scale, levels);
        // Under the LFO popup, the focus is its own.
        let focus = self.chrome.widgets.focus.filter(|_| self.chrome.widgets.lfo_popup.is_none());
        crate::panel::draw(canvas, items, focus, scale);
        self.draw_header(canvas, &mut caches.images, scale);
        if self.is_jam_open() {
            // The pads are in the live bar's place.
            return;
        }
        self.draw_dj(canvas, &mut caches.images, scale);
        self.draw_chords(canvas, caches, items, scale);
        self.draw_tries(canvas, scale);
    }

    /// The header's pictures: the logo and the spectrum.
    fn draw_header(&self, canvas: &mut Canvas, images: &mut ScaledCache, scale: Scale) {
        let logo = view::header_controls(canvas.width(), scale).logo;
        let logo_opacity = match theme::look() {
            Look::Flat => view::LOGO_OPACITY,
            Look::Cartoon => u8::MAX,
        };
        canvas.draw_scaled(logo.x, logo.y, &images.image(&image::LOGO, logo.h), logo_opacity);
        self.draw_spectrum(canvas, scale);
    }

    /// What goes over everything, on the window's `canvas`, the UI under it
    /// being of `size`: the toasts, the tooltip, the menus, the open list or
    /// entry and the overlay. JAM has no toast: they would hide
    /// its scene or its pads, and its footer says the message instead.
    pub(crate) fn draw_over_view(&self, canvas: &mut Canvas, size: (i32, i32, Scale)) {
        let scale = size.2;
        if !self.is_jam_open() {
            let bottom = self.toast_bottom(size);
            for (rect, toast) in self.flash.rects(canvas.width(), bottom, scale) {
                view::draw_toast(canvas, &toast.text, rect.bottom(), scale);
            }
        }
        self.draw_tooltip(canvas, size);
        let menus = self.menus();
        menu::draw(canvas, &menus, self.chrome.menu, scale);
        menu::draw_library(canvas, &menus, &self.project_name(), self.library_state(), scale);
        self.draw_overlay(canvas, scale);
        // A list may be a dialog's: over it.
        if let Some(dropdown) = self.chrome.widgets.dropdown() {
            dropdown.draw(canvas, scale);
        }
        if let Some(entry) = self.chrome.widgets.entry() {
            entry.draw(canvas, scale);
        }
    }

    /// The DJ's pose now (`image::dj`): all of them every `POSE_BEATS` beats played.
    fn dj_pose(&self) -> usize {
        self.playback.tick().map_or(image::DJ_REST, pose_at)
    }

    /// The DJ of the cartoon look, who plays along.
    fn draw_dj(&self, canvas: &mut Canvas, images: &mut ScaledCache, scale: Scale) {
        let Some(rect) = view::live_bar(canvas.width(), canvas.height(), scale).dj else { return };
        let dj = images.image(&image::dj(self.dj_pose()), rect.h);
        canvas.draw_scaled(rect.x, rect.y, &dj, u8::MAX);
    }

    /// How far the pattern shown has played, from 0 to 1: the pattern's
    /// pass, or the song's clip of it; `None` while it does not play (it
    /// waits for another pattern, or the song plays another).
    pub(super) fn played_fraction(&self) -> Option<f64> {
        if !self.is_playing() || self.waiting().is_some() {
            return None;
        }
        match self.playback.mode() {
            Some(Mode::Song(_)) => self
                .song_clip_playing()
                .filter(|clip| clip.pattern_index == self.pattern_index)
                .map(|clip| clip.local_tick as f64 / clip.pattern_ticks.max(1) as f64),
            _ => {
                let beats = self.pattern().map_or(1, |p| p.beat_count());
                let ticks = f64::from(beats) * f64::from(TICK);
                self.playback.pattern_tick().map(|tick| f64::from(tick) / ticks)
            }
        }
    }

    /// The beats a full window of the grid, or a turn of Orbit, shows.
    pub(super) fn shown_beats(&self, size: (i32, i32, Scale)) -> i32 {
        let total = self.pattern().map_or(1, |p| p.beat_count());
        let fit = if self.is_orbit_open() {
            crate::orbit_view::turn_beats(total)
        } else {
            view::page_beats(self.body(size).main_w, size.2)
        };
        self.chrome.beat_window.shown(fit, total)
    }

    /// Bring the playhead, `played` through the pattern, else the cursor, in sight of the grid.
    fn follow_beats(&mut self, size: (i32, i32, Scale), played: Option<f64>) {
        let total = self.pattern().map_or(1, |p| p.beat_count());
        let shown = self.shown_beats(size);
        let playhead = played.map(|played| (played * f64::from(total)).floor() as i32);
        self.chrome.beat_window.follow(shown, playhead, self.selection.cursor.map(|c| c.beat));
    }

    /// The overlay open over the window, if any.
    fn draw_overlay(&self, canvas: &mut Canvas, scale: Scale) {
        match &self.chrome.overlay {
            Some(Overlay::Picker(p)) => {
                let layout = PickerLayout::new(canvas.width(), canvas.height(), scale);
                picker::draw(canvas, p, &layout);
            }
            Some(Overlay::Shortcuts { scroll, filter }) => {
                let title = if filter.is_empty() {
                    "Keyboard shortcuts, type to search".to_owned()
                } else {
                    format!("Keyboard shortcuts: {filter}_")
                };
                view::draw_notice_scrolled(canvas, &title, &self.shortcut_lines(filter), *scroll, scale);
            }
            Some(Overlay::About(lines)) => {
                view::draw_notice_with_image(canvas, "About orDrumbox", &image::LOGO, lines, scale);
            }
            Some(Overlay::Controls(draft)) => {
                let layout = draft.layout((canvas.width(), canvas.height(), scale));
                view::control_list::draw(canvas, &draft.list(&self.controls), &layout);
            }
            Some(Overlay::Preferences(_) | Overlay::NoteTool(_) | Overlay::LoopExport(_)) => {
                if let Some(modal) = self.form_modal() {
                    modal.draw(canvas, scale);
                }
            }
            Some(Overlay::Demos(browser)) => {
                let layout = DemoLayout::new(canvas.width(), canvas.height(), scale);
                demo_browser::draw(canvas, browser, &self.demo_styles, &layout);
            }
            Some(Overlay::MenuSearch(search)) => {
                let layout = SearchLayout::new(canvas.width(), canvas.height(), scale);
                menu::search::draw(canvas, search, &self.menus(), &layout);
            }
            Some(Overlay::History { scroll }) => {
                let layout = LogLayout::new(canvas.width(), canvas.height(), scale);
                action_log::draw(canvas, &self.action_log, *scroll, &layout);
            }
            // The choice notices: what `notice_choice` describes, drawn with
            // its two buttons.
            Some(Overlay::FactoryReset { .. } | Overlay::ConfirmOverwrite { .. } | Overlay::Confirm { .. }) => {
                if let Some(choice) = self.notice_choice() {
                    choice.modal().draw(canvas, scale);
                }
            }
            None => {}
        }
    }
}

/// The header's song text: the song playing and the measure it plays at
/// transport tick `tick` (in a loop over a region, a measure of the
/// region), else the one selected.
fn song_text(library: &Library, playing: Option<(&Song, u64)>, selected: usize) -> Option<SongLine> {
    match playing {
        Some((song, tick)) => {
            let measure = song.measure_at_tick(tick).floor() + 1.0;
            let text = format!("SONG {}  measure {measure}/{}", song.name, song.whole_measures().max(1));
            Some(SongLine { text, is_playing: true })
        }
        None => library.songs.get(selected).map(|s| SongLine { text: format!("song {}", s.name), is_playing: false }),
    }
}

/// Where the playhead, `played` (0 to 1) through the pattern, is on the page
/// that starts at `start_beat` and holds `shown_beats` of the pattern's
/// `total_beats`, from 0 to 1.
fn playhead_in_window(played: f64, total_beats: i32, start_beat: i32, shown_beats: i32) -> f64 {
    let global_beat = played * f64::from(total_beats);
    let start = f64::from(start_beat);
    let page_end = (start + f64::from(shown_beats)).min(f64::from(total_beats));
    ((global_beat - start) / (page_end - start).max(1.0)).clamp(0.0, 1.0)
}

/// How many beats the DJ and the musicians take to go through their poses.
const POSE_BEATS: u64 = 2;

/// The pose at `tick` of who plays along: the poses share `POSE_BEATS` beats equally, the first on the beat.
pub(super) fn pose_at(tick: u64) -> usize {
    let pose_ticks = POSE_BEATS * u64::from(TICK) / image::POSE_COUNT as u64;
    (tick / pose_ticks) as usize % image::POSE_COUNT
}

/// The ground of the window behind `editor`.
const fn ground_of(editor: MainEditor) -> Ground {
    match editor {
        MainEditor::Grid => Ground::Grid,
        MainEditor::PianoRoll => Ground::PianoRoll,
        MainEditor::Synth => Ground::Synth,
        MainEditor::Kit => Ground::Kit,
        MainEditor::Mixer => Ground::Mixer,
        MainEditor::Song => Ground::Song,
        MainEditor::Orbit => Ground::Orbit,
        MainEditor::Stage | MainEditor::Pedals => Ground::Stage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ticks of `measures` measures of four beats.
    fn ticks(measures: f64) -> u64 {
        (measures * 4.0 * f64::from(TICK)) as u64
    }

    #[test]
    fn the_dj_s_hands_are_back_on_the_records_every_other_beat() {
        let turn = POSE_BEATS * u64::from(TICK);
        assert_eq!([0, turn, 7 * turn].map(pose_at), [0; 3]);
        let poses: Vec<_> = (0..turn).map(pose_at).collect();
        assert!(poses.is_sorted(), "in order over the beats");
        assert_eq!(poses.last(), Some(&(image::POSE_COUNT - 1)), "all of them");
    }

    #[test]
    fn the_header_says_the_measure_the_song_plays_from_its_tick() {
        let (library, _) = Library::parse(
            r#"{"songs":[{"name":"s","clips":[{"pattern":"p","startMeasure":0,"measureCount":16}]},
                {"name":"half","clips":[{"pattern":"p","startMeasure":0,"measureCount":2.5}]}],
                "patterns":[{"name":"p","tracks":[]}]}"#,
        )
        .unwrap();
        let [song, half] = &library.songs[..] else { panic!("two songs") };
        // The measure playing of the song's length, a fractional length counted up to a whole one;
        // past its end, a song of 2.5 measures starts again.
        assert_eq!(
            song_text(&library, Some((song, ticks(4.5))), 0).map(|l| (l.text, l.is_playing)),
            Some(("SONG s  measure 5/16".into(), true))
        );
        assert_eq!(
            song_text(&library, Some((half, ticks(2.2))), 0).map(|l| (l.text, l.is_playing)),
            Some(("SONG half  measure 3/3".into(), true))
        );
        assert_eq!(
            song_text(&library, Some((half, ticks(2.6))), 0).map(|l| (l.text, l.is_playing)),
            Some(("SONG half  measure 1/3".into(), true))
        );
        assert_eq!(song_text(&library, None, 1).map(|l| (l.text, l.is_playing)), Some(("song half".into(), false)));
    }
}

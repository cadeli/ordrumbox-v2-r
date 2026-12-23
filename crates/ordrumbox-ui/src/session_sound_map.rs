//! The map of the sounds a track could play (`sound_map.rs`), in the place of
//! the kit editor's table: one is heard under the mouse, in the pattern while
//! it plays, and clicked it becomes the track's, an undo step.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use ordrumbox_core::automation::is_silent;
use ordrumbox_core::num::step_index;
use ordrumbox_engine::TriedSample;
use ordrumbox_engine::analysis::{SoundTraits, sound_traits};
use ordrumbox_engine::assign::samples_for_track;

use super::Session;
use crate::canvas::Canvas;
use crate::face_record::jump_height;
use crate::panel::{Id, Item, MapControl, Rect};
use crate::scale::Scale;
use crate::sound_map::{MapLayout, MapSound, PAGE, SoundMap};

/// The map open.
#[derive(Debug, Default)]
pub(super) struct OpenMap {
    /// The page shown and the track it was turned for; another track's map
    /// opens on the page of the sound it plays.
    page: Option<(String, usize)>,
    /// The place of the sound under the mouse.
    hovered: Option<usize>,
    /// The sample heard last, by its index in the bank, and when.
    heard: Option<(usize, Instant)>,
}

/// The traits of the samples shown so far, by path.
pub(super) type TraitsCache = RefCell<HashMap<String, SoundTraits>>;

impl Session {
    /// Whether the map takes the place of the kit editor's table.
    pub const fn is_sound_map_open(&self) -> bool {
        self.kit_editor.is_open() && self.kit_editor.map.is_some()
    }

    /// The Try others button: the map in the place of the table, or back.
    pub(super) fn toggle_sound_map(&mut self) {
        let map = &mut self.kit_editor.map;
        *map = if map.is_none() { Some(OpenMap::default()) } else { None };
        self.chrome.widgets.focus = None;
        self.follow_sound_map();
    }

    /// Kit > Try other sounds: the kit editor on the map, or closed from there.
    pub(super) fn show_sound_map(&mut self) {
        if !self.kit_editor_open() {
            self.toggle_kit_editor();
        }
        self.toggle_sound_map();
    }

    /// Escape in the kit editor: the map closed first, then the editor.
    pub fn leave_kit_editor(&mut self) {
        if self.is_sound_map_open() { self.toggle_sound_map() } else { self.toggle_kit_editor() }
    }

    /// What the map shows, while it is open on a track.
    pub(super) fn sound_map(&self) -> Option<SoundMap<'_>> {
        let open = self.kit_editor.map.as_ref().filter(|_| self.kit_editor.is_open())?;
        let t = self.editor_track()?;
        let (track, bank) = (self.track(t)?, self.shown_bank()?);
        let samples = samples_for_track(&track.name, bank);
        let path = self.track_sample_path(t);
        let is_played = |&i: &usize| bank.get(i).is_some_and(|s| Some(&s.sample.path) == path.as_ref());
        let page_count = samples.len().div_ceil(PAGE).max(1);
        let page = match &open.page {
            Some((name, page)) if *name == track.name => *page,
            _ => samples.iter().position(is_played).map_or(0, |at| at / PAGE),
        };
        let page = page.min(page_count - 1);
        let shown = samples.iter().skip(page * PAGE).take(PAGE);
        let sounds: Vec<MapSound> = shown.filter_map(|&sample| self.map_sound(sample)).collect();
        let place_of = |sample: usize| sounds.iter().position(|sound| sound.sample == sample);
        let heard = open.heard.and_then(|(sample, since)| {
            let height = jump_height(since, Instant::now())?;
            Some((place_of(sample)?, height))
        });
        let chosen = sounds.iter().position(|sound| Some(&sound.path) == path.as_ref());
        let hovered = open.hovered;
        let plays = self.track_sound_label(t);
        let faces = &self.crew;
        Some(SoundMap { track: &track.name, plays, sounds, page, page_count, chosen, hovered, heard, faces })
    }

    /// Sample `sample` of the bank as the map shows it, measured once.
    fn map_sound(&self, sample: usize) -> Option<MapSound> {
        let shown = self.shown_bank()?.get(sample)?;
        let path = shown.sample.path.clone();
        let mut known = self.kit_editor.traits.borrow_mut();
        let traits = *known.entry(path.clone()).or_insert_with(|| sound_traits(&shown.buffer));
        Some(MapSound { sample, path, kit: shown.kit.clone(), traits })
    }

    /// The map's controls in `area`, in the place of the table.
    pub(super) fn sound_map_items(&self, area: Rect, scale: Scale) -> Vec<Item> {
        let track_count = self.pattern().map_or(0, |pattern| pattern.tracks.len());
        self.sound_map().map_or_else(Vec::new, |map| MapLayout::new(area, scale).items(&map, track_count))
    }

    /// The map painted under its controls, while it is open.
    pub(super) fn draw_sound_map(&self, canvas: &mut Canvas, scale: Scale) {
        if let Some(map) = self.sound_map() {
            let area = self.kit_layout((canvas.width(), canvas.height(), scale)).map_area();
            MapLayout::new(area, scale).draw(canvas, &map);
        }
    }

    /// Whether a face jumps: keep redrawing.
    pub fn is_sound_map_jumping(&self) -> bool {
        let heard = self.kit_editor.map.as_ref().and_then(|map| map.heard);
        self.is_sound_map_open() && heard.is_some_and(|(_, since)| jump_height(since, Instant::now()).is_some())
    }

    /// The sample under the mouse, by its index in the bank.
    fn hovered_sample(&self) -> Option<usize> {
        let place = self.kit_editor.map.as_ref()?.hovered?;
        Some(self.sound_map()?.sounds.get(place)?.sample)
    }

    /// The path of the sample the keyboard plays while the map is open: the
    /// one under the mouse, else the track's.
    pub(super) fn sound_map_path(&self) -> Option<String> {
        match self.hovered_sample() {
            Some(sample) => Some(self.shown_bank()?.get(sample)?.sample.path.clone()),
            None => self.track_sample_path(self.editor_track()?),
        }
    }

    /// The mouse on control `id`, or the keyboard's focus: a sound is heard,
    /// in the pattern while it plays, else once. Whether something changed.
    pub(super) fn sound_map_hover(&mut self, id: Option<Id>) -> bool {
        let hovered = match id {
            Some(Id::SoundMap(MapControl::Sound(place))) => Some(usize::from(place)),
            _ => None,
        };
        let Some(map) = &mut self.kit_editor.map else { return false };
        if map.hovered == hovered {
            return false;
        }
        map.hovered = hovered;
        self.follow_sound_map();
        if let Some(sample) = self.hovered_sample() {
            if let Some(map) = &mut self.kit_editor.map {
                map.heard = Some((sample, Instant::now()));
            }
            if let Some(t) = self.editor_track().filter(|&t| !self.is_heard_in_pattern(t)) {
                self.audition(t, None);
            }
        }
        true
    }

    /// Whether track `t` sounds by itself: its pattern plays, with notes of
    /// the track, and the track is neither muted nor silenced by a solo.
    fn is_heard_in_pattern(&self, t: usize) -> bool {
        let playing = self.playback.controller().and_then(|controller| controller.playing_pattern());
        let Some(pattern) = self.pattern().filter(|_| playing == Some(self.pattern_index)) else { return false };
        !is_silent(&pattern.tracks, t, &[], 0) && pattern.tracks.get(t).is_some_and(|track| !track.notes.is_empty())
    }

    /// The engine tries the sound under the mouse on the track, and none once
    /// the map is left, however it was: call between events.
    pub fn follow_sound_map(&mut self) {
        let tried = self.hovered_sample().filter(|_| self.is_sound_map_open()).and_then(|sample| {
            let (pattern, track) = (self.pattern()?, self.editor_track()?);
            Some(TriedSample { pattern_id: pattern.id.clone(), track, sample })
        });
        if let Some(controller) = self.playback.controller_mut() {
            controller.try_sample(self.editor.library(), tried);
        }
    }

    /// Control `control` of the map pressed.
    pub(super) fn sound_map_activate(&mut self, control: MapControl) {
        match control {
            MapControl::Toggle => self.toggle_sound_map(),
            MapControl::PreviousTrack => self.sound_map_track(-1),
            MapControl::NextTrack => self.sound_map_track(1),
            MapControl::More => self.next_sound_page(),
            MapControl::Sound(place) => self.pick_sound(usize::from(place)),
        }
    }

    /// The map of the track `delta` rows under the one shown, round the pattern.
    pub fn sound_map_track(&mut self, delta: isize) {
        let count = self.pattern().map_or(0, |pattern| pattern.tracks.len());
        if let Some(t) = self.editor_track().filter(|_| count > 0) {
            self.select_track(step_index(t, delta, count));
        }
    }

    /// The sounds after those shown; after the last, the first.
    fn next_sound_page(&mut self) {
        let Some(map) = self.sound_map() else { return };
        let page = Some((map.track.to_owned(), (map.page + 1) % map.page_count));
        if let Some(open) = &mut self.kit_editor.map {
            open.page = page;
        }
    }

    /// The sound at `place` is the track's: an undo step.
    fn pick_sound(&mut self, place: usize) {
        let Some(map) = self.sound_map() else { return };
        let (track, page) = (map.track.to_owned(), map.page);
        let Some(path) = map.sounds.get(place).map(|sound| sound.path.clone()) else { return };
        let Some(t) = self.editor_track() else { return };
        if let Some(open) = &mut self.kit_editor.map {
            open.page = Some((track.clone(), page));
        }
        if self.editor.change_track_sound(self.pattern_index, t, &path) {
            self.edited();
            self.message = format!("{track} plays {path}");
        }
    }
}

#[cfg(test)]
#[path = "session_sound_map/tests.rs"]
mod tests;

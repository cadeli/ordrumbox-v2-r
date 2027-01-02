//! The session's side of the pedals (`pedal_view.rs`), which open over any
//! view, in the place of its track editor: the effects of the track edited, what each track sends to the shared
//! echo and reverb, and the settings of those. Every control is one of the
//! track editor's or of the mixer's, in another place.

use super::Session;
use super::session_panel::{PanelLayout, track_editor_column};
use super::session_types::MainEditor;
use crate::canvas::Canvas;
use crate::control::{Format, Style};
use crate::editors::{self, FX_DEFS, FxDef};
use crate::frame;
use crate::mixer::TrackKnob;
use crate::output;
use crate::panel::{EditorTab, Id, Item, JamControl, Kind, Skin};
use crate::panes::EditorPane;
use crate::pedal_view::{self, PedalLayout, PedalView, Player};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::stage_view::SENDS;
use crate::view::Heard;
use ordrumbox_core::Switch;

/// The setting that names the track that ducks this one.
const DUCKER_KEY: &str = "sidechainSource";

impl Session {
    /// The pedals are shown (the kit editor opens over them).
    pub(crate) fn is_pedals_open(&self) -> bool {
        self.main_editor() == MainEditor::Pedals
    }

    /// PEDALS, View > Pedals: the pedals over the view, or the view again.
    pub fn toggle_pedals(&mut self) {
        if self.is_pedals_open() {
            return self.close_pedals();
        }
        // What the view under them holds is let go, as for another view.
        self.set_workspace(self.workspace);
        self.chrome.has_pedals = true;
    }

    /// The view under the pedals again, if they are over it.
    pub(crate) fn close_pedals(&mut self) {
        if std::mem::take(&mut self.chrome.has_pedals) {
            self.chrome.widgets.focus = None;
            self.chrome.widgets.close_dropdown();
            // The track may be another: nothing of the one before stays marked.
            self.roll.center_rows();
            self.clear_roll_marks();
        }
    }

    /// A tab of the track editor; from the pedals, FX is the way back: the
    /// view under them, with its track editor.
    pub(super) fn show_editor_tab(&mut self, tab: EditorTab) {
        self.editors.tab = tab;
        if self.is_pedals_open() {
            self.close_pedals();
            self.show_pane(EditorPane::Track);
        }
    }

    /// Where the pedals are in a window of `size`, when they are shown.
    pub(super) fn pedal_layout(&self, size: (i32, i32, Scale)) -> Option<PedalLayout> {
        let pattern = self.pattern().filter(|_| self.is_pedals_open())?;
        let (back_x, _) = editors::pedals_button(track_editor_column(size.0, size.2), size.2);
        Some(PedalLayout::new(self.stage_area(size), back_x, pattern.tracks.len(), size.2))
    }

    /// The main editor's region of a window of `size`, inside its margins.
    pub(super) fn stage_area(&self, size: (i32, i32, Scale)) -> Rect {
        let (scale, body) = (size.2, self.body(size));
        let (left, top) = (frame::margin(scale), frame::body_top(scale));
        Rect::new(left, top, (body.main_w - 2 * left).max(1), (body.main_bottom - top).max(1))
    }

    /// The controls of the pedals: the tracks to choose from, the tanks', the
    /// pedals' and the speaker's.
    pub(super) fn pedal_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        let Some(places) = self.pedal_layout(size) else { return };
        let back = Kind::Button { label: EditorTab::Fx.label().into(), on: false };
        layout.items.push(Item::new(Some(Id::Tab(EditorTab::Fx)), places.back, back).skinned(Skin::Card));
        let tracks = places.tracks.iter().enumerate();
        layout.items.extend(tracks.map(|(t, &rect)| Item::new(Some(Id::MixerName(t)), rect, Kind::Drawn)));
        for (tank, params) in places.tanks.iter().zip(output::return_controls()) {
            layout.items.extend(params.iter().zip(&tank.knobs).map(|(param, &rect)| self.return_item(param, rect).0));
        }
        let Some((t, view)) = self.editor_track().and_then(|t| Some((t, self.track_view(t)?))) else { return };
        let sends = SENDS.into_iter().zip(&places.tanks);
        layout.items.extend(sends.filter_map(|(key, tank)| self.send_item(t, key, tank.send)));
        layout.items.push(Item::new(Some(Id::Jam(JamControl::Track(t))), places.plate, Kind::Drawn));
        let solo = Kind::Button { label: "SOLO".into(), on: self.shown_switch(t).solo };
        let solo = Item::new(Some(Id::MixerToggle(t, Switch::Solo)), places.solo, solo);
        layout.items.push(solo.skinned(Skin::Card));
        for ((i, fx), pedal) in (0..).zip(&FX_DEFS).zip(&places.pedals) {
            let places = [pedal.knobs, pedal.screen, pedal.switch];
            let controls = editors::pedal_controls(&view, &self.editors, (i, fx), places, size.2);
            layout.items.extend(controls.into_iter().map(Item::on_card));
        }
        layout.items.extend(editors::speaker_controls(&view, places.speaker_knobs).map(Item::on_card));
    }

    /// The slider in `rect` of what track `t` sends, the setting `key`.
    fn send_item(&self, t: usize, key: &'static str, rect: Rect) -> Option<Item> {
        let (knob, track) = (TrackKnob::of(key)?, self.track(t)?);
        let moved = self.lfo_now(t, key);
        let value = moved.unwrap_or_else(|| self.shown_track_knob(t, track, knob));
        let (spec, text) = (knob.spec.styled(Style::Slider), Format::Percent.value(value, ""));
        let kind = Kind::Value { spec, value, label: None, text, lfo: moved.is_some() };
        Some(Item::new(Some(Id::MixerKnob(t, key)), rect, kind).skinned(Skin::Card))
    }

    /// The pedals painted, under their controls.
    pub(super) fn draw_pedals(&self, canvas: &mut Canvas, scale: Scale, levels: &[f32]) {
        let size = (canvas.width(), canvas.height(), scale);
        let (Some(layout), Some(pattern)) = (self.pedal_layout(size), self.pattern()) else { return };
        let switches = self.every_switch();
        let heard = Heard { switches: &switches, live_muted: self.followed.muted };
        let sends = |t: usize| self.player(t).map_or([0.0; 2], |player| [player.echo, player.reverb]);
        let player = |(t, name): (usize, _)| Player {
            name,
            is_silent: heard.is_silent(t),
            level: levels.get(t).copied().unwrap_or(0.0),
            sends: sends(t),
        };
        let players: Vec<Player> =
            pattern.tracks.iter().map(|track| track.name.as_str()).enumerate().map(player).collect();
        let edited = self.editor_track();
        let track = edited.and_then(|t| self.track(t));
        let lit = track.map_or([false; editors::FX_COUNT], editors::fx_lit);
        let is_ducked = FX_DEFS.iter().zip(lit).any(|(fx, is_on)| is_on && FxDef::has_control(fx, DUCKER_KEY));
        let ducker = track.filter(|_| is_ducked).map(|track| track.sidechain_source.as_str());
        let ducker = ducker.and_then(|name| pattern.tracks.iter().position(|track| track.name == name));
        pedal_view::draw(canvas, &PedalView { players: &players, edited, lit, ducker }, &layout);
    }
}

#[cfg(test)]
#[path = "session_pedals/tests.rs"]
mod tests;

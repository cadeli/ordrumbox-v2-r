//! The session's side of the pedals (`pedal_view.rs`), the stage's other
//! face: the effects of the track edited, what each track sends to the shared
//! echo and reverb, and the settings of those. Every control is one of the
//! track editor's or of the mixer's, in another place.

use super::Session;
use super::session_panel::PanelLayout;
use super::session_types::Workspace;
use crate::canvas::Canvas;
use crate::control::{Format, Style};
use crate::editors::{self, FX_DEFS, FxDef};
use crate::frame;
use crate::mixer::TrackKnob;
use crate::output;
use crate::panel::{Id, Item, JamControl, Kind, Rect, Skin};
use crate::pedal_view::{self, PedalLayout, PedalView, Player};
use crate::scale::Scale;
use crate::stage_view::SENDS;
use crate::view::Heard;
use ordrumbox_core::Switch;

/// The setting that names the track that ducks this one.
const DUCKER_KEY: &str = "sidechainSource";

impl Session {
    /// The pedals are shown: the stage is, on its other face, its pads folded.
    pub(crate) fn is_pedals_open(&self) -> bool {
        self.is_stage_open() && self.chrome.stage.has_pedals && !self.chrome.stage.has_pads
    }

    /// View > Pedals: the pedals in the place of the stage, or the stage again.
    pub fn toggle_pedals(&mut self) {
        let is_open = self.is_pedals_open();
        self.set_workspace(Workspace::Stage);
        let panels = &mut self.chrome.stage;
        (panels.has_pads, panels.has_pedals) = (false, !is_open);
        // Its button is the stage's.
        panels.learn = None;
        self.chrome.widgets.focus = None;
    }

    /// Where the pedals are in a window of `size`, when they are shown.
    pub(super) fn pedal_layout(&self, size: (i32, i32, Scale)) -> Option<PedalLayout> {
        let pattern = self.pattern().filter(|_| self.is_pedals_open())?;
        Some(PedalLayout::new(self.stage_area(size), pattern.tracks.len(), size.2))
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
        let toggle = Kind::Nav { label: "PEDALS".into(), active: true };
        layout.items.push(Item::new(Some(Id::Jam(JamControl::Pedals)), places.toggle, toggle).on_card());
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
            let controls = editors::pedal_controls(&view, &self.editors, (i, fx), pedal, size.2);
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

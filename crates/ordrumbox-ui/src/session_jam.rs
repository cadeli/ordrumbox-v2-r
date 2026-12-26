//! The session's side of JAM (Ctrl+J, or the stage's MIX | JAM switch): what
//! its strip, its pads and its surface show and do. The pads are the live bar's
//! controls, held the same way (`session_perform_hold.rs`); the surface moves
//! the filter and the echo of the whole mix while it is held, on top of the
//! knobs of a MIDI controller. What its MIDI button does is in
//! `session_jam_learn.rs`.

use ordrumbox_core::pattern_macros::{MACRO_MAX, MACRO_NEUTRAL};
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Macro, Stutter, Switch, Trigger, num};
use ordrumbox_engine::Surface;

use super::Session;
use super::session_chrome::GridHold;
use super::session_draw::pose_at;
use super::session_jam_learn::Learn;
use super::session_panel::PanelLayout;
use super::session_types::{MainEditor, Workspace};
use crate::canvas::Canvas;
use crate::command::Command;
use crate::control::{Spec, Style};
use crate::jam_view::{self, JamLayout, JamView, PADS, PadState, Performer};
use crate::panel::{Id, Item, JamControl, Kind, TriggerLight};
use crate::play_mode::PlayMode;
use crate::scale::Scale;
use crate::ui_input::PointerShape;
use crate::view;

/// The beats a musician plays before the next one takes his place.
const TURN_BEATS: u64 = 16;
/// The sides of the stage's switch, by their value.
pub(super) const MIX: &str = "mix";
pub(super) const JAM: &str = "jam";

/// What JAM keeps between two frames.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Jam {
    /// Its MIDI button is lit: a control clicked is bound, not played.
    pub(super) learn: Option<Learn>,
}

/// The surface held by the mouse: where the knobs left it, for when it is let go.
#[derive(Debug, Clone, Copy)]
pub(super) struct SurfaceHold {
    before: Surface,
}

impl Session {
    /// JAM is shown (the kit editor opens over it).
    pub(crate) fn is_jam_open(&self) -> bool {
        self.main_editor() == MainEditor::Jam
    }

    /// View > Jam: JAM, or back to the stage it is part of. It plays a
    /// pattern: it leaves the song mode.
    pub fn toggle_jam(&mut self) {
        self.chrome.jam = Jam::default();
        if self.workspace == Workspace::Jam {
            return self.set_workspace(Workspace::Stage);
        }
        self.set_workspace(Workspace::Jam);
        if self.is_song_mode() {
            self.set_mode(PlayMode::Pattern);
            self.say("JAM plays a pattern: back to the pattern mode");
        }
    }

    /// The stage's switch on `side`: [`MIX`] or [`JAM`].
    pub(super) fn select_stage_side(&mut self, side: &str) {
        if (side == JAM) != (self.workspace == Workspace::Jam) {
            self.toggle_jam();
        }
    }

    /// Where JAM's parts are in a window of `size`, when it is shown.
    pub(super) fn jam_layout(&self, (width, height, scale): (i32, i32, Scale)) -> Option<JamLayout> {
        let is_open = self.is_jam_open();
        is_open.then(|| JamLayout::new((width, height), scale, self.status.len(), &self.character_heights()))
    }

    /// The controls of JAM under the header: its strip's, in the cards' look, and the places the view paints.
    pub(super) fn jam_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        let Some(jam) = self.jam_layout(size) else { return };
        layout.items.extend(self.jam_strip_items(&jam).into_iter().map(Item::on_card));
        let drawn = |id: Id, rect| Item::new(Some(id), rect, Kind::Drawn);
        layout.items.push(drawn(Id::Command(Command::PerformAuto), jam.bubble));
        let tracks = jam.characters.iter().enumerate();
        layout.items.extend(tracks.map(|(t, &rect)| drawn(Id::Jam(JamControl::Track(t)), rect)));
        let pads = PADS.iter().zip(&jam.pads);
        layout.items.extend(pads.map(|(&trigger, &rect)| drawn(Id::Command(Command::Perform(trigger)), rect)));
        let stutters = Stutter::ALL.iter().zip(&jam.stutters);
        layout.items.extend(stutters.map(|(&stutter, &rect)| drawn(Id::Stutter(stutter), rect)));
        layout.items.push(drawn(Id::Jam(JamControl::Filter), jam.surface.filter));
        layout.items.push(drawn(Id::Jam(JamControl::Echo), jam.surface.echo));
    }

    /// The MIX | JAM switch, in `rect`.
    pub(super) fn stage_switch(&self, rect: crate::panel::Rect) -> Item {
        let selected = usize::from(self.workspace == Workspace::Jam);
        let kind =
            Kind::TwoState { values: [MIX, JAM].map(Into::into), labels: ["MIX", "JAM"].map(Into::into), selected };
        Item::new(Some(Id::Jam(JamControl::Side)), rect, kind)
    }

    /// The strip over the scene: Evolve, the variation and the MIDI button.
    fn jam_strip_items(&self, jam: &JamLayout) -> Vec<Item> {
        let strip = &jam.strip;
        let button =
            |id: Id, rect, label: &str, on: bool| Item::new(Some(id), rect, Kind::Button { label: label.into(), on });
        let mut items = vec![
            self.stage_switch(strip.switch),
            button(Id::AutoAll, strip.evolve, "EVOLVE", self.is_pattern_auto()),
            button(Id::Jam(JamControl::Learn), strip.learn, "MIDI", self.chrome.jam.learn.is_some()),
        ];
        items.extend(self.pattern().map(|pattern| {
            let value = pattern.macros.get(Macro::Variation);
            let spec = Spec::knob(0.0, MACRO_MAX, 1.0, MACRO_NEUTRAL).styled(Style::Slider);
            let kind = Kind::Value { spec, value, label: None, text: num::text(value), lfo: false };
            Item::new(Some(Id::Macro(Macro::Variation)), strip.variation, kind)
        }));
        items
    }

    /// JAM painted, under its controls.
    pub(super) fn draw_jam(&self, canvas: &mut Canvas, scale: Scale, levels: &[f32]) {
        let size = (canvas.width(), canvas.height(), scale);
        let Some(layout) = self.jam_layout(size) else { return };
        let names: Vec<&str> =
            self.pattern().map_or_else(Vec::new, |p| p.tracks.iter().map(|track| track.name.as_str()).collect());
        let tick = self.playback.tick();
        let is_heard = |trigger: Trigger| self.trigger_light(trigger) == TriggerLight::Heard;
        let turn = tick.map_or(0, |tick| tick / (TURN_BEATS * u64::from(TICK)));
        let view = JamView {
            names: &names,
            silent: &self.silent_tracks(),
            levels,
            performer: Performer::of_turn(turn),
            pose: tick.map(pose_at),
            is_auto: self.is_perform_auto(),
            played: self.played_fraction(self.waiting_blink()),
            tick: tick.unwrap_or(0),
            is_confetti: is_heard(Trigger::Fill) || is_heard(Trigger::Drop),
            triggers: PADS.map(|trigger| self.pad_state(trigger)),
            stutters: Stutter::ALL.map(|stutter| PadState {
                light: self.playback.stutter_light(stutter),
                left: 0.0,
                is_automatic: false,
            }),
            surface: self.controls.mix().surface,
            is_surface_held: matches!(self.chrome.grid_hold, Some(GridHold::Surface(_))),
            images: &self.scaled_images,
        };
        jam_view::draw(canvas, &view, &layout);
    }

    /// Whether each track is not to be heard: muted, by itself or by a MIDI
    /// controller, or not among those soloed.
    fn silent_tracks(&self) -> Vec<bool> {
        let switches = self.every_switch();
        let is_solo_on = switches.iter().any(|switch| switch.solo);
        let is_live_muted = |t: usize| t < u64::BITS as usize && self.followed.muted >> t & 1 == 1;
        let is_silent =
            |(t, switch): (usize, &view::MuteSolo)| switch.mute || (is_solo_on && !switch.solo) || is_live_muted(t);
        switches.iter().enumerate().map(is_silent).collect()
    }

    /// How the pad of `trigger` is now.
    fn pad_state(&self, trigger: Trigger) -> PadState {
        PadState {
            light: self.trigger_light(trigger),
            left: self.trigger_left(trigger),
            is_automatic: self.playback.is_trigger_automatic(trigger),
        }
    }

    /// A press at `(x, y)` on what is no control: the surface is held, the
    /// musician plays by himself or no more. Whether it was on one.
    pub fn jam_press(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32)) -> bool {
        let Some(layout) = self.jam_layout(size) else { return false };
        if layout.surface.area.contains(x, y) {
            if self.chrome.jam.learn.is_some() {
                self.say("MIDI: click FILTER or ECHO, over the surface");
                return true;
            }
            self.chrome.grid_hold = Some(GridHold::Surface(SurfaceHold { before: self.controls.mix().surface }));
            self.surface_to(&layout, (x, y));
            return true;
        }
        if layout.performer.contains(x, y) {
            if !self.learn_press(Id::Command(Command::PerformAuto)) {
                self.toggle_perform_auto();
            }
            return true;
        }
        false
    }

    /// The point of the surface under `(x, y)` heard.
    fn surface_to(&mut self, layout: &JamLayout, at: (i32, i32)) {
        let (filter, echo) = layout.surface.value_at(at);
        self.controls.set_surface(Surface { filter, echo });
        self.post_controls();
    }

    /// The mouse moved to `at` with the surface held; whether to redraw.
    pub(super) fn surface_move(&mut self, size: (i32, i32, Scale), at: (i32, i32)) -> bool {
        let Some(layout) = self.jam_layout(size) else { return false };
        self.surface_to(&layout, at);
        true
    }

    /// The surface let go: the mix is back where the knobs left it.
    pub(super) fn surface_release(&mut self, hold: SurfaceHold) {
        self.controls.set_surface(hold.before);
        self.post_controls();
    }

    /// A click on `control`.
    pub(super) fn jam_activate(&mut self, control: JamControl) {
        match control {
            JamControl::Track(t) => self.switch_track(t, Switch::Mute),
            JamControl::Learn => self.toggle_learn(),
            JamControl::Filter | JamControl::Echo => self.say("drag on the surface: the filter across, the echo up"),
            JamControl::Side => self.toggle_jam(),
        }
    }

    /// The pointer's shape over JAM: a hand to drag on the surface and on the characters.
    pub(super) fn jam_pointer_shape(&self, size: (i32, i32, Scale), x: i32, y: i32) -> PointerShape {
        let is_dragged = self.jam_layout(size).is_some_and(|layout| {
            layout.surface.area.contains(x, y) || layout.characters.iter().any(|place| place.contains(x, y))
        });
        if is_dragged { PointerShape::Move } else { PointerShape::Arrow }
    }

    /// What the mouse does on what is no control, under `(x, y)`.
    pub(super) fn jam_hint_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<&'static str> {
        let layout = self.jam_layout(size)?;
        if layout.surface.area.contains(x, y) {
            return Some("SURFACE   drag across: the filter of the whole mix   up: its echo   let go: back to normal");
        }
        layout.performer.contains(x, y).then_some("THE BAND   click: Perform plays the pads by itself, or no more")
    }
}

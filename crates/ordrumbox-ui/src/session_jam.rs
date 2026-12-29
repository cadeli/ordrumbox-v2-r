//! The session's side of JAM (Ctrl+J, or the stage's JAM button), the drawer
//! under the stage: what the pads, the surface and the live part of the
//! stage's strip show and do. The pads are the live bar's controls, held the
//! same way (`session_perform_hold.rs`); the surface moves the filter and the
//! echo of the whole mix while it is held, on top of the knobs of a MIDI
//! controller. What the LEARN button does is in `session_jam_learn.rs`.

use ordrumbox_core::pattern_macros::{MACRO_MAX, MACRO_NEUTRAL};
use ordrumbox_core::{Macro, Stutter, Switch, Trigger, num};
use ordrumbox_engine::Surface;

use super::Session;
use super::session_chrome::GridHold;
use super::session_panel::PanelLayout;
use super::session_types::Workspace;
use crate::canvas::Canvas;
use crate::command::Command;
use crate::control::{Spec, Style};
use crate::jam_view::{self, JamLayout, JamView, PADS, PadState};
use crate::panel::{Id, Item, JamControl, Kind};
use crate::scale::Scale;
use crate::stage_view::{LiveState, LiveStrip};

/// The surface held by the mouse: where the knobs left it, for when it is let go.
#[derive(Debug, Clone, Copy)]
pub(super) struct SurfaceHold {
    before: Surface,
}

impl Session {
    /// JAM is shown: the stage is, over its drawer of pads.
    pub(crate) fn is_jam_open(&self) -> bool {
        self.is_stage_open() && self.chrome.stage.has_pads
    }

    /// View > Jam: the stage over its pads, or the pads folded.
    pub fn toggle_jam(&mut self) {
        let is_open = self.is_jam_open();
        self.set_workspace(Workspace::Stage);
        self.chrome.stage.has_pads = !is_open;
        if !is_open && self.are_moves_off() {
            let way_out = if self.is_song_mode() { "PATT leaves the song mode" } else { "Space stops the song" };
            self.say(format!("the pads play a pattern: {way_out}"));
        }
    }

    /// Where JAM's parts are in a window of `size`, when it is shown.
    pub(super) fn jam_layout(&self, (width, height, scale): (i32, i32, Scale)) -> Option<JamLayout> {
        let is_open = self.is_jam_open();
        is_open.then(|| JamLayout::new((width, height), scale, self.status.len()))
    }

    /// The places the pads and the surface are painted in, and the live part of the stage's `strip`.
    pub(super) fn jam_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale), strip: Option<LiveStrip>) {
        let Some(jam) = self.jam_layout(size) else { return };
        let drawn = |id: Id, rect| Item::new(Some(id), rect, Kind::Drawn);
        // The song plays, not a pattern: nothing to make evolve.
        if let Some(strip) = strip.filter(|_| !self.is_song_mode()) {
            layout.items.extend(self.live_strip_items(strip).into_iter().map(Item::on_card));
            layout.items.push(drawn(Id::Command(Command::PerformAuto), strip.bubble));
        }
        let pads = PADS.iter().zip(&jam.pads);
        layout.items.extend(pads.map(|(&trigger, &rect)| drawn(Id::Command(Command::Perform(trigger)), rect)));
        let stutters = Stutter::ALL.iter().zip(&jam.stutters);
        layout.items.extend(stutters.map(|(&stutter, &rect)| drawn(Id::Stutter(stutter), rect)));
        layout.items.push(drawn(Id::Jam(JamControl::Filter), jam.surface.filter));
        layout.items.push(drawn(Id::Jam(JamControl::Echo), jam.surface.echo));
    }

    /// Evolve and the variation, on the stage's strip.
    fn live_strip_items(&self, strip: LiveStrip) -> Vec<Item> {
        let evolve = Kind::Button { label: "EVOLVE".into(), on: self.is_pattern_auto() };
        let mut items = vec![Item::new(Some(Id::AutoAll), strip.evolve, evolve)];
        items.extend(self.pattern().map(|pattern| {
            let value = pattern.macros.get(Macro::Variation);
            let spec = Spec::knob(0.0, MACRO_MAX, 1.0, MACRO_NEUTRAL).styled(Style::Slider);
            let kind = Kind::Value { spec, value, label: None, text: num::text(value), lfo: false };
            Item::new(Some(Id::Macro(Macro::Variation)), strip.variation, kind)
        }));
        items
    }

    /// The live part of the stage's strip as it is now.
    pub(super) fn live_state(&self) -> LiveState {
        LiveState { played: self.played_fraction(), is_auto: self.is_perform_auto(), is_song: self.is_song_mode() }
    }

    /// JAM painted, under its controls, when it is shown.
    pub(super) fn draw_jam(&self, canvas: &mut Canvas, scale: Scale) {
        let Some(layout) = self.jam_layout((canvas.width(), canvas.height(), scale)) else { return };
        let view = JamView {
            triggers: PADS.map(|trigger| self.pad_state(trigger)),
            stutters: Stutter::ALL.map(|stutter| PadState {
                light: self.playback.stutter_light(stutter),
                left: 0.0,
                is_automatic: false,
            }),
            is_greyed: self.are_moves_off(),
            surface: self.controls.mix().surface,
            is_surface_held: matches!(self.chrome.grid_hold, Some(GridHold::Surface(_))),
        };
        jam_view::draw(canvas, &view, &layout);
    }

    /// How the pad of `trigger` is now.
    fn pad_state(&self, trigger: Trigger) -> PadState {
        PadState {
            light: self.trigger_light(trigger),
            left: self.trigger_left(trigger),
            is_automatic: self.playback.is_trigger_automatic(trigger),
        }
    }

    /// A press at `(x, y)` on the surface holds it. Whether it was on it.
    pub fn surface_press(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32)) -> bool {
        let Some(layout) = self.jam_layout(size).filter(|layout| layout.surface.area.contains(x, y)) else {
            return false;
        };
        if self.chrome.stage.learn.is_some() {
            self.say("LEARN: click FILTER or ECHO, over the surface");
            return true;
        }
        self.chrome.grid_hold = Some(GridHold::Surface(SurfaceHold { before: self.controls.mix().surface }));
        self.surface_to(&layout, (x, y));
        true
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

    /// A click on `control`, of the stage or of JAM.
    pub(super) fn jam_activate(&mut self, control: JamControl) {
        match control {
            JamControl::Track(t) => self.switch_track(t, Switch::Mute),
            JamControl::Learn => self.toggle_learn(),
            JamControl::Filter | JamControl::Echo => self.say("drag on the surface: the filter across, the echo up"),
            JamControl::Pads => self.toggle_jam(),
            JamControl::Pedals => self.toggle_pedals(),
            JamControl::List => self.toggle_stage_list(),
        }
    }

    /// Whether `(x, y)` is on the surface.
    pub(super) fn is_on_surface(&self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        self.jam_layout(size).is_some_and(|layout| layout.surface.area.contains(x, y))
    }
}

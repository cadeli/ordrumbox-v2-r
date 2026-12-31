//! The session's side of the mixer (F12): which track strips it shows, its
//! controls (built at every frame from the pattern, the master bus and the
//! returns, the LEDs of the tracks' effects among them), what they do, and
//! the meters and the spectrum it draws.

use super::Session;
use super::session_automation_live::MixerMove;
use super::session_panel::PanelLayout;
use super::session_types::{MainEditor, Workspace};
use crate::canvas::{Canvas, fit, text_width};
use crate::control::{Format, Spec};
use crate::mixer::{self, MasterView, MixerLayout, MixerView, TRACK_KNOBS, TrackKnob};
use crate::output::{self, Param, STAGES};
use crate::panel::{EditorTab, Id, Item, Kind, Skin, Step};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::track_switches::MuteSolo;
use crate::view::Spot;
use crate::{editors, frame, master, meter, returns, theme};
use ordrumbox_core::Switch;
use ordrumbox_core::automation::{is_on, switch_value};
use ordrumbox_core::json::Value;
use ordrumbox_core::{AutomationTarget, Track, num};
use ordrumbox_dsp::MasterSettings;
use ordrumbox_engine::strip_settings::delay_beats_used;
use ordrumbox_logic::UndoStep;
use std::time::Duration;

/// A track's fader: its volume.
const TRACK_FADER: Spec = Spec::fader(0.0, 1.0, 0.01, 1.0).percent();

/// The mixer's state: the first track strip shown, its scroll bar held or
/// not; the master's meter. Its spectrum is the header's analysis
/// (`Session::update_scope`).
#[derive(Debug, Default)]
pub(super) struct Mixer {
    first: usize,
    bar_held: bool,
    level: f32,
}

impl Mixer {
    /// The master's meter after a frame, `elapsed` after the last, whose
    /// samples peaked at `peak`.
    pub(super) fn hear(&mut self, peak: f32, elapsed: Duration) {
        self.level = meter::fall(self.level, peak, elapsed);
    }
}

impl Session {
    /// The mixer is shown (the kit editor opens over it).
    pub fn mixer_open(&self) -> bool {
        self.main_editor() == MainEditor::Mixer
    }

    /// F12, View > Mixer: the mixer in the place of the grid, or back.
    pub fn toggle_mixer(&mut self) {
        let open = self.workspace == Workspace::Mixer;
        self.set_workspace(if open { Workspace::Grid } else { Workspace::Mixer });
    }

    /// The mixer in the main editor's region of a window of `size`.
    pub(super) fn mixer_layout(&self, size: (i32, i32, Scale)) -> MixerLayout {
        let scale = size.2;
        let body = self.body(size);
        let (left, top) = (frame::margin(scale), frame::body_top(scale));
        let area = Rect::new(left, top, (body.main_w - 2 * left).max(1), (body.main_bottom - top).max(1));
        let track_count = self.pattern().map_or(0, |p| p.tracks.len());
        MixerLayout::new(area, track_count, self.mixer.first, scale)
    }

    /// The mixer's controls: every strip's (its scroll bar is drawn by `mixer.rs`).
    pub(super) fn mixer_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        let mixer = self.mixer_layout(size);
        let scale = size.2;
        self.track_strip_items(&mixer, scale, &mut layout.items);
        self.return_items(&mixer, scale, &mut layout.items);
        master_items(&self.output_panel.master(), &mixer, scale, &mut layout.items);
    }

    fn track_strip_items(&self, mixer: &MixerLayout, scale: Scale, items: &mut Vec<Item>) {
        let Some(pattern) = self.pattern() else { return };
        for strip in &mixer.tracks {
            let Some(track) = pattern.tracks.get(strip.track) else { continue };
            let t = strip.track;
            let name = Kind::Text { text: fit(&track.name, strip.name.w, scale), color: theme::text() };
            items.push(Item::new(Some(Id::MixerName(t)), strip.name, name));
            for (knob_of, &rect) in TRACK_KNOBS.iter().zip(&strip.knobs) {
                let (key, label, spec) = (knob_of.key, knob_of.label, knob_of.spec);
                let moved = self.lfo_now(t, key);
                let value = moved.unwrap_or_else(|| self.shown_track_knob(t, track, knob_of));
                let kind = Kind::labelled_value(spec, value, label, knob_of.format.value(value, ""), moved.is_some());
                items.push(Item::new(Some(Id::MixerKnob(t, key)), rect, kind).skinned(Skin::Card));
            }
            let MuteSolo { mute, solo } = self.shown_switch(t);
            for (switch, label, on, rect) in
                [(Switch::Mute, "M", mute, strip.mute), (Switch::Solo, "S", solo, strip.solo)]
            {
                let kind = Kind::Button { label: label.into(), on };
                items.push(Item::new(Some(Id::MixerToggle(t, switch)), rect, kind).skinned(Skin::Card));
            }
            for ((fx, &rect), on) in (0..).zip(&strip.fx).zip(editors::fx_lit(track)) {
                items.push(Item::new(Some(Id::MixerFx(t, fx)), rect, Kind::Led { on }).skinned(Skin::Card));
            }
            let (value, lfo) = self.shown_track_volume(t, track.volume, TRACK_FADER);
            let text = Format::Percent.value(value, "");
            let kind = Kind::Value { spec: TRACK_FADER, value, label: None, text: text.clone(), lfo };
            fader(items, Item::new(Some(Id::TrackVolume(t)), strip.fader, kind), &text, scale);
        }
    }

    /// What `knob` of `track`, the pattern's track `t`, shows: its value, or
    /// what its lane sets while the song plays.
    pub(super) fn shown_track_knob(&self, t: usize, track: &Track, knob: &TrackKnob) -> f64 {
        let lane = AutomationTarget::from_track_key(knob.key).and_then(|target| self.automated_now(t, target));
        lane.unwrap_or_else(|| (knob.value)(track))
    }

    fn return_items(&self, mixer: &MixerLayout, scale: Scale, items: &mut Vec<Item>) {
        for ((strip, params), name) in mixer.returns.iter().zip(output::return_controls()).zip(["ECHO", "REVERB"]) {
            items.push(Item::text(strip.name.x, strip.name.y, name, theme::on_ground(theme::ACCENT), scale));
            let Some((level, knobs)) = params.split_last() else { continue };
            for (param, &rect) in knobs.iter().zip(&strip.knobs) {
                items.push(self.return_item(param, rect).0);
            }
            let (item, text) = self.return_item(level, strip.fader);
            fader(items, item, &text, scale);
        }
    }

    /// The control of a return's `param` in `rect`, and the value it shows.
    pub(super) fn return_item(&self, param: &Param, rect: Rect) -> (Item, String) {
        let value = returns::SECTION.get(&self.output_panel.returns(), param.key);
        let text = self.return_text(param, value);
        let kind = knob(param.spec, value, param.label, text.clone());
        (Item::new(Some(Id::Returns(param.key)), rect, kind).skinned(Skin::Card), text)
    }

    /// What a return's knob shows: its value, and for the echo's time the
    /// beats played when the tempo halves them to fit the echo.
    fn return_text(&self, param: &Param, value: f64) -> String {
        let text = param.format.value(value, param.unit);
        if param.key != "echoBeats" {
            return text;
        }
        let used = delay_beats_used(value, self.tempo());
        if used == value { text } else { format!("{} used", num::text(used)) }
    }

    /// A mixer's button or name clicked.
    pub(super) fn mixer_activate(&mut self, id: Id) {
        match id {
            Id::MixerName(t) => {
                self.click(Spot::Name(t));
                self.open_roll_on_second_press(t);
            }
            Id::MixerToggle(t, switch) => self.switch_track(t, switch),
            Id::MixerFx(t, _) => {
                self.click(Spot::Name(t));
                self.editors.tab = EditorTab::Fx;
            }
            Id::Master(key) if output::stage(key).is_some() => {
                let is_set = is_on(master::SECTION.get(&self.output_panel.master(), key));
                self.set_master_value(key, switch_value(!is_set));
            }
            _ => {}
        }
    }

    /// A control of track `t` that a lane can set (its fader, its pan, the
    /// track editor's volume, pan, cutoff and Q) at `value`, in the
    /// control's unit: written to its lane while the song plays and records
    /// automation, else set on the track (its lane taken back).
    pub(super) fn set_track_control(&mut self, t: usize, target: AutomationTarget, value: f64) {
        let moved = self.automate_from_mixer(t, target, value);
        if moved.is_handled() {
            return;
        }
        let description = format!("{} on {}", target.label(), self.track_name(t));
        self.update_track(t, &[(target.track_key(), Value::Number(value))], &description, UndoStep::Joined);
        if moved == MixerMove::TakenBack {
            self.say_taken_back(t, target);
        }
    }

    /// An equalizer gain, a send or the pan of track `t` at `value`.
    pub(super) fn set_mixer_knob(&mut self, t: usize, key: &'static str, value: f64) {
        if let Some(target) = AutomationTarget::from_track_key(key) {
            return self.set_track_control(t, target, value);
        }
        let label = TrackKnob::of(key).map_or(key, |knob| knob.label);
        let description = format!("{label} on {}", self.track_name(t));
        self.update_track(t, &[(key, Value::Number(value))], &description, UndoStep::Joined);
    }

    /// The track strips one further on or back, held at the ends.
    fn scroll_mixer(&mut self, size: (i32, i32, Scale), step: Step) {
        let count = self.pattern().map_or(0, |p| p.tracks.len());
        let fits = self.mixer_layout(size).fits;
        let last_first = count.saturating_sub(fits);
        let first = self.mixer.first.min(last_first);
        self.mixer.first = match step {
            Step::Next => (first + 1).min(last_first),
            Step::Previous => first.saturating_sub(1),
        };
    }

    /// A press on the track strips' scroll bar, when there is one: the thumb
    /// goes to `x`, and follows the mouse until it is released; whether it
    /// was the bar's.
    pub fn mixer_bar_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let mixer = self.mixer_layout(size);
        if !self.mixer_open() || !mixer.scrolls() || !mixer.scroll_bar.contains(x, y) {
            return false;
        }
        self.mixer.bar_held = true;
        self.mixer_bar_to(size, x);
        true
    }

    /// The held scroll bar moved to `x`; whether to redraw.
    pub(super) fn mixer_bar_to(&mut self, size: (i32, i32, Scale), x: i32) -> bool {
        let first = self.mixer_layout(size).first_at(x);
        let changed = first != self.mixer.first;
        self.mixer.first = first;
        changed
    }

    /// The track strips' scroll bar is held by the mouse.
    pub(super) const fn is_mixer_bar_held(&self) -> bool {
        self.mixer.bar_held
    }

    /// The mouse let go of the track strips' scroll bar.
    pub(super) const fn release_mixer_bar(&mut self) {
        self.mixer.bar_held = false;
    }

    /// The track editor edits the track `delta` further on, heard; that track.
    pub fn select_neighbour(&mut self, delta: isize) -> Option<usize> {
        let last = self.pattern()?.tracks.len().checked_sub(1)?;
        let t = self.editor_track().map_or(0, |t| t.saturating_add_signed(delta).min(last));
        self.click(Spot::Name(t));
        Some(t)
    }

    /// Left, Right in the mixer: the track editor edits the track before or
    /// after, its strip scrolled into sight.
    pub fn mixer_select(&mut self, size: (i32, i32, Scale), delta: isize) {
        let Some(t) = self.select_neighbour(delta) else { return };
        let fits = self.mixer_layout(size).fits;
        self.mixer.first = self.mixer.first.clamp((t + 1).saturating_sub(fits), t);
    }

    /// The wheel over the mixer, off its controls: the track strips scroll; whether it was the mixer's.
    pub(super) fn mixer_wheel(&mut self, size: (i32, i32, Scale), x: i32, y: i32, lines: isize) -> bool {
        if !self.mixer_open() {
            return false;
        }
        let mixer = self.mixer_layout(size);
        let over = mixer.tracks.iter().any(|t| t.back.contains(x, y));
        if over {
            for _ in 0..lines.unsigned_abs() {
                self.scroll_mixer(size, if lines < 0 { Step::Next } else { Step::Previous });
            }
        }
        over
    }

    /// The mixer's strips, meters and spectrum, under its controls.
    pub(super) fn draw_mixer(&self, canvas: &mut Canvas, scale: Scale, levels: &[f32]) {
        if !self.mixer_open() {
            return;
        }
        let size = (canvas.width(), canvas.height(), scale);
        let layout = self.mixer_layout(size);
        let master = MasterView {
            settings: self.output_panel.master(),
            level: self.mixer.level,
            spectrum: self.spectrum.bins(),
        };
        let tracks = self.pattern().map_or(&[][..], |p| p.tracks.as_slice());
        let colors: Vec<_> = tracks.iter().map(|t| theme::TrackColor::of(&t.name).color()).collect();
        let view = MixerView { colors: &colors, levels, edited: self.editor_track(), master };
        let (body, top) = (self.body(size), frame::body_top(scale));
        let metal = Rect::new(0, top, body.main_w, body.panels_bottom - top);
        mixer::draw(canvas, &view, &layout, metal);
    }
}

/// A tall knob of the mixer: its label and value under it.
fn knob(spec: Spec, value: f64, label: &str, text: String) -> Kind {
    Kind::labelled_value(spec, value, label, text, false)
}

/// A fader on its card, and `text`, its value, on the line under it.
fn fader(items: &mut Vec<Item>, item: Item, text: &str, scale: Scale) {
    let line = mixer::value_line(item.rect, scale);
    let text = fit(text, line.w, scale);
    let x = line.x + (line.w - text_width(&text, scale)) / 2;
    items.push(item.skinned(Skin::Card));
    items.push(Item::text(x, line.y + scale.px(), text, theme::text(), scale));
}

/// The master strip's items, its knobs set as `settings`.
fn master_items(settings: &MasterSettings, mixer: &MixerLayout, scale: Scale, items: &mut Vec<Item>) {
    let strip = &mixer.master;
    items.push(Item::text(strip.name.x, strip.name.y, "MASTER", theme::on_ground(theme::ACCENT), scale));
    let item = |param: &Param, label: &str, rect: Rect| {
        let value = master::SECTION.get(settings, param.key);
        let text = param.format.value(value, param.unit);
        let kind = knob(param.spec, value, label, text.clone());
        (Item::new(Some(Id::Master(param.key)), rect, kind).skinned(Skin::Card), text)
    };
    for (stage, place) in STAGES.iter().zip(&strip.stages) {
        let is_on = stage.is_on(settings);
        items.push(Item::new(Some(Id::Master(stage.switch)), place.power, Kind::Led { on: is_on }).skinned(Skin::Card));
        let color = if is_on { theme::text() } else { theme::muted() };
        items.push(Item::text(place.name.x, place.name.y, stage.title, color, scale).skinned(Skin::Card));
        items.extend(
            stage.params.iter().zip(&place.knobs).map(|(param, &rect)| item(param, stage.label(param), rect).0),
        );
    }
    // Alone on its card, away from the master's: it says whose volume it is.
    let (volume, text) = item(&output::VOLUME, "Master", strip.fader);
    fader(items, volume, &text, scale);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editors::FX_COUNT;
    use crate::panel;
    use crate::play_mode::PlayMode;
    use crate::test_support::{SIZE, click};
    use ordrumbox_core::Library;

    /// A session on a pattern of `count` tracks, the mixer shown.
    fn mixer_session(count: usize) -> Session {
        let tracks: Vec<String> = (0..count).map(|i| format!(r#"{{"name":"T{i}","notes":[{{}}]}}"#)).collect();
        let json = format!(r#"{{"patterns":[{{"name":"p","beatCount":4,"tracks":[{}]}}]}}"#, tracks.join(","));
        let (library, _) = Library::parse(&json).unwrap();
        let mut s = Session::for_tests(library);
        s.set_size(SIZE);
        s.toggle_mixer();
        assert!(s.mixer_open());
        s
    }

    #[test]
    fn every_control_of_the_mixer_has_a_tooltip() {
        let s = mixer_session(3);
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        let ids = items.iter().filter_map(|item| item.id);
        let mixer =
            ids.filter(|id| matches!(id, Id::Master(_) | Id::Returns(_) | Id::MixerKnob(..) | Id::MixerToggle(..)));
        let missing: Vec<Id> = mixer.filter(|&id| crate::control_help::help(id).is_none()).collect();
        assert!(missing.is_empty(), "no tooltip for {missing:?}");
        assert!(items.iter().any(|item| item.id == Some(Id::Returns("reverbSpring"))));
    }

    fn rect_of(s: &Session, id: Id) -> Rect {
        panel::find(&s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items, id).map(|i| i.rect).unwrap()
    }

    /// The wheel `lines` notches on control `id`.
    fn wheel_on(s: &mut Session, id: Id, lines: isize) {
        let r = rect_of(s, id);
        assert!(s.wheel(SIZE, r.x + r.w / 2, r.y + 10, lines, false, false));
    }

    #[test]
    fn a_track_strip_sets_its_sends_pan_volume_mute_and_solo() {
        let mut s = mixer_session(3);
        wheel_on(&mut s, Id::MixerKnob(1, "echoSend"), 10);
        wheel_on(&mut s, Id::MixerKnob(1, "reverbSend"), 5);
        wheel_on(&mut s, Id::MixerKnob(1, "pan"), -20);
        let track = s.track(1).unwrap();
        assert!((track.echo_send - 0.1).abs() < 1e-9, "{}", track.echo_send);
        assert!((track.reverb_send - 0.05).abs() < 1e-9);
        assert!((track.pan + 0.2).abs() < 1e-9);
        assert_eq!(s.editor.history().next_undo(), Some("Pan on T1"));
        // The fader: pressed at the top of its groove, the volume at its top.
        let fader = rect_of(&s, Id::TrackVolume(2));
        let (top, _) = panel::fader_bar(fader, SIZE.2);
        s.set_value(Id::TrackVolume(2), 0.3);
        click(&mut s, fader.x + fader.w / 2, top);
        s.mouse_up();
        assert_eq!(s.track(2).unwrap().volume, 1.0);
        let mute = rect_of(&s, Id::MixerToggle(0, Switch::Mute));
        click(&mut s, mute.x + 2, mute.y + 2);
        let solo = rect_of(&s, Id::MixerToggle(2, Switch::Solo));
        click(&mut s, solo.x + 2, solo.y + 2);
        assert!(s.track(0).unwrap().mute && s.track(2).unwrap().solo);
        // A name: the track editor edits that track.
        let name = rect_of(&s, Id::MixerName(2));
        click(&mut s, name.x + 2, name.y + 2);
        assert_eq!(s.editor_track(), Some(2));
    }

    #[test]
    fn the_equalizer_s_knobs_light_its_led_which_switches_it_and_keeps_its_gains() {
        let mut s = mixer_session(2);
        let eq = editors::FX_DEFS
            .iter()
            .position(|fx| fx.switch == editors::FxSwitch::Flag)
            .and_then(|i| u8::try_from(i).ok())
            .unwrap();
        let lit = |s: &Session| editors::fx_lit(s.track(1).unwrap())[usize::from(eq)];
        s.click(Spot::Name(1));
        s.editors.tab = EditorTab::Fx;
        s.activate(Id::FxPower(eq));
        assert!(s.message.contains("flat") && !lit(&s), "nothing to switch: {}", s.message);
        let places = |s: &Session| (rect_of(s, Id::MixerKnob(1, "echoSend")), rect_of(s, Id::TrackVolume(1)));
        let before = places(&s);
        wheel_on(&mut s, Id::MixerKnob(1, "eqHighDb"), 6);
        assert_eq!(s.track(1).unwrap().eq_high_db, 3.0);
        assert_eq!(s.editor.history().next_undo(), Some("EQ High on T1"));
        assert!(lit(&s));
        s.activate(Id::FxPower(eq));
        assert!(!lit(&s) && s.track(1).unwrap().eq_high_db == 3.0, "off, its gain kept");
        // A control of an effect that is off switches it on.
        s.set_mixer_knob(1, "eqLowDb", -2.0);
        assert!(lit(&s) && s.track(1).unwrap().eq_on);
        assert_eq!(before, places(&s), "nothing moves");
    }

    #[test]
    fn a_strip_lights_the_led_of_each_effect_on_and_a_click_opens_the_fx_tab() {
        let mut s = mixer_session(3);
        let lit = |s: &Session, fx: u8| {
            let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
            panel::find(&items, Id::MixerFx(1, fx)).map(|item| item.kind.clone())
        };
        let index = |key: &str| editors::FX_DEFS.iter().position(|fx| fx.key == key).and_then(|i| u8::try_from(i).ok());
        let (comp, filter) = (index("compMix").unwrap(), index("filterType").unwrap());
        let before: Vec<Rect> = (0..FX_COUNT as u8).map(|fx| rect_of(&s, Id::MixerFx(1, fx))).collect();
        assert_eq!(lit(&s, comp), Some(Kind::Led { on: false }));
        let effects = [("compMix", Value::Number(0.5)), ("filterType", Value::String("highpass".into()))];
        s.update_track(1, &effects, "Effects", UndoStep::Own);
        assert_eq!(lit(&s, comp), Some(Kind::Led { on: true }));
        assert_eq!(lit(&s, filter), Some(Kind::Led { on: true }));
        assert_eq!(
            (0..FX_COUNT as u8).map(|fx| rect_of(&s, Id::MixerFx(1, fx))).collect::<Vec<_>>(),
            before,
            "nothing moves"
        );
        // A click on an LED: the track editor edits that track, on its FX tab.
        s.editors.tab = EditorTab::Loop;
        let led = rect_of(&s, Id::MixerFx(2, 0));
        click(&mut s, led.x + led.w / 2, led.y + led.h / 2);
        assert_eq!((s.editor_track(), s.editors.tab), (Some(2), EditorTab::Fx));
    }

    #[test]
    fn in_the_song_mode_a_strip_sets_its_instrument_in_every_pattern_of_the_song() {
        let pattern = |id: &str| format!(r#"{{"id":"{id}","name":"{id}","beatCount":4,"tracks":[{{"name":"KICK"}}]}}"#);
        let clips = r#"[{"patternId":"a","startMeasure":0},{"patternId":"b","startMeasure":1}]"#;
        let json = format!(
            r#"{{"patterns":[{},{}],"songs":[{{"id":"s","name":"s","clips":{clips}}}]}}"#,
            pattern("a"),
            pattern("b")
        );
        let (library, _) = Library::parse(&json).unwrap();
        let mut s = Session::for_tests(library);
        s.set_size(SIZE);
        let kick_b = |s: &Session| s.editor.library().patterns[1].tracks[0].clone();
        s.switch_track(0, Switch::Solo);
        assert!(!kick_b(&s).solo, "the pattern mode: a track is its own");
        s.show_mode(PlayMode::Song);
        s.switch_track(0, Switch::Mute);
        s.set_mixer_knob(0, "pan", 0.4);
        assert!(kick_b(&s).mute && (kick_b(&s).pan - 0.4).abs() < 1e-9, "{:?}", kick_b(&s));
    }

    #[test]
    fn every_fader_has_the_same_height() {
        let s = mixer_session(3);
        // The header's master is a knob: the mixer's faders are the tracks'
        // volumes, the two returns and the master.
        let heights: Vec<i32> = s
            .panel_layout(SIZE.0, SIZE.1, SIZE.2)
            .items
            .iter()
            .filter(|item| matches!(&item.kind, Kind::Value { spec, .. } if spec.style == crate::control::Style::Fader))
            .map(|item| item.rect.h)
            .collect();
        assert!(!heights.is_empty(), "the mixer's faders are found");
        assert!(heights.iter().all(|&h| h == heights[0]), "one height for every fader: {heights:?}");
    }

    #[test]
    fn the_returns_and_the_master_are_set_and_saved() {
        let mut s = mixer_session(1);
        wheel_on(&mut s, Id::Returns("echoFeedback"), -10);
        assert!((s.output_panel.returns().echo_feedback - 0.45).abs() < 1e-6);
        wheel_on(&mut s, Id::Master("volume"), -10);
        assert!((s.output_panel.master().master - 0.9).abs() < 1e-6);
        assert!(s.saving.output.is_pending());
        // Each stage goes off and on again by itself, and nothing moves.
        let places = |s: &Session| -> Vec<Rect> {
            s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items.iter().filter(|i| i.id.is_some()).map(|i| i.rect).collect()
        };
        let before = places(&s);
        for stage in &STAGES {
            let states = |s: &Session| STAGES.map(|other| other.is_on(&s.output_panel.master()));
            let (x, y) = rect_of(&s, Id::Master(stage.switch)).center();
            click(&mut s, x, y);
            assert_eq!(states(&s), STAGES.map(|other| other != *stage), "{} alone off", stage.title);
            assert_eq!(s.message, format!("master: {} off", stage.title.to_lowercase()));
            click(&mut s, x, y);
            assert_eq!(states(&s), [true; STAGES.len()], "{} back on", stage.title);
        }
        assert_eq!(places(&s), before);
        // The levels are faders.
        let level = panel::find(&s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items, Id::Returns("reverbLevel")).cloned();
        assert!(
            matches!(level.map(|i| i.kind), Some(Kind::Value { spec, .. }) if spec.style == crate::control::Style::Fader)
        );
    }

    #[test]
    fn the_track_strips_scroll_and_the_rest_stays_put() {
        let mut s = mixer_session(20);
        let fits = s.mixer_layout(SIZE).fits;
        assert!(fits < 20);
        let master = rect_of(&s, Id::Master("volume"));
        let first = rect_of(&s, Id::MixerName(0));
        // The scroll bar: its thumb dragged to the end and back, a press off it jumps there.
        let layout = s.mixer_layout(SIZE);
        let (bar, (start, len)) = (layout.scroll_bar, layout.thumb());
        assert!(layout.scrolls());
        assert!(s.mixer_bar_press(SIZE, start + len / 2, bar.y + 2));
        assert_eq!(s.pointer_shape(SIZE, 0, 0), crate::ui_input::PointerShape::Grabbing);
        assert!(s.mouse_move(SIZE, bar.right() + 50, bar.y, false));
        assert_eq!(s.mixer_layout(SIZE).tracks.last().map(|t| t.track), Some(19));
        s.mouse_move(SIZE, bar.x - 50, bar.y, false);
        s.mouse_up();
        assert!(!s.is_mixer_bar_held());
        assert_eq!(rect_of(&s, Id::MixerName(0)), first);
        assert_eq!(s.pointer_shape(SIZE, start + len / 2, bar.y + 2), crate::ui_input::PointerShape::Grab);
        assert!(s.mixer_bar_press(SIZE, bar.right() - 1, bar.y + 2));
        s.mouse_up();
        assert_eq!(s.mixer_layout(SIZE).tracks.last().map(|t| t.track), Some(19));
        // Not past the bar, nor with every strip shown.
        assert!(!s.mixer_bar_press(SIZE, bar.x + 2, bar.y - 4));
        s.mixer.first = 0;
        // The wheel on a strip's background scrolls on, held at the end.
        let strip = s.mixer_layout(SIZE).tracks[0].back;
        assert!(s.wheel(SIZE, strip.x + 2, strip.bottom() - 2, -100, false, false));
        assert_eq!(rect_of(&s, Id::MixerName(19)).x, s.mixer_layout(SIZE).tracks[fits - 1].back.x + 4);
        assert_eq!(rect_of(&s, Id::Master("volume")), master);
        // Left goes back to the first track, its strip scrolled into sight.
        s.mixer_select(SIZE, -30);
        assert_eq!(s.editor_track(), Some(0));
        assert_eq!(rect_of(&s, Id::MixerName(0)), first);
        s.mixer_select(SIZE, fits as isize + 2);
        assert!(s.mixer_layout(SIZE).tracks.iter().any(|t| t.track == fits + 2));
    }

    #[test]
    fn nothing_moves_when_a_track_is_muted_selected_or_moved_by_a_host() {
        let mut s = mixer_session(4);
        let rects = |s: &Session| -> Vec<Rect> {
            s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items.iter().filter(|i| i.id.is_some()).map(|i| i.rect).collect()
        };
        let before = rects(&s);
        s.toggle_row(1, "mute");
        s.click(Spot::Name(3));
        s.set_value(Id::MixerKnob(0, "pan"), 1.0);
        assert_eq!(rects(&s), before);
    }

    #[test]
    fn the_echo_time_shows_the_beats_used_when_the_tempo_halves_them() {
        let time = &output::RETURNS[0];
        let s = Session::for_tests(Library::default());
        assert_eq!(s.return_text(time, 0.75), "0.75 beat");
        let slow = Session::for_tests(Library { bpm: 60.0, ..Library::default() });
        assert_eq!(slow.return_text(time, 4.0), "2 used");
    }

    #[test]
    fn escape_and_f12_go_back_to_the_grid() {
        let mut s = mixer_session(1);
        s.run(crate::command::Command::Mixer);
        assert_eq!(s.workspace, Workspace::Grid);
        s.show_view(crate::panel::ViewButton::Mixer);
        assert!(s.mixer_open());
    }
}

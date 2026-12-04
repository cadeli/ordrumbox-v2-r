//! The generators: a pattern or a track made in a style, the style's macros,
//! the tracks and patterns in auto mode, and the random track.

use super::Session;
use super::session_labels::style_label;
use crate::panel::Id;
use crate::track_state::TrackState;
use ordrumbox_core::json::Value;
use ordrumbox_core::{Styles, Track};
use ordrumbox_logic::generate;
use ordrumbox_logic::generate::MelodicKind;

/// What an action on the focused track says when there is none.
const NO_TRACK: &str = "select a track first";

impl Session {
    // ─── Generation ──────────────────────────────────────────────────────────

    /// The styles the generation follows now: `styles.json` with what the
    /// library's tags teach.
    fn generation_styles(&mut self) -> Styles {
        self.generators.learn(&self.editor).clone()
    }

    /// The header's style list: style `name` (empty: a drawn one) for the
    /// patterns to come, and the current pattern made again in it.
    pub fn choose_style(&mut self, name: &str) {
        self.generators.style = Some(name.to_owned()).filter(|n| !n.is_empty());
        let style = self.generators.style.clone().or_else(|| {
            let styles = self.generation_styles();
            styles.drawn_name(&mut self.generators.rng).map(str::to_owned)
        });
        self.regenerate_pattern_in(style.as_deref());
    }

    /// B, ♫: the pattern made again in its style (or the chosen one when it
    /// has none); no pattern: a new one.
    pub fn regenerate_pattern(&mut self) {
        let has_style =
            self.pattern().is_some_and(|p| p.extra.get(generate::STYLE_KEY).is_some_and(|g| g.as_str().is_some()));
        let style = if has_style { None } else { self.generators.style.clone() };
        self.regenerate_pattern_in(style.as_deref());
    }

    fn regenerate_pattern_in(&mut self, style: Option<&str>) {
        if self.pattern().is_none() {
            return self.generate_pattern();
        }
        let styles = self.generation_styles();
        let rng = &mut self.generators.rng;
        let p = self.pattern_index;
        if self.editor.regenerate_pattern(p, &self.generators.scales, &styles, style, rng) {
            self.clamp_selection();
            self.edited();
        }
        self.message = format!("generated in {}", self.pattern_style_label(&styles));
    }

    /// The pattern's style as the messages name it.
    fn pattern_style_label(&self, styles: &Styles) -> String {
        let style = self.pattern().and_then(|p| p.extra.get(generate::STYLE_KEY)?.as_str()).unwrap_or_default();
        styles.get(style).map_or_else(|| style.to_owned(), style_label)
    }

    /// A header macro (`composeEnergy`…) of the pattern set to `value`.
    pub fn set_macro(&mut self, key: &'static str, value: f64) {
        let styles = self.generation_styles();
        let rng = &mut self.generators.rng;
        let sources = (&self.generators.scales, &styles);
        if self.editor.set_pattern_macro(self.pattern_index, key, value, sources, rng) {
            self.edited();
        }
    }

    /// The scale or key spin set to `value`: the pattern's generated lines
    /// made again in it.
    pub(super) fn set_harmony(&mut self, id: Id, value: &str) {
        let styles = self.generation_styles();
        let rng = &mut self.generators.rng;
        let sources = (&self.generators.scales, &styles);
        let p = self.pattern_index;
        let changed = match id {
            Id::PatternKey => match value.parse::<i32>() {
                Ok(offset) => self.editor.set_pattern_key(p, offset, sources, rng),
                Err(e) => {
                    self.message = format!("key {value}: {e}");
                    return;
                }
            },
            _ => self.editor.set_pattern_scale(p, value, sources, rng),
        };
        if changed {
            self.clamp_selection();
            self.edited();
        }
    }

    /// Whether the pattern's unlocked tracks play in auto mode (EVOLVE lit).
    pub fn pattern_auto(&self) -> bool {
        self.pattern().is_some_and(|p| p.tracks.iter().any(|t| !t.compose_lock && generate::is_auto_on(t)))
    }

    /// EVOLVE: every unlocked track in auto mode, or all out of it.
    pub fn toggle_pattern_auto(&mut self) {
        let Some(on) = self.editor.toggle_pattern_auto(self.pattern_index) else { return };
        self.edited();
        self.message =
            if on { "evolve: the tracks in auto get new lines as they play".into() } else { "evolve off".into() };
    }

    /// The focused track locked or unlocked: nothing changes a locked one
    /// (generation, Evolve, Perform), so locking takes it out of auto mode.
    pub fn toggle_lock(&mut self) {
        let track = self.editor_track();
        self.toggle_track_state(track, TrackState::Locked);
    }

    /// Auto mode of the focused track (Evolve writes it a new line every
    /// loop), which unlocks it.
    pub fn toggle_auto(&mut self) {
        let track = self.focus_track();
        self.toggle_track_state(track, TrackState::Auto);
    }

    /// Track `track` in `state`, or back to manual when it is in it already:
    /// Auto and Lock exclude each other. Says so when no track is selected.
    pub(super) fn toggle_track_state(&mut self, track: Option<usize>, state: TrackState) {
        let Some((t, current)) = track.and_then(|t| Some((t, TrackState::of(self.track(t)?)))) else {
            self.message = NO_TRACK.into();
            return;
        };
        let next = state.toggled_from(current);
        let flags = next.flags().map(|(key, on)| (key, Value::Bool(on)));
        let name = self.track(t).map(|tr| tr.name.clone()).unwrap_or_default();
        if self.editor.update_track(self.pattern_index, t, &flags, Some(&format!("{} on {name}", next.label())), false)
        {
            self.edited();
        }
    }

    /// A switch of the track editor on track `t`: Auto and Lock through the
    /// track's state, which they share, any other flag flipped (`desc`: its undo step).
    pub(super) fn toggle_track_switch(&mut self, (t, track): (usize, &Track), key: &'static str, desc: &str) {
        match key {
            "autoMode" => self.toggle_track_state(Some(t), TrackState::Auto),
            "composeLock" => self.toggle_track_state(Some(t), TrackState::Locked),
            _ => {
                let on = track.field(key).and_then(|v| v.as_bool()).unwrap_or(false);
                self.update_track(t, &[(key, Value::Bool(!on))], desc, false);
            }
        }
    }

    /// Shift+B: a new pattern, generated (style, tracks and lines).
    pub fn generate_pattern(&mut self) {
        let styles = self.generation_styles();
        let rng = &mut self.generators.rng;
        let style = self.generators.style.as_deref();
        self.pattern_index = self.editor.generate_pattern(&self.generators.scales, &styles, style, rng);
        self.deselect();
        self.edited();
        self.chrome.beat_window.rewind();
        if let Some(pattern) = self.pattern() {
            self.message = format!("generated {} ({})", pattern.display_name(), self.pattern_style_label(&styles));
        }
    }

    /// DRUMS, BASS, CHORDS (Shift+D, Shift+S): new lines for that part,
    /// once, in the pattern's style; auto mode stays as it is.
    pub fn generate_part(&mut self, part: Option<MelodicKind>) {
        let p = self.pattern_index;
        let styles = self.generation_styles();
        let rng = &mut self.generators.rng;
        let changed = match part {
            None => self.editor.write_drums(p, &self.generators.scales, &styles, self.generators.style.as_deref(), rng),
            Some(kind) => self.editor.write_melodic(p, kind, &self.generators.scales, &styles, rng),
        };
        if !changed {
            return;
        }
        self.clamp_selection();
        self.edited();
        let name = part.map_or("drums", MelodicKind::name);
        self.message = format!("{name}: generated ({})", self.pattern_style_label(&styles));
    }

    /// ♫ in the Generate tab: a new line on the edited track, in the pattern's style.
    pub fn regenerate_track(&mut self, t: usize) {
        let styles = self.generation_styles();
        let name = self.track(t).map(|tr| tr.name.clone()).unwrap_or_default();
        let rng = &mut self.generators.rng;
        match self.editor.regenerate_track(self.pattern_index, t, &self.generators.scales, &styles, rng) {
            Ok(true) => {
                self.edited();
                self.message = format!("new line on {name}");
            }
            Ok(false) => {}
            Err(e) => self.message = e,
        }
    }

    /// X: random notes on the focused track.
    pub fn randomize_track(&mut self) {
        let Some(t) = self.focus_track() else {
            self.message = NO_TRACK.into();
            return;
        };
        self.undoable(|s| s.randomize_track_now(t));
    }

    fn randomize_track_now(&mut self, t: usize) {
        let rng = &mut self.generators.rng;
        match self.editor.randomize_track(self.pattern_index, t, rng) {
            Ok(true) => {
                self.selection.selected = None;
                self.edited();
                let name = self.track(t).map(|track| track.name.clone()).unwrap_or_default();
                self.message = format!("Randomized \"{name}\"");
            }
            Ok(false) => {}
            Err(e) => self.message = e,
        }
    }
}

//! The tools on styles, scales and the automatic generation: list the
//! styles and scales, generate or regenerate a pattern or a track, auto mode,
//! the macros, a random track (`GENERATION_TOOLS`, used only when asked).

use super::Tools;
use super::answers::{count, object, pattern_summary, strings};
use super::arguments::{find_track, number, optional_text, text, within};
use crate::editor::Editor;
use crate::generate::{self, MelodicKind};
use ordrumbox_core::json::Value;
use ordrumbox_core::names::same_name;
use ordrumbox_core::pattern_macros::MACRO_MAX;
use ordrumbox_core::{Macro, Rng, Scales, Styles};

/// What a generation tool works with, borrowed from [`Tools`] at once: the
/// editor, the scales, the styles with the library's lessons, the random
/// source.
struct Generation<'t> {
    editor: &'t mut Editor,
    scales: &'t Scales,
    styles: &'t Styles,
    rng: &'t mut Rng,
}

impl Tools<'_> {
    /// The editor and what the generators read, the learned styles brought
    /// up to date.
    fn generation(&mut self) -> Generation<'_> {
        let styles = self.learned_styles.update(self.styles, self.editor);
        Generation { editor: self.editor, scales: self.scales, styles, rng: self.rng }
    }

    /// `listStyles`: every style, learned ones included.
    pub(super) fn list_styles(&mut self) -> Value {
        let styles = self.learned_styles.update(self.styles, self.editor);
        let styles = styles.list.iter().map(|style| {
            object([
                ("name", Value::from(style.name.as_str())),
                ("learnedFromPatterns", style.learned.map_or(Value::Null, |(patterns, _)| count(patterns))),
                ("beatCount", Value::from(style.beat_count)),
                ("stepsPerBeat", Value::from(style.steps_per_beat)),
                ("swingAmount", Value::from(style.swing_amount)),
                ("bpmMin", Value::from(style.tempo.0)),
                ("bpmMax", Value::from(style.tempo.1)),
                ("tracks", strings(&style.tracks)),
            ])
        });
        object([("styles", Value::Array(styles.collect()))])
    }

    /// `listScales`: every scale and its degrees.
    pub(super) fn list_scales(&self) -> Value {
        let scales = self.scales.readable().map(|(name, steps)| {
            let steps = steps.iter().map(|&s| Value::from(s)).collect();
            object([("name", Value::from(name)), ("degrees", Value::Array(steps))])
        });
        object([("scales", Value::Array(scales.collect()))])
    }

    /// Argument `style` among the styles the generation follows (by its
    /// name, any case), when given.
    pub(super) fn style(&mut self, args: &Value) -> Result<Option<String>, String> {
        let styles = self.learned_styles.update(self.styles, self.editor);
        let style = match optional_text(args, "style")?.filter(|s| !s.trim().is_empty()) {
            Some(wanted) => {
                let found = styles.names().into_iter().find(|name| same_name(name, wanted)).map(str::to_owned);
                Some(found.ok_or_else(|| format!("no style \"{}\" (listStyles gives them)", wanted.trim()))?)
            }
            None => None,
        };
        Ok(style)
    }

    /// A generated pattern as a tool shows it: its summary (an object) and
    /// its style.
    pub(super) fn generated_json(&self, p: usize) -> Value {
        let pattern = &self.library().patterns[p];
        let mut json = pattern_summary(p, pattern);
        let style = generate::pattern_style_name(pattern);
        if let Some(object) = json.as_object_mut() {
            object.insert("style", style.map_or(Value::Null, |s| Value::from(s.as_str())));
        }
        json
    }

    /// `generatePattern`: a new pattern in a style.
    pub(super) fn generate_pattern(&mut self, args: &Value) -> Result<Value, String> {
        let style = self.style(args)?;
        let Generation { editor, scales, styles, rng } = self.generation();
        let p = editor.generate_pattern(scales, styles, style.as_deref(), rng);
        Ok(self.generated_json(p))
    }

    /// `regeneratePattern`: new lines for a pattern.
    pub(super) fn regenerate_pattern(&mut self, args: &Value) -> Result<Value, String> {
        let p = self.pattern_arg(args)?;
        let style = self.style(args)?;
        let Generation { editor, scales, styles, rng } = self.generation();
        editor.regenerate_pattern(p, scales, styles, style.as_deref(), rng);
        Ok(self.generated_json(p))
    }

    /// `toggleGeneration`: a part of a pattern in or out of auto mode.
    pub(super) fn toggle_generation(&mut self, args: &Value) -> Result<Value, String> {
        let p = self.pattern_arg(args)?;
        let part = text(args, "part")?;
        let style = self.style(args)?;
        let Generation { editor, scales, styles, rng } = self.generation();
        let on = match GeneratedPart::from_name(part) {
            Some(GeneratedPart::Drums) => editor.toggle_drums(p, scales, styles, style.as_deref(), rng),
            Some(GeneratedPart::Melodic(kind)) => editor.toggle_melodic(p, kind, scales, styles, rng),
            None => return Err(format!("part: \"{part}\" is not drums, bass or chords")),
        };
        let on = on.ok_or_else(|| format!("no {part} generated for this pattern"))?;
        let mut answer = self.generated_json(p);
        if let Some(object) = answer.as_object_mut() {
            object.insert("part", Value::from(part));
            object.insert("auto", Value::Bool(on));
        }
        Ok(answer)
    }

    /// `togglePatternAuto`: every track of a pattern in or out of auto mode.
    pub(super) fn toggle_pattern_auto(&mut self, args: &Value) -> Result<Value, String> {
        let p = self.pattern_arg(args)?;
        let on = self.editor.toggle_pattern_auto(p).ok_or("the pattern has no track to put in auto mode")?;
        Ok(object([("auto", Value::Bool(on))]))
    }

    /// `togglePatternPerform`: a pattern's perform mode on or off.
    pub(super) fn toggle_pattern_perform(&mut self, args: &Value) -> Result<Value, String> {
        let p = self.pattern_arg(args)?;
        // `pattern_arg` found the pattern: the editor refuses no other.
        let on = self.editor.toggle_pattern_perform(p).ok_or("no such pattern")?;
        Ok(object([("perform", Value::Bool(on))]))
    }

    /// `setPatternMacro`: a macro of a pattern set, its lines recomposed.
    pub(super) fn set_macro(&mut self, args: &Value) -> Result<Value, String> {
        let p = self.pattern_arg(args)?;
        let name = text(args, "macro")?;
        let chosen = Macro::from_name(name)
            .ok_or_else(|| format!("macro: \"{name}\" is not energy, complexity or variation"))?;
        let value = within("value", number(args, "value")?, (0.0, MACRO_MAX))?;
        let Generation { editor, scales, styles, rng } = self.generation();
        editor.recompose_pattern_macro(p, chosen, value, (scales, styles), rng);
        let used = self.library().patterns[p].macros.get(chosen);
        Ok(object([("macro", Value::from(name)), ("value", Value::from(used))]))
    }

    /// Track `t` of pattern `p`: its name and how many notes it has.
    pub(super) fn track_notes(&self, p: usize, t: usize) -> Value {
        let track = &self.library().patterns[p].tracks[t];
        object([("trackName", Value::from(track.name.as_str())), ("noteCount", count(track.notes.len()))])
    }

    /// `regenerateTrack`: a new line for a track.
    pub(super) fn regenerate_track(&mut self, args: &Value) -> Result<Value, String> {
        let (p, t) = find_track(self.library(), args)?;
        let Generation { editor, scales, styles, rng } = self.generation();
        if !editor.regenerate_track(p, t, scales, styles, rng)? {
            return Err("no new line for this track".into());
        }
        Ok(self.track_notes(p, t))
    }

    /// `randomizeTrack`: a random line for a track.
    pub(super) fn randomize_track(&mut self, args: &Value) -> Result<Value, String> {
        let (p, t) = find_track(self.library(), args)?;
        self.editor.randomize_track(p, t, self.rng)?;
        Ok(self.track_notes(p, t))
    }
}

/// The part `toggleGeneration` puts in or out of auto mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GeneratedPart {
    Drums,
    Melodic(MelodicKind),
}

impl GeneratedPart {
    /// The part named `name` (`drums`, `bass`, `chords`), if any.
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "drums" => Some(Self::Drums),
            "bass" => Some(Self::Melodic(MelodicKind::Bass)),
            "chords" => Some(Self::Melodic(MelodicKind::Chords)),
            _ => None,
        }
    }
}

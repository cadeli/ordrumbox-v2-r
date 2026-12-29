//! What a MIDI controller's knobs and pads do: each control change (a
//! channel and a controller number) or note (a channel and a key) is bound
//! to one control. Those of the mix (the master volume, the filter and the
//! echo of the whole mix, a track's volume, pan, filter cutoff, mute or
//! sends, the echo's feedback) move it on top of the settings the tracks
//! have, as a plugin host's mix does ([`HostMix`]); the others are actions
//! ([`Action`]) the program does. The places of the knobs are not saved with
//! the library nor an undo step: it is how the set is played.

use ordrumbox_core::json::{Object, Value};

use crate::engine::{HostMix, Surface};

mod control;
mod source;
#[cfg(test)]
mod tests;

pub use control::{Action, Control, ControlTrack};
pub use source::{ControlSource, Knob, NOTE_WORDS, NoteSet};

/// Octaves the filter cutoff moves by when a knob goes from its middle to an end.
const CUTOFF_OCTAVES: f32 = 4.0;
/// The value of a knob at its middle: no pan, no cutoff change; from it on,
/// a mute, or a button pressed.
const MIDDLE: u8 = 64;
/// The highest value of a knob, and the hardest hit of a pad.
const TOP: u8 = 127;

/// A knob or a pad bound to a control.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Binding {
    source: ControlSource,
    control: Control,
    /// The pad is held, or the knob is past its middle.
    is_down: bool,
}

/// What a knob turned or a pad hit did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Turn {
    /// It moved the live mix.
    Mix,
    /// It asks the program for an action.
    Action(Action, Gesture),
}

/// How an action is asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    Press,
    Release,
    /// The value of a knob, or how hard a pad was hit: 0 to 127.
    Value(u8),
}

/// The knobs and pads bound, and the mix they make.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ControlMap {
    bindings: Vec<Binding>,
    mix: HostMix,
}

impl ControlMap {
    /// A map with nothing bound, the live mix at rest.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The knob or the pad bound to `control`.
    #[must_use]
    pub fn source_of(&self, control: Control) -> Option<ControlSource> {
        self.bindings.iter().find(|b| b.control == control).map(|b| b.source)
    }

    /// The notes of the pads bound: they play no track.
    #[must_use]
    pub fn pads(&self) -> NoteSet {
        let mut notes = NoteSet::default();
        for binding in &self.bindings {
            if let ControlSource::Pad(note) = binding.source {
                notes.insert(note);
            }
        }
        notes
    }

    /// Bind `source` to `control`: a knob moves one control, a control has one
    /// knob, so what either had is let go (and put back where it was).
    pub fn bind(&mut self, source: ControlSource, control: Control) {
        let is_freed = |b: &Binding| b.source == source || b.control == control;
        let freed: Vec<Control> = self.bindings.iter().filter(|b| is_freed(b)).map(|b| b.control).collect();
        self.bindings.retain(|b| !is_freed(b));
        for control in freed {
            self.reset(control);
        }
        self.bindings.push(Binding { source, control, is_down: false });
    }

    /// Let `control` go: nothing moves it, it is back where its track has it.
    pub fn unbind(&mut self, control: Control) {
        self.bindings.retain(|b| b.control != control);
        self.reset(control);
    }

    /// The knob turned to `value` (0–127), or the pad hit that hard (0: let
    /// go): the control `source` is bound to moves the mix, or asks for its
    /// action. `None` when it is bound to none, or asks for nothing new (a
    /// knob that stays on its side of the middle presses once).
    pub fn turn(&mut self, source: ControlSource, value: u8) -> Option<Turn> {
        let value = value.min(TOP);
        let binding = self.bindings.iter_mut().find(|b| b.source == source)?;
        let is_down = match source {
            ControlSource::Knob(_) => value >= MIDDLE,
            ControlSource::Pad(_) => value > 0,
        };
        let was_down = std::mem::replace(&mut binding.is_down, is_down);
        let control = binding.control;
        let is_pad = matches!(source, ControlSource::Pad(_));
        match control {
            Control::Action(action) if action.has_value() => {
                (!is_pad || is_down).then_some(Turn::Action(action, Gesture::Value(value)))
            }
            Control::Action(action) => {
                let gesture = if is_down { Gesture::Press } else { Gesture::Release };
                (is_down != was_down).then_some(Turn::Action(action, gesture))
            }
            _ if is_pad => {
                self.hit(control, value);
                Some(Turn::Mix)
            }
            _ => {
                self.set(control, value);
                Some(Turn::Mix)
            }
        }
    }

    /// A pad on a control of the mix, hit at `value` or let go (0): it mutes
    /// a track or lets it be heard; the others move while it is held, as far
    /// as it was hit: the filter closes, as it is open at rest.
    fn hit(&mut self, control: Control, value: u8) {
        match control {
            Control::Mute(t) if value > 0 => self.mix.muted ^= 1u64 << t.index(),
            Control::Mute(_) => {}
            Control::MixFilter if value > 0 => self.set(control, TOP.saturating_sub(value)),
            _ if value > 0 => self.set(control, value),
            _ => self.reset(control),
        }
    }

    /// The mix the knobs make, for the engine.
    #[must_use]
    pub fn mix(&self) -> &HostMix {
        &self.mix
    }

    /// The filter and the echo of the whole mix placed by hand.
    pub fn set_surface(&mut self, surface: Surface) {
        self.mix.surface = surface;
    }

    fn set(&mut self, control: Control, value: u8) {
        let unit = f32::from(value) / f32::from(TOP);
        let centered = (f32::from(value) - f32::from(MIDDLE)) / f32::from(MIDDLE - 1);
        let mix = &mut self.mix;
        match control {
            Control::Master => mix.gain = unit,
            Control::MixFilter => mix.surface.filter = unit,
            Control::MixEcho => mix.surface.echo = unit,
            Control::Volume(t) => mix.tracks[t.index()].gain = unit,
            Control::Pan(t) => mix.tracks[t.index()].pan = centered.clamp(-1.0, 1.0),
            Control::Cutoff(t) => {
                mix.tracks[t.index()].cutoff_octaves = centered.clamp(-1.0, 1.0) * CUTOFF_OCTAVES;
            }
            Control::Mute(t) => {
                let bit = 1u64 << t.index();
                mix.muted = if value >= MIDDLE { mix.muted | bit } else { mix.muted & !bit };
            }
            Control::EchoSend(t) => mix.tracks[t.index()].echo_send = unit,
            Control::ReverbSend(t) => mix.tracks[t.index()].reverb_send = unit,
            Control::EchoFeedback => mix.echo_feedback = unit,
            Control::Action(_) => {}
        }
    }

    /// `control` where its track has it: no change.
    fn reset(&mut self, control: Control) {
        let none = HostMix::default();
        let mix = &mut self.mix;
        match control {
            Control::Master => mix.gain = none.gain,
            Control::MixFilter => mix.surface.filter = none.surface.filter,
            Control::MixEcho => mix.surface.echo = none.surface.echo,
            Control::Volume(t) => mix.tracks[t.index()].gain = none.tracks[t.index()].gain,
            Control::Pan(t) => mix.tracks[t.index()].pan = none.tracks[t.index()].pan,
            Control::Cutoff(t) => mix.tracks[t.index()].cutoff_octaves = none.tracks[t.index()].cutoff_octaves,
            Control::Mute(t) => mix.muted &= !(1u64 << t.index()),
            Control::EchoSend(t) => mix.tracks[t.index()].echo_send = none.tracks[t.index()].echo_send,
            Control::ReverbSend(t) => mix.tracks[t.index()].reverb_send = none.tracks[t.index()].reverb_send,
            Control::EchoFeedback => mix.echo_feedback = none.echo_feedback,
            Control::Action(_) => {}
        }
    }

    /// The bindings as the settings file keeps them.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let entry = |binding: &Binding| {
            let mut object = Object::new();
            binding.source.write(&mut object);
            object.insert("control", Value::from(binding.control.key()));
            if let Some(track) = binding.control.track() {
                object.insert("track", Value::Number(track as f64));
            }
            Value::Object(object)
        };
        Value::Array(self.bindings.iter().map(entry).collect())
    }

    /// The bindings of a settings file's `value`, and what was wrong with the
    /// ones left out.
    #[must_use]
    pub fn from_json(value: &Value) -> (Self, Vec<String>) {
        let mut map = Self::new();
        let mut issues = Vec::new();
        let Some(entries) = value.as_array() else {
            return (map, vec![format!("{}: a list of bindings expected", value.to_json())]);
        };
        for (index, entry) in entries.iter().enumerate() {
            match Self::binding_of(entry) {
                Ok((source, control)) => map.bind(source, control),
                Err(field) => {
                    issues.push(format!("[{index}].{field}: not usable, binding left out ({})", entry.to_json()))
                }
            }
        }
        (map, issues)
    }

    /// The binding a settings file's `entry` holds; the key that cannot be
    /// read when it holds none.
    fn binding_of(entry: &Value) -> Result<(ControlSource, Control), &'static str> {
        let source = ControlSource::read(entry)?;
        let track = match entry.get("track") {
            None => None,
            Some(track) => {
                let index = track.as_f64().filter(|t| t.fract() == 0.0 && *t >= 0.0).ok_or("track")?;
                Some(index as usize)
            }
        };
        let name = entry.get("control").and_then(Value::as_str).ok_or("control")?;
        // A track's control without its track, or past the live mix; a name it does not know.
        let wrong = if Control::is_track_key(name) { "track" } else { "control" };
        Ok((source, Control::from_parts(name, track).ok_or(wrong)?))
    }
}

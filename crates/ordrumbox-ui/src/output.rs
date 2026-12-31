//! The master bus and the shared returns as the mixer shows them: their
//! controls (keys, labels, ranges, how their values show), the stages of
//! the master bus with their switches, and the spectrum of what plays. The master
//! bus is kept in `settings.master` (the defaults of `MasterSettings`
//! for what it lacks), the returns in `settings.returns`.

use ordrumbox_core::automation::is_on;
use ordrumbox_dsp::MasterSettings;

use crate::canvas::Canvas;
use crate::control::{Format, Spec};
use crate::master;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;
use crate::theme::Rgb;

/// A master bus setting: its `settings.master` key, label, range, step and
/// how its value shows ([`VOLUME`], the knobs of [`STAGES`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub spec: Spec,
    pub format: Format,
    pub unit: &'static str,
    /// Its tooltip: its whole name, then what it does.
    pub help: [&'static str; 2],
}

const fn param(key: &'static str, label: &'static str, spec: Spec, format: Format, unit: &'static str) -> Param {
    Param { key, label, spec, format, unit, help: ["", ""] }
}

impl Param {
    /// The same, with its tooltip.
    const fn with_help(self, title: &'static str, text: &'static str) -> Self {
        Self { help: [title, text], ..self }
    }
}

/// The master volume, a fader.
pub const VOLUME: Param = param("volume", "Volume", Spec::fader(0.0, 2.0, 0.01, 1.0).percent(), Format::Percent, "")
    .with_help("Master volume", "the whole mix's level, the mixer's master");
/// The knobs of the compressor, its pre-gain and make-up gain among them.
/// Each range is the one the master bus clamps to (`MasterSettings::MIN`, `MAX`),
/// so the value shown is the value used.
const COMPRESSOR: [Param; 8] = [
    param("preGain", "Pre-Gain", Spec::knob(-20.0, 20.0, 0.5, 0.0), Format::SignedDecibels, "")
        .with_help("Pre-gain", "the mix's level into the compressor, in dB"),
    param("threshold", "Threshold", Spec::knob(-60.0, 0.0, 1.0, -24.0), Format::Decibels, "")
        .with_help("Threshold", "the level, in dB, above which the compressor turns the mix down"),
    param("ratio", "Ratio", Spec::knob(1.0, 20.0, 0.5, 3.0), Format::Ratio, "")
        .with_help("Ratio", "dB in for one dB out above the threshold: 4 turns 8 dB over into 2"),
    param("attack", "Attack", Spec::knob(0.001, 1.0, 0.001, 0.02).millis(), Format::SecondsAsMillis, "")
        .with_help("Attack", "how fast it turns down, in ms: slower lets the hits' fronts through"),
    param("release", "Release", Spec::knob(0.01, 1.0, 0.001, 0.2).millis(), Format::SecondsAsMillis, "")
        .with_help("Release", "how fast it lets go, in ms"),
    param("knee", "Knee", Spec::knob(0.0, 40.0, 1.0, 12.0), Format::Decibels, "")
        .with_help("Knee", "how gently it starts around the threshold, in dB: 0 is a hard corner"),
    param("makeup", "Makeup", Spec::knob(0.0, 24.0, 0.5, 12.0), Format::SignedDecibels, "")
        .with_help("Makeup", "the level added after the compressor, in dB"),
    param("multiband", "Multiband", Spec::knob(0.0, 1.0, 0.01, 0.0).percent(), Format::Percent, "")
        .with_help("Multiband", "0: one gain for the whole mix; up: lows, mids and highs each on their own"),
];
const LOW_CUT: Param =
    param("lowcut", "Low Cut", Spec::knob(10.0, 500.0, 1.0, 20.0).log_full_travel(), Format::Freq, "")
        .with_help("Low cut", "the mix's high-pass filter: what is under it is cut, in Hz");
const PRESENCE: Param = param("presence", "Presence", Spec::knob(0.0, 1.0, 0.01, 0.4).percent(), Format::Percent, "")
    .with_help("Presence", "how much the mids and the highs are lifted");
const DRIVE: Param = param("saturation", "Drive", Spec::knob(0.0, 1.0, 0.01, 0.5).percent(), Format::Percent, "")
    .with_help("Tape drive", "how much of the mix goes through tape: fuller mids, the lows left clean");
const CEILING: Param = param("ceiling", "Ceiling", Spec::knob(-12.0, 0.0, 0.5, -1.0), Format::Decibels, "")
    .with_help("Ceiling", "the level, in dB, the limiter holds the peaks under");

/// A stage of the master bus, on a card of its own: its switch, its knobs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// The key of its switch, one of [`master::SWITCHES`].
    pub switch: &'static str,
    pub title: &'static str,
    pub params: &'static [Param],
    /// What its knob is called on the card, when the title already says its name.
    knob_label: Option<&'static str>,
    /// What it does, its switch's tooltip.
    pub help: [&'static str; 2],
}

impl Stage {
    const fn new(
        switch: &'static str,
        title: &'static str,
        params: &'static [Param],
        knob_label: Option<&'static str>,
        help: [&'static str; 2],
    ) -> Self {
        Self { switch, title, params, knob_label, help }
    }

    /// Whether it plays in `settings`.
    #[must_use]
    pub fn is_on(&self, settings: &MasterSettings) -> bool {
        // The compressor's switch says that it is left out.
        is_on(master::SECTION.get(settings, self.switch)) != (self.switch == master::COMP_BYPASS)
    }

    /// The label of its knob `param`.
    #[must_use]
    pub fn label(&self, param: &Param) -> &'static str {
        self.knob_label.unwrap_or(param.label)
    }
}

/// The stages in the order the sound goes through them; the master volume is before the limiter.
pub const STAGES: [Stage; 5] = [
    Stage::new(
        master::COMP_BYPASS,
        "COMPRESSOR",
        &COMPRESSOR,
        None,
        ["Compressor", "evens out the mix; off, its pre-gain and makeup are off too"],
    ),
    Stage::new("lowcutOn", "LOW CUT", &[LOW_CUT], Some("Cutoff"), ["Low cut", "takes the rumble off the mix"]),
    Stage::new("presenceOn", "PRESENCE", &[PRESENCE], Some("Amount"), ["Presence", "lifts the mids and the highs"]),
    Stage::new("saturationOn", "TAPE", &[DRIVE], None, ["Tape", "a tape saturation: fuller, denser mids"]),
    Stage::new(
        "limiterOn",
        "LIMITER",
        &[CEILING],
        None,
        ["Limiter", "holds the peaks under its ceiling, after the master volume; off, a loud mix clips at 0 dB"],
    ),
];

/// The stage whose switch is `key`.
#[must_use]
pub fn stage(key: &str) -> Option<&'static Stage> {
    STAGES.iter().find(|stage| stage.switch == key)
}

/// Every knob and slider of the master bus.
pub fn params() -> impl Iterator<Item = &'static Param> {
    [&VOLUME].into_iter().chain(STAGES.iter().flat_map(|stage| stage.params))
}

/// The master control `key`.
#[must_use]
pub fn find(key: &str) -> Option<&'static Param> {
    params().find(|p| p.key == key)
}

/// The returns' controls: the echo's ([`ECHO_CONTROLS`] of them), then the
/// reverb's, each return's level last. Each range is the one the returns clamp to (`ReturnSettings::MIN`,
/// `MAX`). The echo's wow is set in `settings.json` only.
pub const RETURNS: [Param; 9] = [
    param("echoBeats", "Time", Spec::knob(0.25, 4.0, 0.25, 0.75), Format::TwoDecimals, "beat")
        .with_help("Echo time", "the time between echoes, in beats"),
    param("echoFeedback", "Feedback", Spec::knob(0.0, 0.99, 0.01, 0.55).percent(), Format::Percent, "")
        .with_help("Echo feedback", "how much of each echo comes back: near the top, the echo builds up"),
    param("echoTone", "Tone", Spec::knob(0.05, 1.0, 0.01, 0.35).percent(), Format::Percent, "")
        .with_help("Echo tone", "how bright each repeat stays: lower is darker"),
    param("echoReverb", "To Rev", Spec::knob(0.0, 1.0, 0.01, 0.25).percent(), Format::Percent, "")
        .with_help("Echo to reverb", "how much of the echo goes on into the reverb"),
    param("echoLevel", "Echo", Spec::fader(0.0, 1.0, 0.01, 1.0).percent(), Format::Percent, "")
        .with_help("Echo level", "the shared echo in the mix: what the tracks' echo sends feed"),
    param("reverbRoom", "Size", Spec::knob(0.0, 1.0, 0.01, 0.8).percent(), Format::Percent, "")
        .with_help("Reverb size", "how large the room sounds"),
    param("reverbDamping", "Damp", Spec::knob(0.0, 1.0, 0.01, 0.4).percent(), Format::Percent, "")
        .with_help("Reverb damping", "how fast the tail loses its high end"),
    param("reverbSpring", "Spring", Spec::knob(0.0, 0.9, 0.01, 0.6).percent(), Format::Percent, "")
        .with_help("Spring", "how much the spring spreads the sound"),
    param("reverbLevel", "Reverb", Spec::fader(0.0, 1.0, 0.01, 1.0).percent(), Format::Percent, "")
        .with_help("Reverb level", "the shared spring reverb in the mix: what the tracks' reverb sends feed"),
];
/// The echo's controls, the first of [`RETURNS`]: its knobs, then its level.
pub const ECHO_CONTROLS: usize = 5;

/// Each return's controls, the echo's then the reverb's: its knobs, then
/// its level.
#[must_use]
pub fn return_controls() -> [&'static [Param]; 2] {
    let (echo, reverb) = RETURNS.split_at(ECHO_CONTROLS);
    [echo, reverb]
}

/// The return control `key`.
#[must_use]
pub fn find_return(key: &str) -> Option<&'static Param> {
    RETURNS.iter().find(|p| p.key == key)
}

/// The spectrum's bins drawn, from the lowest.
const SPECTRUM_BINS: usize = 256;

/// The spectrum's trace: the sound playing.
const PHOSPHOR: Rgb = theme::LIVE;

/// The spectrum: a grid, then the first [`SPECTRUM_BINS`] bins as a line, louder higher.
pub fn draw_spectrum(canvas: &mut Canvas, bins: &[u8], r: Rect, s: Scale) {
    canvas.fill(r, theme::screen());
    for i in 1..8 {
        canvas.fill_rect(r.x + r.w * i / 8, r.y, s.px(), r.h, theme::screen_grid());
    }
    for i in 1..4 {
        canvas.fill_rect(r.x, r.y + r.h * i / 4, r.w, s.px(), theme::screen_grid());
    }
    let count = bins.len().min(SPECTRUM_BINS);
    let trace = bins
        .iter()
        .take(count)
        .enumerate()
        .map(|(i, &v)| (r.x + (i as i32 * r.w) / count as i32, r.bottom() - 1 - (i32::from(v) * (r.h - 1)) / 255));
    canvas.polyline(trace, 2 * s, PHOSPHOR);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_dsp::ReturnSettings;

    #[test]
    fn every_control_is_a_saved_setting() {
        let keys: Vec<_> = params().map(|p| p.key).collect();
        assert_eq!(keys, crate::master::KEYS);
    }

    /// The master bus setting a control sets.
    fn setting(settings: &MasterSettings, key: &str) -> f32 {
        crate::master::SECTION.get(settings, key) as f32
    }

    #[test]
    fn every_control_spans_the_range_the_bus_uses() {
        for p in params() {
            let (min, max, default) = (p.spec.min as f32, p.spec.max as f32, p.spec.default.unwrap() as f32);
            assert_eq!(min, setting(&MasterSettings::MIN, p.key), "{} min", p.key);
            assert_eq!(max, setting(&MasterSettings::MAX, p.key), "{} max", p.key);
            assert_eq!(default, setting(&MasterSettings::default(), p.key), "{} default", p.key);
        }
    }

    #[test]
    fn every_return_knob_is_a_saved_setting_and_spans_the_range_the_returns_use() {
        let section = &crate::returns::SECTION;
        for p in &RETURNS {
            assert!(crate::returns::KEYS.contains(&p.key), "{}", p.key);
            let at = |settings: &ReturnSettings| section.get(settings, p.key) as f32;
            assert_eq!(p.spec.min as f32, at(&ReturnSettings::MIN), "{} min", p.key);
            assert_eq!(p.spec.max as f32, at(&ReturnSettings::MAX), "{} max", p.key);
            assert_eq!(p.spec.default.unwrap() as f32, at(&ReturnSettings::default()), "{} default", p.key);
        }
    }

    #[test]
    fn every_switch_has_its_stage_all_on_by_default() {
        assert_eq!(STAGES.map(|stage| stage.switch), master::SWITCHES);
        assert!(STAGES.iter().all(|stage| stage.is_on(&MasterSettings::default())));
    }

    #[test]
    fn the_spectrum_draws_at_any_size() {
        let bins: Vec<u8> = (0..2048).map(|i| (i % 256) as u8).collect();
        for (w, h) in [(1, 1), (40, 30), (300, 200)] {
            let mut pixels = vec![0; w * h];
            let mut canvas = Canvas::new(&mut pixels, w, h);
            let r = Rect::new(0, 0, w as i32, h as i32);
            draw_spectrum(&mut canvas, &bins, r, Scale::ONE);
        }
    }
}

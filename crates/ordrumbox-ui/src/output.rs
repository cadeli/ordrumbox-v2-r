//! The master bus and the shared returns as the mixer shows them: their
//! controls (keys, labels, ranges, how their values show), the
//! compressor's transfer curve and the spectrum of what plays. The master
//! bus is kept in `settings.master` (the defaults of `MasterSettings`
//! for what it lacks), the returns in `settings.returns`.

use ordrumbox_core::num;
use ordrumbox_dsp::{MasterSettings, gain_reduction};

use crate::canvas::{Canvas, text_width};
use crate::control::{Format, Spec};
use crate::font;
use crate::panel::Rect;
use crate::scale::Scale;
use crate::theme;
use crate::theme::Rgb;

/// A master bus setting: its `settings.master` key, label, range, step and
/// how its value shows ([`COMPRESSOR`], the master and filter controls).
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
    .with_help("Master volume", "the whole mix's level, the mixer's master (not undoable)");
/// The pre-gain knob, ahead of the compressor.
pub const PRE_GAIN: Param = param("preGain", "Pre-Gain", Spec::knob(-20.0, 20.0, 0.5, 0.0), Format::SignedFixed1, "dB")
    .with_help("Pre-gain", "the mix's level into the compressor, in dB");
/// The compressor knobs: under 1 a step shows 3 decimals, else whole. Each
/// range is the one the master bus clamps to (`MasterSettings::MIN`, `MAX`),
/// so the value shown is the value used.
pub const COMPRESSOR: [Param; 6] = [
    param("threshold", "Threshold", Spec::knob(-60.0, 0.0, 1.0, -18.0), Format::Round, "dB")
        .with_help("Threshold", "the level, in dB, above which the compressor turns the mix down"),
    param("ratio", "Ratio", Spec::knob(1.0, 20.0, 0.5, 8.0), Format::ThreeDecimals, "")
        .with_help("Ratio", "dB in for one dB out above the threshold: 4 turns 8 dB over into 2"),
    param("attack", "Attack", Spec::knob(0.001, 1.0, 0.001, 0.002), Format::ThreeDecimals, "s")
        .with_help("Attack", "how fast it turns down, in seconds: slower lets the hits' fronts through"),
    param("release", "Release", Spec::knob(0.01, 1.0, 0.001, 0.08), Format::ThreeDecimals, "s")
        .with_help("Release", "how fast it lets go, in seconds"),
    param("knee", "Knee", Spec::knob(0.0, 40.0, 1.0, 3.0), Format::Round, "dB")
        .with_help("Knee", "how gently it starts around the threshold, in dB: 0 is a hard corner"),
    param("makeup", "Makeup", Spec::knob(0.0, 24.0, 0.5, 8.0), Format::ThreeDecimals, "dB")
        .with_help("Makeup", "the level added after the compressor, in dB"),
];
/// The filter knobs.
pub const FILTERS: [Param; 2] = [
    param("lowcut", "Low Cut", Spec::knob(10.0, 500.0, 1.0, 35.0).log_full_travel(), Format::Round, "Hz")
        .with_help("Low cut", "the mix's high-pass filter: what is under it is cut, in Hz"),
    param("hicut", "High Cut", Spec::knob(1000.0, 22_000.0, 100.0, 18_500.0).log_full_travel(), Format::Round, "Hz")
        .with_help("High cut", "the mix's low-pass filter: what is above it is cut, in Hz"),
];

/// Every knob and slider of the master bus.
pub fn params() -> impl Iterator<Item = &'static Param> {
    [&VOLUME, &PRE_GAIN].into_iter().chain(COMPRESSOR.iter()).chain(FILTERS.iter())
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

/// The output level for `input` dB (the curve), with the settings the bus
/// uses (clamped): the input when bypassed.
#[must_use]
pub fn transfer(master: &MasterSettings, input: f64) -> f64 {
    let master = master.clamped();
    if master.is_bypassed() {
        return input;
    }
    let (threshold, ratio, knee) = (f64::from(master.threshold), f64::from(master.ratio), f64::from(master.knee));
    input - gain_reduction(input, threshold, ratio, knee) + f64::from(master.makeup)
}

/// The curve's range, dB: in across, out up.
const CURVE_X: (f64, f64) = (-60.0, 0.0);
const CURVE_Y: (f64, f64) = (-60.0, 12.0);
/// The dB between two lines of the curve's grid.
const CURVE_GRID_DB: f64 = 20.0;
/// The spectrum's bins drawn, from the lowest.
const SPECTRUM_BINS: usize = 256;

/// The compressor's threshold, a value the user set.
const THRESHOLD: Rgb = theme::VALUE;
/// The spectrum's trace: the sound playing.
const PHOSPHOR: Rgb = theme::LIVE;

/// The compressor's transfer curve: -60 to 0 dB in, -60 to
/// +12 dB out, the unity line, the threshold, the curve.
pub fn draw_curve(canvas: &mut Canvas, master: &MasterSettings, r: Rect, s: Scale) {
    canvas.fill_rect(r.x, r.y, r.w, r.h, theme::panel_2());
    let x_px = |db: f64| r.x + ((db - CURVE_X.0) / (CURVE_X.1 - CURVE_X.0) * f64::from(r.w)) as i32;
    let y_px = |db: f64| r.bottom() - ((db - CURVE_Y.0) / (CURVE_Y.1 - CURVE_Y.0) * f64::from(r.h)) as i32;
    // A line at the right edge is drawn just inside it.
    let x_in = |db: f64| x_px(db).min(r.right() - 1);
    let grid = (0..).map(|i| CURVE_X.0 + CURVE_GRID_DB * f64::from(i)).take_while(|db| *db <= CURVE_X.1);
    for db in grid {
        let (x, y) = (x_in(db), y_px(db));
        canvas.fill_rect(x, r.y, s.px(), r.h, theme::line());
        canvas.fill_rect(r.x, y, r.w, s.px(), theme::line());
    }
    let (from, to) = (CURVE_X.0.max(CURVE_Y.0), CURVE_X.1.min(CURVE_Y.1));
    canvas.dashed_line((x_px(from), y_px(from)), (x_px(to), y_px(to)), s.px(), theme::muted(), (6 * s, 6 * s));
    let bypass = master.is_bypassed();
    let threshold = f64::from(master.threshold);
    if !bypass && (CURVE_X.0..=CURVE_X.1).contains(&threshold) {
        let x = x_in(threshold);
        canvas.dashed_line((x, r.y), (x, r.bottom() - 1), s.px(), theme::on_ground(THRESHOLD), (4 * s, 4 * s));
    }
    let color = if bypass { theme::muted() } else { theme::on_ground(theme::ACCENT) };
    let curve = (0..=r.w).map(|px| {
        let db = CURVE_X.0 + f64::from(px) / f64::from(r.w) * (CURVE_X.1 - CURVE_X.0);
        (r.x + px.min(r.w - 1), y_px(transfer(master, db)).clamp(r.y, r.bottom() - 1))
    });
    canvas.polyline(curve, 2 * s, color);
    // The scale's ends, when they fit side by side.
    let [top, low, high] = [CURVE_Y.1, CURVE_X.0, CURVE_X.1].map(|db| format!("{} dB", num::text(db)));
    if text_width(&low, s) + text_width(&high, s) + 16 * s <= r.w {
        canvas.text(r.x + 4 * s, r.y + 4 * s, &top, s, theme::muted());
        canvas.text(r.x + 4 * s, r.bottom() - 12 * s, &low, s, theme::muted());
        canvas.text(r.right() - 4 * s - text_width(&high, s), r.bottom() - 12 * s, &high, s, theme::muted());
    }
    if bypass {
        let label = "BYPASSED";
        canvas.text(r.x + (r.w - text_width(label, s)) / 2, font::line_top(r.y, r.h, s), label, s, theme::muted());
    }
}

/// The spectrum: a grid, then the first [`SPECTRUM_BINS`] bins as a line, louder higher.
pub fn draw_spectrum(canvas: &mut Canvas, bins: &[u8], r: Rect, s: Scale) {
    canvas.fill_rect(r.x, r.y, r.w, r.h, theme::screen());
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
    fn the_curve_follows_the_compressor() {
        let master = MasterSettings::default(); // threshold -18, ratio 8, knee 3, makeup 8
        assert_eq!(transfer(&master, -40.0), -32.0);
        // Well over the knee: 1/8 of what is over the threshold, plus makeup.
        assert!((transfer(&master, 0.0) - (-18.0 + 18.0 / 8.0 + 8.0)).abs() < 1e-9);
        assert_eq!(transfer(&MasterSettings { bypass: 1.0, ..master }, -10.0), -10.0);
    }

    #[test]
    fn the_curve_and_the_spectrum_draw_at_any_size() {
        let bins: Vec<u8> = (0..2048).map(|i| (i % 256) as u8).collect();
        for (w, h) in [(1, 1), (40, 30), (300, 200)] {
            let mut pixels = vec![0; w * h];
            let mut canvas = Canvas::new(&mut pixels, w, h);
            let r = Rect::new(0, 0, w as i32, h as i32);
            for bypass in [0.0, 1.0] {
                draw_curve(&mut canvas, &MasterSettings { bypass, ..MasterSettings::default() }, r, Scale::ONE);
            }
            draw_spectrum(&mut canvas, &bins, r, Scale::ONE);
        }
    }
}

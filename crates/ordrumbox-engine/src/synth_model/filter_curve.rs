//! The filter curve of the synth editor: the response of the filter, and of
//! the second filter with it (after it, or mixed with it in parallel), as
//! the LFOs move them now.

use ordrumbox_core::json::Object;
use ordrumbox_core::num::gain_to_db;
use ordrumbox_dsp::slope::FilterSlope;
use ordrumbox_dsp::synth::balance_gains;
use ordrumbox_dsp::synth::patch::Filter2Routing;
use ordrumbox_dsp::{MAX_FILTER_FREQ, MAX_SYNTH_Q, MIN_FILTER_FREQ, MIN_SYNTH_Q, SynthPatch};

use super::preview::playing_lfos;
use super::{is_flagged, lfo_mod_on, lfo_scale, number, routes_of, slope, text};
use crate::synth_preset::{
    FILTER_TYPES, FILTER2_BALANCE_DEFAULT, FILTER2_FREQ_DEFAULT, FILTER2_Q_DEFAULT, FILTER2_TYPE_DEFAULT, filter_mode,
    filter2_routing,
};

/// The lowest and highest gain the curve shows, dB.
const FLOOR_DB: f64 = -30.0;
const CEILING_DB: f64 = 12.0;
/// The curve's lowest frequency, Hz, and how many times higher its highest is (20 kHz).
const LOWEST_HZ: f64 = 20.0;
const SPAN: f64 = 1000.0;
/// The magnitude under which the curve does not look (far under [`FLOOR_DB`]):
/// keeps a zero of a notch out of the logarithm.
const MIN_MAGNITUDE: f64 = 1e-10;

/// The first filter as the curve draws it now: its type, its cutoff and Q
/// with the LFOs at a time, its slope, and the band the LFOs sweep its
/// cutoff over (`None` without one).
#[derive(Debug, Clone, PartialEq)]
pub struct FilterNow {
    pub kind: String,
    pub cutoff: f64,
    pub q: f64,
    pub slope: FilterSlope,
    pub band: Option<(f64, f64)>,
}

/// A complex gain: a filter's response at one frequency, its phase included,
/// so that two filters in parallel add up as they sound.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Gain {
    re: f64,
    im: f64,
}

impl Gain {
    const ONE: Self = Self { re: 1.0, im: 0.0 };

    fn times(self, other: Self) -> Self {
        Self { re: self.re * other.re - self.im * other.im, im: self.re * other.im + self.im * other.re }
    }

    fn over(self, other: Self) -> Self {
        let norm = (other.re * other.re + other.im * other.im).max(f64::MIN_POSITIVE);
        Self {
            re: (self.re * other.re + self.im * other.im) / norm,
            im: (self.im * other.re - self.re * other.im) / norm,
        }
    }

    fn scaled(self, k: f64) -> Self {
        Self { re: self.re * k, im: self.im * k }
    }

    fn plus(self, other: Self) -> Self {
        Self { re: self.re + other.re, im: self.im + other.im }
    }

    fn magnitude(self) -> f64 {
        self.re.hypot(self.im)
    }
}

/// One filter as the curve draws it: its mode, cutoff, damping (1/Q) and
/// whether it is two stages (24 dB/oct).
#[derive(Debug, Clone, Copy)]
struct Stage {
    mode: slope::FilterMode,
    fc: f64,
    k: f64,
    is_steep: bool,
}

impl Stage {
    fn new(kind: &str, fc: f64, q: f64, slope: FilterSlope) -> Self {
        Self {
            mode: filter_mode(Some(kind)),
            fc,
            k: 1.0 / q.clamp(MIN_SYNTH_Q, MAX_SYNTH_Q),
            is_steep: slope.is_steep(),
        }
    }

    /// Its gain at `f` Hz, as the synth plays it: a state-variable stage (a
    /// bandpass peaks at its Q), or the product of its two and the second's gain.
    fn at(self, f: f64) -> Gain {
        let w = f / self.fc;
        let one = |k: f64| {
            let numerator = match self.mode {
                slope::FilterMode::Lowpass => Gain::ONE,
                slope::FilterMode::Highpass => Gain { re: -w * w, im: 0.0 },
                slope::FilterMode::Bandpass => Gain { re: 0.0, im: w },
                slope::FilterMode::Notch => Gain { re: 1.0 - w * w, im: 0.0 },
            };
            numerator.over(Gain { re: 1.0 - w * w, im: k * w })
        };
        if !self.is_steep {
            return one(self.k);
        }
        let (k1, k2, gain_2) = slope::stages(self.k, self.mode);
        one(k1).times(one(k2)).scaled(gain_2)
    }
}

/// The second filter as it sounds now: itself, and where it goes.
#[derive(Debug, Clone, Copy)]
enum Second {
    /// After the first filter.
    Serial(Stage),
    /// Beside it, the two mixed at these gains (first, second).
    Parallel(Stage, [f64; 2]),
}

/// The second filter of `draft` with the LFOs at `time`; `None` when it is off.
fn second_filter(draft: &Object, (time, bpm): (f64, f64)) -> Option<Second> {
    let has_group = draft.get("filter2").is_some_and(|group| group.as_object().is_some());
    if !has_group || is_flagged(draft, "filter2") {
        return None;
    }
    let fc =
        number(draft, "filter2.freq").unwrap_or(FILTER2_FREQ_DEFAULT) + lfo_mod_on(draft, "filter2.freq", time, bpm);
    let q = number(draft, "filter2.Q").unwrap_or(FILTER2_Q_DEFAULT);
    let kind = text(draft, "filter2.type").unwrap_or(FILTER2_TYPE_DEFAULT);
    let stage = Stage::new(kind, fc.clamp(MIN_FILTER_FREQ, MAX_FILTER_FREQ), q, FilterSlope::Db12);
    if filter2_routing(text(draft, "filter2.routing")) == Filter2Routing::Serial {
        return Some(Second::Serial(stage));
    }
    let balance = number(draft, "filter2.balance").unwrap_or(FILTER2_BALANCE_DEFAULT)
        + lfo_mod_on(draft, "filter2.balance", time, bpm);
    Some(Second::Parallel(stage, balance_gains(balance)))
}

/// The response of the filters of `draft`, dB at `points + 1` frequencies
/// from 20 Hz to 20 kHz (log): the filter (the type, Q and slope of
/// `filter`, flat when bypassed) at cutoff `fc`, with the second filter
/// after it or mixed with it, as the LFOs move it at `time`.
#[must_use]
pub fn filters_response(
    draft: &Object,
    filter: &FilterNow,
    fc: f64,
    (time, bpm): (f64, f64),
    points: usize,
) -> Vec<f64> {
    let is_bypassed = is_flagged(draft, "filter");
    let first = Stage::new(&filter.kind, fc, filter.q, filter.slope);
    let second = second_filter(draft, (time, bpm));
    (0..=points)
        .map(|i| {
            let f = LOWEST_HZ * SPAN.powf(i as f64 / points.max(1) as f64);
            let one = if is_bypassed { Gain::ONE } else { first.at(f) };
            let gain = match second {
                None => one,
                Some(Second::Serial(stage)) => one.times(stage.at(f)),
                Some(Second::Parallel(stage, [g1, g2])) => one.scaled(g1).plus(stage.at(f).scaled(g2)),
            };
            gain_to_db(gain.magnitude().max(MIN_MAGNITUDE)).clamp(FLOOR_DB, CEILING_DB)
        })
        .collect()
}

/// The first filter of `draft` with the LFOs at `time`, and the band the
/// LFOs on its frequency sweep, around the cutoff they move; a value the
/// draft lacks plays as the voice plays it (the type's default,
/// `FILTER_TYPES[0]`, is the voice's: a test checks it).
#[must_use]
pub fn filter_now(draft: &Object, time: f64, bpm: f64) -> FilterNow {
    let base = SynthPatch::default();
    let freq_range = |f: f64| f.clamp(MIN_FILTER_FREQ, MAX_FILTER_FREQ);
    let q_range = |q: f64| q.clamp(MIN_SYNTH_Q, MAX_SYNTH_Q);
    let kind = text(draft, "filter.type").unwrap_or(FILTER_TYPES[0]).to_owned();
    let slope = number(draft, "filter.slope").map_or(base.filter_slope, FilterSlope::from_db_per_octave);
    let cutoff = freq_range(number(draft, "filter.freq").unwrap_or(base.filter_freq));
    let q = q_range(number(draft, "filter.Q").unwrap_or(base.filter_q));
    let q = q_range(q + lfo_mod_on(draft, "filter.Q", time, bpm));
    let swing = sweep(draft, "filter.freq");
    let band = (swing > 0.0).then(|| (freq_range(cutoff - swing), freq_range(cutoff + swing)));
    let cutoff = freq_range(cutoff + lfo_mod_on(draft, "filter.freq", time, bpm));
    FilterNow { kind, cutoff, q, slope, band }
}

/// How far the playing LFOs can move `path` either way, in its units: the
/// routes of one LFO add up, and the LFOs may peak together.
fn sweep(draft: &Object, path: &str) -> f64 {
    let depth: f64 = playing_lfos(draft)
        .map(|(_, source)| routes_of(draft, source).filter(|(target, _)| *target == path).map(|(_, a)| a).sum::<f64>())
        .map(f64::abs)
        .sum();
    depth * lfo_scale(path)
}

#[cfg(test)]
mod tests {
    use super::super::{defaults, set};
    use super::*;
    use ordrumbox_core::json::Value;

    /// The point of frequency `f`: 200 points span 3 decades from 20 Hz.
    fn at(f: f64) -> usize {
        (200.0 * (f / 20.0f64).log10() / 3.0).round() as usize
    }

    fn response(draft: &Object, kind: &str, q: f64, slope: FilterSlope) -> Vec<f64> {
        let filter = FilterNow { kind: kind.into(), cutoff: 1000.0, q, slope, band: None };
        filters_response(draft, &filter, filter.cutoff, (0.0, 120.0), 200)
    }

    #[test]
    fn the_default_type_is_the_voice_s() {
        assert_eq!(filter_mode(Some(FILTER_TYPES[0])), SynthPatch::default().filter_type);
    }

    #[test]
    fn one_filter_is_its_own_curve() {
        let d = defaults();
        let low = response(&d, "lowpass", 1.0, FilterSlope::Db12);
        assert!(low[0] > -1.0 && low[200] == FLOOR_DB);
        let high = response(&d, "highpass", 1.0, FilterSlope::Db12);
        assert!(high[0] == FLOOR_DB && high[200] > -1.0);
        let steep = response(&d, "lowpass", std::f64::consts::FRAC_1_SQRT_2, FilterSlope::Db24);
        assert!((steep[at(1000.0)] + 3.0).abs() < 0.5 && steep[at(2000.0)] < -23.0, "{}", steep[at(2000.0)]);
        let band = response(&d, "bandpass", 4.0, FilterSlope::Db12);
        assert!((band[at(1000.0)] - gain_to_db(4.0)).abs() < 0.5, "a bandpass peaks at its Q: {}", band[at(1000.0)]);
        let notch = response(&d, "notch", 1.0, FilterSlope::Db12);
        assert!(notch[0] > -1.0 && notch[200] > -1.0 && notch[at(1000.0)] < -20.0, "a notch, not a lowpass");
    }

    #[test]
    fn the_lfo_band_is_what_the_lfos_sweep_around_the_cutoff() {
        let mut d = defaults();
        set(&mut d, "filter.freq", Value::from(4000.0));
        set(&mut d, "lfo.freq", Value::from(1.0));
        for (n, amount) in [(1, 0.5), (2, 0.5)] {
            set(&mut d, &format!("matrix.source{n}"), Value::from("lfo1"));
            set(&mut d, &format!("matrix.target{n}"), Value::from("filter.freq"));
            set(&mut d, &format!("matrix.amount{n}"), Value::from(amount));
        }
        let swing = lfo_scale("filter.freq");
        let band = |time: f64| filter_now(&d, time, 120.0).band;
        // Two routes at half: a full swing either way, wherever the LFO stands.
        assert_eq!(band(0.0), Some((4000.0 - swing, 4000.0 + swing)));
        // The LFO's sine peaks half a cycle in.
        assert_eq!(band(0.5), band(0.0), "the band stays put as the LFO moves");
        let fc = filter_now(&d, 0.5, 120.0).cutoff;
        assert!((fc - (4000.0 + swing)).abs() < 1e-6, "at its crest, the cutoff at the band's edge: {fc}");
    }

    #[test]
    fn the_second_filter_follows_the_first_or_is_mixed_with_it() {
        let mut d = defaults();
        set(&mut d, "filter2.type", Value::from("highpass"));
        set(&mut d, "filter2.freq", Value::from(5000.0));
        // In series, a lowpass at 1 kHz then a highpass at 5 kHz: nothing gets through.
        let serial = response(&d, "lowpass", 0.7, FilterSlope::Db12);
        assert!(serial[at(100.0)] < -20.0 && serial[at(10_000.0)] < -10.0, "{serial:?}");
        // In parallel, both ends pass, the middle dips.
        set(&mut d, "filter2.routing", Value::from(crate::synth_preset::FILTER2_ROUTINGS[1]));
        let parallel = response(&d, "lowpass", 0.7, FilterSlope::Db12);
        assert!(parallel[at(100.0)] > -1.0 && parallel[at(15_000.0)] > -2.0, "{parallel:?}");
        assert!(parallel[at(2500.0)] < parallel[at(100.0)] - 3.0, "{parallel:?}");
        // The balance at an end: one filter alone.
        set(&mut d, "filter2.balance", Value::from(0.0));
        assert_eq!(
            response(&d, "lowpass", 0.7, FilterSlope::Db12),
            response(&defaults(), "lowpass", 0.7, FilterSlope::Db12)
        );
        // Bypassed, the second filter is gone.
        set(&mut d, "filter2.balance", Value::from(1.0));
        d.insert("bypassFilter2", Value::Bool(true));
        assert_eq!(
            response(&d, "lowpass", 0.7, FilterSlope::Db12),
            response(&defaults(), "lowpass", 0.7, FilterSlope::Db12)
        );
    }

    #[test]
    fn an_lfo_on_the_resonance_moves_it_up_at_its_crest() {
        let mut d = defaults();
        set(&mut d, "filter.Q", Value::from(4.0));
        set(&mut d, "lfo.freq", Value::from(1.0));
        set(&mut d, "matrix.source1", Value::from("lfo1"));
        set(&mut d, "matrix.target1", Value::from("filter.Q"));
        set(&mut d, "matrix.amount1", Value::from(0.1));
        let q = filter_now(&d, 0.5, 120.0).q;
        assert!((q - (4.0 + 0.1 * lfo_scale("filter.Q"))).abs() < 1e-6, "{q}");
    }
}

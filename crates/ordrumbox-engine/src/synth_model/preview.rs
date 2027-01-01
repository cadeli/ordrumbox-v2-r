//! What the synth editor plots and animates: what the LFOs add through the matrix, the scope
//! and the envelope (the filter curve: `filter_curve.rs`).

use ordrumbox_core::json::{Object, Value};
use ordrumbox_dsp::lfo::{self, Wave};
use ordrumbox_dsp::synth::SILENT;
use ordrumbox_dsp::synth::patch::SUB_OCTAVE_DEFAULT;
use ordrumbox_dsp::synth::{FM_ALGORITHM_MAX, SUB_OCTAVE_RANGE, WIDTH_MAX, WIDTH_MIN, fm_frequencies, ring, saturate};
use ordrumbox_dsp::{CENTS_PER_OCTAVE, SEMITONES_PER_OCTAVE};

use crate::synth_preset::{MASTER_VOLUME_DEFAULT, SUB_WAVES, sync_to_hz};

use super::{
    LFOS, OSCILLATORS, SUB_DIRECT, SUB_OCTAVE, default_value, get, is_flagged, is_osc2_synced, lfo_scale, number,
    routes_of, text,
};

/// The LFOs playing (not bypassed), each with the matrix source it is.
pub(super) fn playing_lfos(draft: &Object) -> impl Iterator<Item = (&Object, &'static str)> {
    LFOS.iter().filter(|lfo| !is_flagged(draft, lfo.group)).filter_map(|lfo| {
        let group = draft.get(lfo.group)?.as_object()?;
        Some((group, lfo.source))
    })
}

/// The value of `lfo` at `time` seconds, -1 to 1 (0 when stopped): tempo
/// sync wins over the frequency.
#[must_use]
pub fn lfo_value(lfo: &Object, time: f64, bpm: f64) -> f64 {
    let freq =
        sync_to_hz(lfo.get("sync"), bpm).unwrap_or_else(|| lfo.get("freq").and_then(Value::to_number).unwrap_or(0.0));
    if freq <= 0.0 {
        return 0.0;
    }
    let shape = lfo.get("wave").and_then(Value::as_str).and_then(Wave::named).filter(|w| Wave::LFO.contains(w));
    lfo::wave(time * freq, shape.unwrap_or_default())
}

/// The modulation the playing LFOs add to `path` at `time`, through the
/// lines of the matrix, in the units of `path`.
#[must_use]
pub fn lfo_mod_on(draft: &Object, path: &str, time: f64, bpm: f64) -> f64 {
    let scale = lfo_scale(path);
    if scale == 0.0 {
        return 0.0;
    }
    playing_lfos(draft)
        .map(|(lfo, source)| {
            let amount: f64 = routes_of(draft, source).filter(|(target, _)| *target == path).map(|(_, a)| a).sum();
            if amount == 0.0 { 0.0 } else { lfo_value(lfo, time, bpm) * amount * scale }
        })
        .sum()
}

/// Whether a line of the matrix sends a playing LFO somewhere.
#[must_use]
pub fn is_any_lfo_routed(draft: &Object) -> bool {
    playing_lfos(draft).any(|(_, source)| routes_of(draft, source).next().is_some())
}

/// Whether a line of the matrix sends a playing LFO to `path`.
#[must_use]
pub fn is_lfo_targeted(draft: &Object, path: &str) -> bool {
    playing_lfos(draft).any(|(_, source)| routes_of(draft, source).any(|(target, _)| target == path))
}

// ─── What the canvases plot ──────────────────────────────────────────────────

/// Two cycles of `wave` in `points` values (-1 to 1), as a picture of it: a
/// wave with a width at [`lfo::MIDDLE_WIDTH`] (a square high for half of each
/// cycle), a random wave holding a value per cycle.
#[must_use]
pub fn wave_shape(wave: &str, points: usize) -> Vec<f64> {
    let wave = Wave::named(wave).unwrap_or_default();
    let last = points.saturating_sub(1).max(1) as f64;
    (0..points)
        .map(|i| {
            let phase = 2.0 * i as f64 / last;
            let cycle = phase.floor().min(1.0);
            wave_at(wave, phase - cycle, cycle, lfo::MIDDLE_WIDTH)
        })
        .collect()
}

/// A wave's value at phase `p` (0–1) of cycle `cycle`, shaped by `width`
/// ([`ordrumbox_dsp::SynthPatch::osc_width`]).
fn wave_at(wave: Wave, p: f64, cycle: f64, width: f64) -> f64 {
    use std::f64::consts::PI;
    match wave {
        Wave::Sine => (2.0 * PI * p).sin(),
        Wave::Square => {
            if p < width {
                1.0
            } else {
                -1.0
            }
        }
        Wave::Sawtooth => 2.0 * p - 1.0,
        Wave::Triangle => 4.0 * (p - 0.5).abs() - 1.0,
        Wave::Random => lfo::sample_and_hold((cycle + p).floor()),
        Wave::Fold => (2.0 * PI * lfo::fold_phase((2.0 * PI * p).sin(), width)).sin(),
        Wave::Warp => (2.0 * PI * lfo::warp_phase(p, width)).sin(),
        Wave::Skew => lfo::skew(p, width),
        table => ordrumbox_dsp::synth::table_value(table, p, width),
    }
}

/// Move the three oscillators of the scope on by their `steps` (cycles a
/// point); oscillator 2 restarts with each cycle of oscillator 1 when `is_synced`.
fn advance(phase: &mut [f64; 3], cycle: &mut [f64; 3], steps: [f64; 3], is_synced: bool) {
    let mut osc1_began = false;
    for (i, step) in steps.into_iter().enumerate() {
        if i == 1 && is_synced && osc1_began && steps[0] > 0.0 {
            // As far into its new cycle as it got since oscillator 1 began its own.
            phase[1] = (phase[0] * step / steps[0]).rem_euclid(1.0);
            cycle[1] += 1.0;
            continue;
        }
        phase[i] += step;
        let whole = phase[i].floor();
        cycle[i] += whole;
        phase[i] -= whole;
        osc1_began = i == 0 && whole != 0.0;
    }
}

/// The cycles of oscillator 1 one of the sub-oscillator of `draft` lasts.
fn sub_cycles(draft: &Object) -> f64 {
    let octave = number(draft, SUB_OCTAVE).unwrap_or(SUB_OCTAVE_DEFAULT).round();
    (-octave.clamp(SUB_OCTAVE_RANGE.0, SUB_OCTAVE_RANGE.1)).exp2()
}

/// The wave of the sub-oscillator of `draft`: a sine unless it names one of [`SUB_WAVES`].
fn sub_wave(draft: &Object) -> Wave {
    let named = text(draft, "vco1.subWave").filter(|wave| SUB_WAVES.contains(wave)).and_then(Wave::named);
    named.unwrap_or_default()
}

/// The points of [`scope`].
pub const SCOPE_POINTS: usize = 1024;

/// Points of the scope: four cycles of the three
/// oscillators (those switched on) with their gains, octaves, semitones, detunes, FM, the sync and ring
/// modulation of oscillator 2, and sub, the drive's
/// saturation, scaled to the master volume. `time`: when (the LFOs). The FM,
/// the ring and the drive are the voice's own; a value the draft lacks
/// plays as the voice plays it.
#[must_use]
pub fn scope(draft: &Object, time: f64, bpm: f64) -> Vec<f64> {
    let modded = |path: &str| lfo_mod_on(draft, path, time, bpm);
    let vco = |group: &str, key: &str, default: f64| number(draft, &format!("{group}.{key}")).unwrap_or(default);
    // An oscillator's setting as the LFOs move it at `time`.
    let moved = |group: &str, key: &str, default: f64| vco(group, key, default) + modded(&format!("{group}.{key}"));
    let waves =
        OSCILLATORS.map(|group| text(draft, &format!("{group}.wave")).and_then(Wave::named).unwrap_or_default());
    let is_off = OSCILLATORS.map(|group| is_flagged(draft, group));
    let width = OSCILLATORS.map(|group| moved(group, "width", 0.5).clamp(WIDTH_MIN, WIDTH_MAX));
    let ratio = OSCILLATORS.map(|group| {
        let octave = moved(group, "octave", 0.0) + vco(group, "semitone", 0.0) / SEMITONES_PER_OCTAVE;
        octave.exp2() * (moved(group, "detune", 0.0) / CENTS_PER_OCTAVE).exp2()
    });
    let gain: Vec<f64> = OSCILLATORS
        .map(|group| moved(group, "gain", 0.0).clamp(0.0, 1.0))
        .into_iter()
        .zip(is_off)
        .map(|(gain, is_off)| if is_off { 0.0 } else { gain })
        .collect();
    // Oscillator 1 switched off takes its ring modulation and its sub-oscillator with it.
    let osc1_share = if is_off[0] { 0.0 } else { 1.0 };
    let ring_amount = osc1_share * (number(draft, "vco2.ring").unwrap_or(0.0) + modded("vco2.ring")).clamp(0.0, 1.0);
    let is_synced = is_osc2_synced(draft);
    let fm_amount = if is_flagged(draft, "fm") { 0.0 } else { number(draft, "fm.amount").unwrap_or(0.0) };
    // Rounded to a routing, as the voice does.
    let fm_algorithm = number(draft, super::FM_ALGORITHM).unwrap_or(0.0).round().clamp(0.0, FM_ALGORITHM_MAX);
    let sub_gain = osc1_share * number(draft, "subGain").unwrap_or(0.0);
    let sub_wave = sub_wave(draft);
    let drive = (number(draft, "filter.drive").unwrap_or(0.0) + modded("filter.drive")).clamp(0.0, 1.0);
    let base = 4.0 / SCOPE_POINTS as f64;
    let inc: Vec<f64> = ratio.iter().map(|r| base * r).collect();
    let start = OSCILLATORS.map(|group| vco("phase", group, 0.0).clamp(0.0, 1.0).rem_euclid(1.0));
    let (mut phase, mut cycle) = (start, [0.0f64; 3]);
    let sub_cycles = sub_cycles(draft);
    let is_sub_direct = get(draft, SUB_DIRECT).is_some_and(Value::is_true);
    let mut out = Vec::with_capacity(SCOPE_POINTS);
    for _ in 0..SCOPE_POINTS {
        let wave = |i: usize| if is_off[i] { 0.0 } else { wave_at(waves[i], phase[i], cycle[i], width[i]) };
        let increments = if fm_amount > SILENT {
            let (f1, f2) = fm_frequencies(fm_amount, fm_algorithm, (inc[0], inc[1]), [0, 1, 2].map(wave));
            [f1, f2, inc[2]]
        } else {
            [inc[0], inc[1], inc[2]]
        };
        advance(&mut phase, &mut cycle, increments, is_synced);
        let sub = if sub_gain > 0.0 {
            wave_at(sub_wave, (cycle[0] + phase[0] - start[0]).rem_euclid(sub_cycles) / sub_cycles, 0.0, 0.5) * sub_gain
        } else {
            0.0
        };
        let [o1, o2, o3] = [0, 1, 2].map(|i| wave_at(waves[i], phase[i], cycle[i], width[i]));
        let o2 = ring(o2, o1, ring_amount);
        let (driven_sub, direct_sub) = if is_sub_direct { (0.0, sub) } else { (sub, 0.0) };
        let sample = o1 * gain[0] + o2 * gain[1] + o3 * gain[2] + driven_sub;
        out.push(if drive > 0.0 { saturate(sample, drive) } else { sample } + direct_sub);
    }
    let peak = out.iter().fold(0.0f64, |m, s| m.max(s.abs()));
    let master = number(draft, "masterVolume").unwrap_or(MASTER_VOLUME_DEFAULT);
    if peak > 0.0 {
        for s in &mut out {
            *s = *s / peak * master;
        }
    }
    out
}

/// How long the plot of an envelope holds its sustain, in seconds.
const PLOTTED_SUSTAIN_SECONDS: f64 = 0.3;
/// The shortest length an envelope is plotted over, in seconds.
const MIN_PLOTTED_SECONDS: f64 = 0.5;

/// The plot of an envelope: its corners as (time in seconds, level 0–1),
/// from the start, through the attack, hold, decay, sustain and release, to the end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopePlot {
    pub corners: [(f64, f64); 6],
    /// The length plotted: the stages, the sustain held for a while, and at least a minimum.
    pub total_seconds: f64,
}

/// The plot of envelope `group` (`envelope`, `filterEnv`, `modEnvelope`): a
/// stage unset plays as its default (the filter envelope's, as the
/// envelope's: [`extra_value`]).
#[must_use]
pub fn envelope(draft: &Object, group: &str) -> EnvelopePlot {
    let v = |key: &str| {
        let path = format!("{group}.{key}");
        number(draft, &path).or_else(|| default_value(draft, &path)).unwrap_or(0.0)
    };
    let (a, h, d, s, r) = (v("attack"), v("hold"), v("decay"), v("sustain"), v("release"));
    let total = (a + h + d + PLOTTED_SUSTAIN_SECONDS + r).max(MIN_PLOTTED_SECONDS);
    EnvelopePlot {
        corners: [(0.0, 0.0), (a, 1.0), (a + h, 1.0), (a + h + d, s), (total - r, s), (total, 0.0)],
        total_seconds: total,
    }
}

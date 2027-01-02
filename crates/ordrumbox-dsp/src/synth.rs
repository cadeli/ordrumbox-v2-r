//! One synth note: three oscillators with FM and unison, a sub-oscillator, filtered
//! noise, drive, a TPT state-variable filter with its envelope (an ADSR of
//! its own, which may close it instead of opening it), a second filter, an
//! ADSR, a modulation envelope, a pitch envelope, ring modulation and hard
//! sync of oscillator 2 by oscillator 1, and two LFOs (each with a fade-in
//! and, if asked, restarted by each note) routed to any of their targets,
//! then equal-power pan.
//!
//! [`SynthVoice::start`] starts a note of a [`SynthPatch`],
//! [`SynthVoice::retrigger`] plays a note over one still sounding (mono and
//! legato: it may glide from its pitch) and [`SynthVoice::release_at`]
//! releases it. Starting, releasing and rendering never allocate.
//!
//! The sub-oscillator sounds an octave below oscillator 1 unless set to another, the pitch punch
//! reaches two octaves, FM follows the note and goes through zero, each note
//! has its own noise, and the filter opens up to 0.45 × the sample rate.

use crate::CENTS_PER_OCTAVE;
use crate::dc_blocker::{DcBlocker, dc_pole};
use crate::lfo::{self, Wave};
use crate::slope::FilterMode;
use crate::svf::{Svf, SvfCoeffs, tap, tap_weights};

mod cross_mod;
mod cycle;
mod drive;
mod envelope;
mod filter;
mod filter2;
mod filter_path;
mod modulation;
mod oscillator;
mod oversampling;
pub mod patch;
mod phase;
mod pitch_env;
mod retrigger;
mod sources;
mod sub;
mod unison;
mod warm_filter;
mod wavetable;

pub use cross_mod::ring;
use cross_mod::{Moved, cycle_starts, restart};
use cycle::sine_table;
pub use cycle::{WIDTH_MAX, WIDTH_MIN};
use drive::Drive;
pub use drive::saturate;
use envelope::{Envelope, FilterEnvelope, Segment};
use filter::{FilterStages, coefficients, cutoff_coefficient, octaves_towards};
use filter2::Filter2Stage;
pub use filter2::balance_gains;
pub use modulation::lfo_swing;
use modulation::{
    DETUNE_SLOTS, ENV_SLOTS, GAIN_SLOTS, Late, LateMods, MOD_ENV_SLOTS, Matrix, Mods, Slot, SourceValues, WIDTH_SLOTS,
    is_moved, is_targeted, modulated, modulated_adsr,
};
pub use oscillator::{FM_ALGORITHM_COUNT, FM_ALGORITHM_MAX, FM_DEVIATION, fm_frequencies, fm_modulators};
use oscillator::{
    LFSR_SEED, NOISE_SEED, WaveTables, lfsr_sample, lfsr_step, noise_sample, noise_seed, oscillator, phase_step,
    xorshift32,
};
use oversampling::Oversampler;
use patch::{Adsr, Filter2Routing, FilterEnvCurve, MatrixSource, MatrixTarget, NoiseMode, SynthLfo, SynthPatch};
use phase::{DECLICK_SECONDS, Declick};
pub use pitch_env::MAX_PITCH_ENV_SEMITONES;
use pitch_env::{PitchFall, fall_per_sample};
pub use retrigger::Retrigger;
pub use sub::SUB_OCTAVE_RANGE;
use sub::sub_cycles;
pub use unison::MAX_UNISON;
use unison::{Layer, layers, unison_oscillator};
use warm_filter::{WarmFilter, WarmStages};
use wavetable::wavetables;
pub use wavetable::{SAMPLED_LEVEL_STEP_DB, SampledFrames, SampledLevels, table_value};

/// Cents to a natural-log ratio.
const LN2_PER_CENT: f64 = std::f64::consts::LN_2 / CENTS_PER_OCTAVE;
/// A level, an amount or a depth at or below this does nothing: its stage is skipped.
pub const SILENT: f64 = 0.001;

/// `x` inside `lo`–`hi`, NaN giving `lo` (no panic, and no NaN into a
/// voice). Not `ordrumbox_core::num::clamp`, which keeps NaN for the edits to
/// refuse it.
#[inline]
fn within(x: f64, lo: f64, hi: f64) -> f64 {
    x.max(lo).min(hi)
}

/// The frequency ratio of a detune of `cents`.
#[inline]
fn cents_ratio(cents: f64) -> f64 {
    if cents == 0.0 { 1.0 } else { (cents * LN2_PER_CENT).exp() }
}

/// What a block of a note is rendered with: everything of the patch that no
/// sample changes, worked out once.
#[derive(Debug)]
struct Block<'a> {
    tables: WaveTables<'a>,
    sample_rate: f64,
    /// Phase step of the two LFOs, cycles per sample.
    lfo_steps: [f64; 2],
    /// Seconds each LFO takes to fade in from the note's start (0: none), and whether one does.
    lfo_delays: [f64; 2],
    has_lfo_delay: bool,
    /// The share of a glide's offset a sample keeps.
    glide_fall: f64,
    filter2: Option<Filter2Stage>,
    /// Whether the modulation envelope runs: the matrix reads it, and it is not bypassed.
    runs_mod_env: bool,
    /// Whether a route of the matrix moves a late value ([`modulation::Late`]).
    has_late: bool,
    matrix: Matrix,
    /// The wave of each LFO the matrix reads; `None` when it is not read, stopped or bypassed.
    matrix_lfo_waves: [Option<Wave>; 2],
    filter_mode: FilterMode,
    filter_weights: [f64; 3],
    is_steep: bool,
    /// The filter's Q, and its stages' coefficients, while nothing modulates it.
    q: f64,
    filter_stages: FilterStages,
    /// The same for the warm filter; `None` when the filter is clean.
    warm_stages: Option<WarmStages>,
    /// Width of each oscillator ([`patch::SynthPatch::osc_width`]), within what the band-limiting allows.
    widths: [f64; 3],
    /// Whether the pitch envelope runs: it has an offset, or something may give it one.
    has_pitch_env: bool,
    /// The share of the pitch envelope's offset a sample keeps, while nothing modulates its decay.
    pitch_fall: f64,
    /// Whether oscillator 2 may be ring-modulated: it is, or something may make it so.
    has_ring: bool,
    /// Whether oscillator 2 is hard-synced to oscillator 1.
    is_synced: bool,
    noise_mode: NoiseMode,
    /// Shift register steps a sample, 0–1.
    noise_step: f64,
    noise_weights: [f64; 3],
    /// The noise filter's coefficients while nothing modulates it.
    noise_coefficients: SvfCoeffs,
    /// The frequency ratio of each oscillator's detune while nothing modulates it.
    detune_ratios: [f64; 3],
    /// Whether the matrix has a route: without one, every slot stays 0 for the whole block.
    has_matrix: bool,
    /// The amplitude and modulation envelopes while the matrix has no route.
    envelope: Adsr,
    mod_envelope: Adsr,
    pan_left: f64,
    pan_right: f64,
    /// The layers of each oscillator and how many are used.
    layers: [Layer; MAX_UNISON],
    layer_count: usize,
    /// Whether the layers differ from one side to the other: the left and
    /// right channels are then filtered apart.
    is_stereo: bool,
    /// The drive while nothing modulates it, and the DC blocker's pole after it.
    drive: Drive,
    dc_pole: f64,
    /// Whether the drive runs at a higher rate: for the whole block, driven or
    /// not at each sample, as it comes a few samples late.
    is_oversampled: bool,
    /// The cycles of oscillator 1 one of the sub-oscillator lasts.
    sub_cycles: f64,
    /// The share of a cycle of the sub-oscillator one of oscillator 1 is.
    sub_share: f64,
    /// The share a sample keeps of the step a restart of the cycles leaves.
    declick_fall: f64,
}

/// The wave of each LFO of `p` that `matrix` reads; `None` for one not read, stopped or bypassed.
fn matrix_lfo_waves(p: &SynthPatch, matrix: &Matrix) -> [Option<Wave>; 2] {
    let lfo_wave = |lfo: &SynthLfo, is_bypassed: bool, source| {
        (matrix.reads(source) && !is_bypassed && lfo.freq > 0.0).then_some(lfo.wave)
    };
    [lfo_wave(&p.lfo1, p.bypass.lfo1, MatrixSource::Lfo1), lfo_wave(&p.lfo2, p.bypass.lfo2, MatrixSource::Lfo2)]
}

impl<'a> Block<'a> {
    fn new(p: &SynthPatch, sample_rate: f64, source: &'a [f32]) -> Self {
        let (pan_left, pan_right) = crate::equal_power_pan(within(p.pan, -1.0, 1.0));
        let q = within(p.filter_q, crate::MIN_SYNTH_Q, crate::MAX_SYNTH_Q);
        let layer_count = p.unison_count.clamp(1, MAX_UNISON);
        let matrix = Matrix::new(&p.matrix);
        let matrix_lfo_waves = matrix_lfo_waves(p, &matrix);
        let sub_cycles = sub_cycles(p.sub_octave);
        let lfo_delays = [p.lfo1.delay_seconds.max(0.0), p.lfo2.delay_seconds.max(0.0)];
        let at_rest = Mods::default();
        Self {
            tables: WaveTables { sine: sine_table(), bank: wavetables(), source },
            sample_rate,
            lfo_steps: [p.lfo1.freq / sample_rate, p.lfo2.freq / sample_rate],
            lfo_delays,
            has_lfo_delay: lfo_delays.iter().any(|delay| *delay > 0.0),
            glide_fall: fall_per_sample(p.glide_seconds, sample_rate),
            filter2: p.filter2.map(|filter| Filter2Stage::new(&filter, sample_rate)),
            runs_mod_env: matrix.reads(MatrixSource::ModEnvelope) && !p.bypass.mod_env,
            has_late: matrix.has_late(),
            has_matrix: !matrix.is_empty(),
            matrix,
            matrix_lfo_waves,
            filter_mode: p.filter_type,
            filter_weights: tap_weights(p.filter_type),
            is_steep: p.filter_slope.is_steep(),
            q,
            filter_stages: FilterStages::new(
                cutoff_coefficient(p.filter_freq, sample_rate),
                1.0 / q,
                p.filter_type,
                p.filter_slope.is_steep(),
            ),
            warm_stages: p.is_filter_warm.then(|| {
                let weights = tap_weights(p.filter_type);
                WarmStages::new(p.filter_freq, q, p.filter_type, weights, p.filter_slope.is_steep(), sample_rate)
            }),
            widths: p.osc_width.map(|width| within(width, WIDTH_MIN, WIDTH_MAX)),
            has_pitch_env: !p.bypass.pitch_env
                && (p.pitch_env.amount != 0.0 || is_targeted(p, MatrixTarget::PitchEnvAmount)),
            pitch_fall: fall_per_sample(p.pitch_env.decay, sample_rate),
            has_ring: !p.bypass.osc[0] && (p.ring > 0.0 || is_targeted(p, MatrixTarget::Osc2Ring)),
            is_synced: p.is_osc2_synced,
            noise_mode: p.noise_mode,
            noise_step: within(p.noise_rate / sample_rate, 0.0, 1.0),
            noise_weights: tap_weights(p.noise_filter_type),
            noise_coefficients: coefficients(
                cutoff_coefficient(p.noise_filter_freq, sample_rate),
                1.0 / within(p.noise_filter_q, crate::MIN_SYNTH_Q, crate::MAX_SYNTH_Q),
            ),
            detune_ratios: p.osc_detune.map(cents_ratio),
            envelope: modulated_adsr(&at_rest, p.envelope, ENV_SLOTS),
            mod_envelope: modulated_adsr(&at_rest, p.mod_envelope, MOD_ENV_SLOTS),
            pan_left,
            pan_right,
            layers: layers(layer_count, p.unison_detune, p.unison_spread),
            layer_count,
            is_stereo: layer_count > 1 && p.unison_spread > SILENT,
            drive: Drive::new(p.drive),
            dc_pole: dc_pole(sample_rate),
            is_oversampled: oversampling::is_useful(sample_rate)
                && (p.drive > 0.0 || is_targeted(p, MatrixTarget::Drive)),
            sub_cycles,
            sub_share: 1.0 / sub_cycles,
            declick_fall: fall_per_sample(DECLICK_SECONDS, sample_rate),
        }
    }
}

/// One playing synth note.
#[derive(Debug, Clone)]
pub struct SynthVoice {
    is_active: bool,
    track: usize,
    serial: u64,
    patch: SynthPatch,
    /// When the note was triggered, seconds on the engine clock (read only
    /// while the voice is active).
    start_time: f64,
    /// When the note is released, seconds on the same clock; `None` until
    /// a release is set.
    release_time: Option<f64>,
    /// When the note playing started, seconds on the engine clock: the
    /// voice's start, or a later note played over it (mono).
    note_start: f64,
    /// The glide from the pitch of the note before: what is left of it, and its offset at the start, semitones.
    glide: PitchFall,
    glide_semitones: f64,
    /// Phase and cycle count of each layer of each oscillator; layer 0 is on the pitch.
    phase: [[f64; MAX_UNISON]; 3],
    osc_cycle: [[f64; MAX_UNISON]; 3],
    rng: u32,
    /// The width of each oscillator for the sample being worked out.
    width: [f64; 3],
    pitch_fall: PitchFall,
    /// The shift register of the console noise, and how far its next step is, 0–1.
    lfsr: u16,
    lfsr_phase: f64,
    /// The last value the noise generator gave, held between two register steps.
    noise_held: f64,
    /// What the matrix's sources read that a sample does not work out: the
    /// envelopes' last levels, and the value drawn for the note.
    sources: SourceValues,
    lfo_phase: [f64; 2],
    is_lfo_seeded: bool,
    filter: Svf,
    /// The first filter's second stage (24 dB/oct only).
    filter_steep: Svf,
    /// The same two stages for the right channel, when the layers are spread.
    filter_right: Svf,
    filter_steep_right: Svf,
    /// The warm filter, left and right: it plays instead of the four stages above.
    warm_filters: [WarmFilter; 2],
    noise_filter: Svf,
    env: Envelope,
    filter_env: FilterEnvelope,
    /// The filter envelope when it has an ADSR of its own.
    filter_adsr: Envelope,
    /// The second filter, left and right.
    filter2: Svf,
    filter2_right: Svf,
    mod_env: Envelope,
    /// After the drive's second stage, left and right.
    dc_blockers: [DcBlocker; 2],
    /// The drive's higher rates, left and right.
    oversamplers: [Oversampler; 2],
    /// What a restart of the oscillators' cycles leaves to fade out.
    declick: Declick,
}

impl Default for SynthVoice {
    fn default() -> Self {
        // Built here, not on the audio thread.
        sine_table();
        wavetables();
        Self {
            is_active: false,
            track: 0,
            serial: 0,
            patch: SynthPatch::default(),
            start_time: 0.0,
            release_time: None,
            note_start: 0.0,
            glide: PitchFall::START,
            glide_semitones: 0.0,
            phase: [[0.0; MAX_UNISON]; 3],
            osc_cycle: [[0.0; MAX_UNISON]; 3],
            rng: NOISE_SEED,
            width: [0.5; 3],
            pitch_fall: PitchFall::START,
            lfsr: LFSR_SEED,
            lfsr_phase: 0.0,
            noise_held: 0.0,
            sources: SourceValues::default(),
            lfo_phase: [0.0; 2],
            is_lfo_seeded: false,
            filter: Svf::default(),
            filter_steep: Svf::default(),
            filter_right: Svf::default(),
            filter_steep_right: Svf::default(),
            warm_filters: [WarmFilter::default(); 2],
            noise_filter: Svf::default(),
            env: Envelope::new(Segment::Idle),
            filter_env: FilterEnvelope::new(Segment::Idle),
            filter_adsr: Envelope::new(Segment::Idle),
            filter2: Svf::default(),
            filter2_right: Svf::default(),
            mod_env: Envelope::new(Segment::Idle),
            dc_blockers: [DcBlocker::default(); 2],
            oversamplers: [Oversampler::default(); 2],
            declick: Declick::default(),
        }
    }
}

impl SynthVoice {
    /// Whether the voice is playing (an idle one is a free slot).
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.is_active
    }

    /// The track the voice plays for.
    #[must_use]
    pub fn track(&self) -> usize {
        self.track
    }

    /// The order the voice started in: the lowest is the oldest.
    #[must_use]
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// Start a note at `start_time` (seconds on the clock [`Self::render`]
    /// is given), on a fresh voice.
    pub fn start(&mut self, patch: &SynthPatch, track: usize, start_time: f64, serial: u64) {
        *self = Self {
            is_active: true,
            track,
            serial,
            patch: *patch,
            start_time,
            note_start: start_time,
            rng: noise_seed(serial),
            sources: SourceValues::drawn_for(patch, serial, SourceValues::default()),
            env: Envelope::new(Segment::Attack),
            filter_env: FilterEnvelope::new(Segment::Attack),
            filter_adsr: Envelope::new(Segment::Attack),
            mod_env: Envelope::new(Segment::Attack),
            ..Self::default()
        };
        self.start_cycles(patch, serial);
    }

    /// Release the note at `time` (seconds, same clock), replacing any release
    /// already set.
    pub fn release_at(&mut self, time: f64) {
        if self.is_active {
            self.release_time = Some(time);
        }
    }

    /// Stop now (a PANIC): the voice makes no sound from the next block on.
    pub fn silence(&mut self) {
        self.is_active = false;
    }

    /// ADD the next `left.len()` frames to `left`/`right`; `first_frame` is
    /// the clock position of the first one (in frames at `sample_rate`).
    /// The random wave of the oscillators holds frames of `source`, one a
    /// cycle; with no frame, it draws pseudo-random values.
    pub fn render(&mut self, sample_rate: f32, first_frame: u64, source: &[f32], left: &mut [f32], right: &mut [f32]) {
        if !self.is_active {
            return;
        }
        let patch = self.patch;
        let block = Block::new(&patch, f64::from(sample_rate), source);
        let mut mods = Mods::default();
        for (i, (out_left, out_right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let time = (first_frame + i as u64) as f64 / block.sample_rate;
            let t = time - self.start_time;
            if t < 0.0 {
                continue;
            }
            self.step_lfos(&patch, &block, time);
            if block.has_matrix {
                block.matrix.apply(&self.sources, &mut mods);
            }
            let y = self.sample(&patch, &block, &mods, time, t);
            *out_left += (y[0] * block.pan_left) as f32;
            *out_right += (y[1] * block.pan_right) as f32;
        }
        if self.env.is_idle() {
            self.is_active = false;
        }
    }

    /// Move the LFOs on by a sample and set the values the matrix reads of
    /// them, faded in over their delay.
    #[inline]
    fn step_lfos(&mut self, p: &SynthPatch, b: &Block, time: f64) {
        if self.is_lfo_seeded {
            self.lfo_phase[0] += b.lfo_steps[0];
            self.lfo_phase[1] += b.lfo_steps[1];
        } else {
            // On the engine clock, unless the LFO starts with each note.
            let since_note = time - self.note_start;
            let seed = |lfo: &SynthLfo| if lfo.is_retriggered { since_note * lfo.freq } else { time * lfo.freq };
            self.lfo_phase = [seed(&p.lfo1), seed(&p.lfo2)];
            self.is_lfo_seeded = true;
        }
        for ((wave, phase), value) in b.matrix_lfo_waves.iter().zip(self.lfo_phase).zip(&mut self.sources.lfo) {
            *value = wave.map_or(0.0, |wave| lfo::wave(phase, wave));
        }
        if b.has_lfo_delay {
            let since_note = time - self.note_start;
            for (value, delay) in self.sources.lfo.iter_mut().zip(b.lfo_delays) {
                if delay > 0.0 {
                    *value *= within(since_note / delay, 0.0, 1.0);
                }
            }
        }
    }

    /// Whether the voice plays a note not yet released at `time` (seconds on the engine clock).
    #[must_use]
    pub fn is_held(&self, time: f64) -> bool {
        self.is_active && !self.is_released(time)
    }

    /// Whether the note's release has come at `time`.
    #[inline]
    fn is_released(&self, time: f64) -> bool {
        self.release_time.is_some_and(|release| time >= release)
    }

    /// The left and right samples at `time`, `t` seconds into the note, before the pan.
    #[inline]
    fn sample(&mut self, p: &SynthPatch, b: &Block, mods: &Mods, time: f64, t: f64) -> [f64; 2] {
        let env = if b.has_matrix { modulated_adsr(mods, p.envelope, ENV_SLOTS) } else { b.envelope };
        self.step_mod_env(p, b, mods, time, t);
        // After the modulation envelope: the late values read it as it is now.
        let late = if b.has_late { b.matrix.late(&self.sources) } else { LateMods::default() };
        let filter_open = late[Late::FilterOpen];
        let filter_env_amount = modulated(mods, p.filter_env_amount, Slot::FilterEnvAmount).max(0.0);
        let opening = filter_path::Opening { envelope_amount: filter_env_amount, open: filter_open };
        let cutoff = self.cutoff(p, mods, &env, opening, filter_path::NoteClock { time, since_start: t });

        let mut gains = [0.0; 3];
        for ((gain, base), slot) in gains.iter_mut().zip(p.osc_gain).zip(GAIN_SLOTS) {
            *gain = within(modulated(mods, base, slot), 0.0, 1.0);
        }
        self.width = osc_widths(b, mods, p.osc_width);
        let mut bend = if b.has_pitch_env { self.pitch_env_ratio(p, b, mods) } else { 1.0 };
        if self.glide_semitones != 0.0 {
            bend *= self.glide.step(self.glide_semitones, b.glide_fall);
            if self.glide.left() == 0.0 {
                self.glide_semitones = 0.0;
            }
        }
        let frequencies = self.frequencies(p, b, mods, &mut gains, sources::Bend { late: &late, ratio: bend });
        // After the matrix and the shape, which may raise a gain: off stays silent.
        for (gain, is_off) in gains.iter_mut().zip(p.bypass.osc) {
            if is_off {
                *gain = 0.0;
            }
        }
        let oscillators = self.oscillators(p, b, mods, frequencies, gains);
        let noise_mix = Self::noise_mix(p, mods);
        let noise = self.noise(p, b, mods, noise_mix);
        let oscillator_mix = 1.0 - noise_mix;
        let (filtered_noise, direct_noise) = if p.is_noise_direct { (0.0, noise) } else { (noise, 0.0) };
        let mut dry = oscillators.map(|side| side * oscillator_mix + filtered_noise);

        let amount = within(modulated(mods, p.drive, Slot::Drive), 0.0, 1.0);
        let is_driven = amount > 0.0 || b.is_oversampled;
        // Worked out again only while something moves the drive.
        let drive = if is_moved(mods, Slot::Drive) { Drive::new(amount) } else { b.drive };
        if is_driven {
            dry = self.drive_pre(b, &drive, dry);
        }

        let is_env_swept = !p.bypass.filter_env && filter_env_amount > SILENT && self.is_filter_env_running(p);
        let is_swept = is_env_swept || filter_open.abs() > SILENT;
        let filtered = if p.bypass.filter { dry } else { self.filter(b, mods, dry, cutoff, is_swept) };
        let mut filtered = match &b.filter2 {
            Some(stage) => self.filter_2nd(b, mods, stage, filtered, dry),
            None => filtered,
        };
        if is_driven {
            filtered = self.drive_post(b, &drive, filtered);
        }
        if p.is_sub_direct {
            let sub = self.sub(p, b, mods, frequencies[0]);
            filtered = filtered.map(|side| side + sub);
        }
        if p.is_noise_direct {
            filtered = filtered.map(|side| side + direct_noise);
        }

        let gain = self.gain(p, mods, env, time, t);
        let out = [filtered[0] * gain, filtered[1] * gain];
        if p.is_phase_restarted { self.declick.apply(out, b.declick_fall) } else { out }
    }

    /// The gain of this sample: the amplitude envelope, moved on by a sample, and the volume.
    #[inline]
    fn gain(&mut self, p: &SynthPatch, mods: &Mods, env: Adsr, time: f64, t: f64) -> f64 {
        if self.is_released(time) {
            self.env.release(t);
        }
        let peak = p.peak;
        let level = self.env.step(t, env, p.hold_seconds, peak, |norm| peak * norm * norm);
        if peak > 0.0 {
            self.sources.envelope = level / peak;
        }
        let volume = modulated(mods, p.volume, Slot::Volume).max(0.0);
        (if p.bypass.env { 1.0 } else { level }) * volume
    }

    /// Move the modulation envelope on by a sample, when the matrix reads it,
    /// and set the value it reads (0–1).
    #[inline]
    fn step_mod_env(&mut self, p: &SynthPatch, b: &Block, mods: &Mods, time: f64, t: f64) {
        if !b.runs_mod_env {
            return;
        }
        if self.is_released(time) {
            self.mod_env.release(t);
        }
        let adsr = if b.has_matrix { modulated_adsr(mods, p.mod_envelope, MOD_ENV_SLOTS) } else { b.mod_envelope };
        let level = self.mod_env.step(t, adsr, 0.0, 1.0, |norm| norm);
        self.sources.mod_envelope = level;
    }
}

/// The oscillators' widths of this sample: the block's, unless an LFO or the matrix moves one.
#[inline]
fn osc_widths(b: &Block, mods: &Mods, base: [f64; 3]) -> [f64; 3] {
    if !WIDTH_SLOTS.iter().any(|&slot| is_moved(mods, slot)) {
        return b.widths;
    }
    std::array::from_fn(|n| within(modulated(mods, base[n], WIDTH_SLOTS[n]), WIDTH_MIN, WIDTH_MAX))
}

#[cfg(test)]
mod tests;

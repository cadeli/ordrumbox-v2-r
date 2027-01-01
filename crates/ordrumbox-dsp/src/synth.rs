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
mod tests {
    use std::f64::consts::TAU;

    use super::patch::{MATRIX_SIZE, MatrixRoute, MatrixTarget, SynthBypass};
    use super::*;
    use crate::slope::FilterSlope;
    use ordrumbox_test_support::peak;

    /// The left side of `frames` frames of `voice` from the start of the clock.
    fn render(voice: &mut SynthVoice, frames: usize) -> Vec<f32> {
        render_from(voice, 0, frames)
    }

    /// The left side of `frames` frames of `voice` from clock frame `first_frame`.
    fn render_from(voice: &mut SynthVoice, first_frame: u64, frames: usize) -> Vec<f32> {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        voice.render(48_000.0, first_frame, &[], &mut l, &mut r);
        l
    }

    /// No filter and no amplitude envelope: the oscillators as they are.
    fn raw_bypass() -> SynthBypass {
        SynthBypass { filter: true, env: true, ..SynthBypass::default() }
    }

    #[test]
    fn a_value_not_a_number_takes_the_low_bound() {
        assert_eq!([f64::NAN, -1.0, 0.5, 7.0].map(|x| within(x, 0.0, 1.0)), [0.0, 0.0, 0.5, 1.0]);
    }

    #[test]
    fn note_starts_on_time_and_ends_after_its_release() {
        let mut voice = SynthVoice::default();
        let patch = SynthPatch { volume: 1.0, ..SynthPatch::default() };
        voice.start(&patch, 3, 100.0 / 48_000.0, 7);
        voice.release_at(0.05);
        assert!(voice.is_active() && voice.track() == 3 && voice.serial() == 7);
        let out = render(&mut voice, 48_000 / 4);
        assert!(out[..100].iter().all(|&s| s == 0.0));
        assert!(out[100..2400].iter().any(|s| s.abs() > 0.01));
        // Release 0.1 s from 0.05 s: silent from 0.15 s.
        assert!(out[7300..].iter().all(|&s| s == 0.0));
        assert!(!voice.is_active());
    }

    #[test]
    fn a_hold_keeps_the_peak_before_the_decay() {
        let envelope = Adsr { attack: 0.003, decay: 0.1, sustain: 0.0, release: 0.01 };
        let bypass = SynthBypass { filter: true, ..SynthBypass::default() };
        // The peaks of a note over 10 ms from 3 ms, then from 23 ms.
        let peaks = |hold_seconds: f64| {
            let patch = SynthPatch { envelope, hold_seconds, bypass, ..SynthPatch::default() };
            let mut voice = SynthVoice::default();
            voice.start(&patch, 0, 0.0, 1);
            let out = render(&mut voice, 7_200);
            (peak(&out[144..624]), peak(&out[1_104..1_584]), peak(&out[6_200..]))
        };
        let (plain, held) = (peaks(0.0), peaks(0.03));
        assert!(held.1 > 0.99 * held.0, "held at its peak: {held:?}");
        assert!(plain.1 < 0.6 * held.1, "without one, already falling: {plain:?}");
        assert!(held.2 < 0.01 * held.0, "then it falls: {held:?}");
    }

    #[test]
    fn a_direct_noise_ignores_the_filters_and_the_drive() {
        let noise = |is_noise_direct: bool, filter_freq: f64, drive: f64| {
            let patch = SynthPatch {
                noise_mix: 1.0,
                noise_filter_type: FilterMode::Highpass,
                is_noise_direct,
                filter_freq,
                drive,
                ..SynthPatch::default()
            };
            let mut voice = SynthVoice::default();
            voice.start(&patch, 0, 0.0, 1);
            render(&mut voice, 4_800)
        };
        assert_eq!(noise(true, 100.0, 1.0), noise(true, 20_000.0, 0.0));
        assert!(
            peak(&noise(false, 100.0, 0.0)) < 0.1 * peak(&noise(true, 100.0, 0.0)),
            "through the filter, it is cut"
        );
    }

    #[test]
    fn a_release_at_time_zero_is_taken() {
        let mut voice = SynthVoice::default();
        let patch = SynthPatch { volume: 1.0, ..SynthPatch::default() };
        voice.start(&patch, 0, 0.0, 1);
        voice.release_at(0.0);
        assert!(!voice.is_held(0.0));
        // Released at once: silent once the release (0.1 s) is over.
        let out = render(&mut voice, 48_000 / 4);
        assert!(out[5_000..].iter().all(|&s| s == 0.0));
        assert!(!voice.is_active());
    }

    /// A held note of `patch` at 100 Hz, with no filter and no envelope, from
    /// its start. Oscillators not set are silent.
    fn held(patch: SynthPatch, frames: usize) -> Vec<f32> {
        let mut voice = SynthVoice::default();
        let bypass = SynthBypass { filter: true, env: true, ..patch.bypass };
        let base = SynthPatch { osc_freq: [100.0; 3], volume: 1.0, bypass, ..patch };
        voice.start(&base, 0, 0.0, 1);
        render(&mut voice, frames)
    }

    /// Strength of `freq` in `signal` at 48 kHz.
    fn tone_level(signal: &[f32], freq: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &x) in signal.iter().enumerate() {
            let phase = TAU * freq * i as f64 / 48_000.0;
            re += f64::from(x) * phase.cos();
            im += f64::from(x) * phase.sin();
        }
        (re * re + im * im).sqrt() / signal.len() as f64
    }

    /// Rising zero crossings of `signal`.
    fn cycles(signal: &[f32]) -> usize {
        signal.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count()
    }

    #[test]
    fn the_pitch_envelope_starts_off_the_note_and_falls_back_to_it() {
        let swept = |amount: f64| {
            let pitch_env = super::patch::PitchEnv { amount, decay: 0.05 };
            held(SynthPatch { osc_gain: [1.0, 0.0, 0.0], pitch_env, ..SynthPatch::default() }, 24_000)
        };
        let (up, down, plain) = (swept(24.0), swept(-12.0), swept(0.0));
        // The first cycle ends after 480 samples at 100 Hz, sooner from above, later from below.
        let first_cycle = |out: &[f32]| out.windows(2).position(|pair| pair[0] < 0.0 && pair[1] >= 0.0);
        let (up_end, down_end) = (first_cycle(&up).unwrap(), first_cycle(&down).unwrap());
        assert!(up_end < 200 && down_end > 600 && first_cycle(&plain) == Some(479), "{up_end} {down_end}");
        // Back on the note: 20 cycles in the last 0.2 s, one more or less by where its phase stands.
        assert!(cycles(&up[14_400..]).abs_diff(cycles(&plain[14_400..])) <= 1);
    }

    #[test]
    fn a_bypassed_pitch_envelope_ignores_the_matrix() {
        let route = MatrixRoute { source: MatrixSource::Velocity, target: MatrixTarget::PitchEnvAmount, amount: 1.0 };
        let pitch_env = super::patch::PitchEnv { amount: 0.0, decay: 0.05 };
        let patch = SynthPatch { velocity: 1.0, pitch_env, ..routed(route) };
        let plain = held(SynthPatch { matrix: [MatrixRoute::default(); MATRIX_SIZE], ..patch }, 4_800);
        assert_ne!(held(patch, 4_800), plain, "the route sweeps the pitch");
        let bypass = SynthBypass { pitch_env: true, ..SynthBypass::default() };
        assert_eq!(held(SynthPatch { bypass, ..patch }, 4_800), plain);
        // Nor its own amount: the patch keeps it for when it is switched back on.
        let own = super::patch::PitchEnv { amount: 12.0, ..pitch_env };
        assert_eq!(held(SynthPatch { bypass, pitch_env: own, ..patch }, 4_800), plain);
    }

    /// Oscillator 2 alone, a sawtooth 17 semitones above oscillator 1 (100 Hz).
    fn osc2_saw(is_osc2_synced: bool, unison_count: usize) -> Vec<f32> {
        let patch = SynthPatch {
            osc_gain: [0.0, 1.0, 0.0],
            osc_wave: [Wave::Sine, Wave::Sawtooth, Wave::Sine],
            osc_detune: [0.0, 1700.0, 0.0],
            is_osc2_synced,
            unison_count,
            unison_detune: 20.0,
            ..SynthPatch::default()
        };
        held(patch, 4800)
    }

    #[test]
    fn a_synced_oscillator_2_repeats_with_oscillator_1() {
        // One cycle of oscillator 1 at 100 Hz is 480 samples.
        let largest_gap =
            |out: &[f32]| out[480..4320].iter().zip(&out[960..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(largest_gap(&osc2_saw(true, 1)) < 0.05, "{}", largest_gap(&osc2_saw(true, 1)));
        assert!(largest_gap(&osc2_saw(false, 1)) > 0.5);
        let layered = osc2_saw(true, 4);
        assert!(layered.iter().all(|s| s.is_finite()) && layered.iter().any(|s| s.abs() > 0.1));
    }

    #[test]
    fn ring_modulation_leaves_the_sum_and_difference() {
        let ring_of = |ring: f64| {
            let patch = SynthPatch {
                osc_gain: [0.0, 1.0, 0.0],
                // Oscillator 2 at 300 Hz.
                osc_detune: [0.0, 1200.0 * 3.0_f64.log2(), 0.0],
                ring,
                ..SynthPatch::default()
            };
            let out = held(patch, 48_000);
            [200.0, 300.0, 400.0].map(|freq| tone_level(&out, freq))
        };
        let (plain, ringed) = (ring_of(0.0), ring_of(1.0));
        assert!(plain[1] > 0.3 && plain[0] < 0.01, "{plain:?}");
        // sin(a) sin(b) = (cos(a - b) - cos(a + b)) / 2.
        assert!(ringed[1] < 0.01 && ringed[0] > 0.08 && ringed[2] > 0.08, "{ringed:?}");
    }

    #[test]
    fn a_24_db_lowpass_falls_12_db_per_octave_faster() {
        let saw = |filter_slope: FilterSlope| {
            let mut voice = SynthVoice::default();
            let patch = SynthPatch {
                osc_freq: [100.0; 3],
                osc_gain: [1.0, 0.0, 0.0],
                osc_wave: [Wave::Sawtooth; 3],
                filter_freq: 1_000.0,
                filter_slope,
                volume: 1.0,
                bypass: SynthBypass { env: true, ..SynthBypass::default() },
                ..SynthPatch::default()
            };
            voice.start(&patch, 0, 0.0, 1);
            let out = render(&mut voice, 48_000);
            [2_000.0, 4_000.0].map(|f| 20.0 * tone_level(&out[24_000..], f).log10())
        };
        let (one, two) = (saw(FilterSlope::Db12), saw(FilterSlope::Db24));
        let extra = (one[1] - two[1]) - (one[0] - two[0]);
        assert!((extra - 12.0).abs() < 2.0, "{one:?} {two:?}");
    }

    #[test]
    fn an_oscillator_switched_off_is_not_heard_and_modulates_nothing() {
        let fm = SynthPatch { osc_gain: [1.0, 0.0, 0.0], fm_amount: 1.0, ..SynthPatch::default() };
        let plain = held(SynthPatch { fm_amount: 0.0, ..fm }, 4_800);
        assert_ne!(held(fm, 4_800), plain, "silent, oscillator 2 modulates");
        let off = SynthBypass { osc: [false, true, false], ..SynthBypass::default() };
        assert_eq!(held(SynthPatch { bypass: off, ..fm }, 4_800), plain);
        assert_eq!(
            held(SynthPatch { osc_gain: [1.0; 3], bypass: off, ..fm }, 4_800),
            held(SynthPatch { osc_gain: [1.0, 0.0, 1.0], fm_amount: 0.0, ..fm }, 4_800)
        );
        let first_off = SynthBypass { osc: [true, false, false], ..SynthBypass::default() };
        let sub = SynthPatch { osc_gain: [1.0, 0.0, 0.0], sub_gain: 1.0, bypass: first_off, ..SynthPatch::default() };
        assert!(held(sub, 4_800).iter().all(|s| *s == 0.0), "oscillator 1 takes its sub-oscillator with it");
    }

    #[test]
    fn the_sub_sounds_an_octave_below_with_no_dc() {
        let out = held(SynthPatch { osc_gain: [0.0; 3], sub_gain: 1.0, ..SynthPatch::default() }, 48_000);
        let dc = out.iter().map(|&x| f64::from(x)).sum::<f64>() / out.len() as f64;
        assert!(dc.abs() < 1e-3, "{dc}");
        assert!(tone_level(&out, 50.0) > 100.0 * tone_level(&out, 100.0));
    }

    #[test]
    fn the_sub_plays_its_wave_an_octave_below() {
        let sub = |sub_wave| {
            let out = held(SynthPatch { osc_gain: [0.0; 3], sub_gain: 1.0, sub_wave, ..SynthPatch::default() }, 48_000);
            [50.0, 100.0, 150.0].map(|f| tone_level(&out, f))
        };
        let [sine, triangle, square] = [Wave::Sine, Wave::Triangle, Wave::Square].map(sub);
        for [fundamental, second, third] in [sine, triangle, square] {
            assert!(fundamental > 100.0 * second, "odd partials only");
            assert!(fundamental > third, "the octave below the oscillator");
        }
        assert!(sine[2] < 0.01 * sine[0], "{sine:?}");
        // The square's third partial is a third of its fundamental, the triangle's a ninth.
        assert!(square[2] > 0.25 * square[0], "{square:?}");
        assert!(triangle[2] > 0.08 * triangle[0] && triangle[2] < 0.15 * triangle[0], "{triangle:?}");
    }

    #[test]
    fn fm_keeps_the_pitch_and_follows_the_note() {
        // The carrier goes well below zero on every cycle of its modulator.
        let spectrum = |freq: f64| {
            let mut voice = SynthVoice::default();
            let bypass = raw_bypass();
            let patch = SynthPatch {
                osc_freq: [freq, freq * 2.0, freq],
                osc_gain: [1.0, 0.0, 0.0],
                fm_amount: 1.0,
                bypass,
                ..SynthPatch::default()
            };
            voice.start(&patch, 0, 0.0, 1);
            let out = render(&mut voice, 48_000);
            [1.0, 1.5, 3.0, 5.0].map(|k| tone_level(&out, freq * k))
        };
        let (low, high) = (spectrum(200.0), spectrum(400.0));
        // Only odd multiples of the note: sidebands at the carrier ± 2n × the note.
        assert!(low[0] > 50.0 * low[1], "{low:?}");
        for (a, b) in low.iter().zip(&high) {
            assert!((a - b).abs() < 0.03, "{low:?} {high:?}");
        }
    }

    #[test]
    fn each_note_has_its_own_noise_and_replays_it() {
        let note = |serial: u64| {
            let mut voice = SynthVoice::default();
            let patch = SynthPatch { noise_mix: 1.0, ..SynthPatch::default() };
            voice.start(&patch, 0, 0.0, serial);
            render(&mut voice, 2048)
        };
        assert_eq!(note(3), note(3));
        assert_ne!(note(3), note(4));
    }

    /// A patch of one oscillator with `route` in the matrix.
    fn routed(route: MatrixRoute) -> SynthPatch {
        let mut matrix = [MatrixRoute::default(); MATRIX_SIZE];
        matrix[3] = route;
        SynthPatch { osc_gain: [1.0, 0.0, 0.0], matrix, ..SynthPatch::default() }
    }

    #[test]
    fn an_empty_matrix_changes_nothing() {
        let plain = SynthPatch { osc_gain: [1.0, 0.0, 0.0], ..SynthPatch::default() };
        let silent_routes =
            routed(MatrixRoute { source: MatrixSource::Lfo1, target: MatrixTarget::Volume, amount: 0.0 });
        assert_eq!(held(plain, 2_000), held(silent_routes, 2_000));
    }

    #[test]
    fn a_noise_turned_off_leaves_the_oscillators_whole() {
        let noise_off = SynthBypass { noise: true, ..SynthBypass::default() };
        let tone = |noise_mix| {
            held(SynthPatch { osc_gain: [1.0, 0.0, 0.0], noise_mix, bypass: noise_off, ..SynthPatch::default() }, 2_000)
        };
        assert_eq!(tone(0.5), tone(0.0));
    }

    #[test]
    fn the_matrix_raises_the_noise_and_lowers_the_oscillators() {
        let all_noise = held(
            SynthPatch { osc_gain: [1.0, 0.0, 0.0], noise_mix: 1.0, velocity: 1.0, ..SynthPatch::default() },
            2_000,
        );
        let route = MatrixRoute { source: MatrixSource::Velocity, target: MatrixTarget::NoiseMix, amount: 1.0 };
        let routed_noise = held(SynthPatch { noise_mix: 0.0, velocity: 1.0, ..routed(route) }, 2_000);
        assert_eq!(routed_noise, all_noise);
    }

    #[test]
    fn velocity_through_the_matrix_sets_the_volume() {
        let route = |velocity| {
            let patch =
                routed(MatrixRoute { source: MatrixSource::Velocity, target: MatrixTarget::Volume, amount: -1.0 });
            // The volume of 1 falls to 1 - velocity.
            peak(&held(SynthPatch { velocity, ..patch }, 2_000))
        };
        assert!(route(0.0) > 0.4, "no velocity leaves the volume");
        assert!(route(0.9) < route(0.0) * 0.2, "a high velocity takes it down");
    }

    #[test]
    fn a_negative_amount_inverts_the_source() {
        let at = |amount| {
            let patch = routed(MatrixRoute { source: MatrixSource::Key, target: MatrixTarget::Osc1Detune, amount });
            let mut voice = SynthVoice::default();
            voice.start(&SynthPatch { note_key: 1.0, ..patch }, 0, 0.0, 1);
            render(&mut voice, 4_800)
        };
        // 100 cents either way from 440 Hz: the two renders cannot be the same.
        assert_ne!(at(1.0), at(-1.0));
    }

    #[test]
    fn the_modulation_envelope_is_read_without_a_target() {
        let patch =
            routed(MatrixRoute { source: MatrixSource::ModEnvelope, target: MatrixTarget::Volume, amount: -1.0 });
        let patch = SynthPatch { mod_envelope: Adsr { attack: 0.0, decay: 0.0, sustain: 1.0, release: 0.1 }, ..patch };
        // The envelope sits at 1 and the volume goes to 0, once the first sample has set it.
        let out = held(patch, 2_000);
        assert!(peak(&out[10..]) < 1e-3, "{}", peak(&out[10..]));
    }

    /// The console noise of `mode` at `rate` Hz, 48 kHz, `count` samples.
    fn console_noise(mode: NoiseMode, rate: f64, count: usize) -> Vec<f64> {
        let patch = SynthPatch { noise_mode: mode, noise_rate: rate, ..SynthPatch::default() };
        let block = Block::new(&patch, 48_000.0, &[]);
        let mods = Mods::default();
        let mut voice = SynthVoice::default();
        (0..count).map(|_| voice.noise_source(&patch, &block, &mods)).collect()
    }

    #[test]
    fn the_short_noise_loops_after_93_steps_and_the_long_one_does_not() {
        let short = console_noise(NoiseMode::Short, 48_000.0, 400);
        assert!(short.iter().all(|x| x.abs() == 1.0));
        assert!((0..300).all(|i| short[i] == short[i + 93]));
        let long = console_noise(NoiseMode::Long, 48_000.0, 400);
        assert!((0..300).any(|i| long[i] != long[i + 93]));
    }

    #[test]
    fn an_lfo_sweeps_the_pulse_width_and_the_noise_clock() {
        let lfo = SynthLfo::free(Wave::Square, 2.0);
        let route = MatrixRoute { source: MatrixSource::Lfo1, target: MatrixTarget::Osc1Width, amount: 1.0 };
        let base = SynthPatch { osc_gain: [1.0, 0.0, 0.0], osc_wave: [Wave::Square; 3], ..SynthPatch::default() };
        // Share of the samples above zero: the width follows a square LFO: its floor, then its ceiling.
        let high = |out: &[f32]| out.iter().filter(|x| **x > 0.0).count() as f64 / out.len() as f64;
        let swept = held(SynthPatch { lfo1: lfo, matrix: [route; MATRIX_SIZE], ..base }, 24_000);
        // The LFO reads a quarter cycle late: low for the first 6000 samples, then high for 12000.
        assert!(high(&swept[..5000]) < 0.05, "{}", high(&swept[..5000]));
        assert!(high(&swept[8000..16_000]) > 0.9, "{}", high(&swept[8000..16_000]));
        assert!((high(&held(base, 24_000)) - 0.5).abs() < 0.02);
    }

    /// A sawtooth at 100 Hz through a lowpass at 200 Hz, opened all the way
    /// by its envelope at `filter_env`, held for 0.5 s then released: the
    /// level of its 2 kHz partial every 50 ms.
    fn swept(filter_env: super::patch::FilterEnv, filter_freq: f64) -> Vec<f64> {
        let mut voice = SynthVoice::default();
        let patch = SynthPatch {
            osc_freq: [100.0; 3],
            osc_gain: [1.0, 0.0, 0.0],
            osc_wave: [Wave::Sawtooth; 3],
            filter_freq,
            filter_env_amount: 1.0,
            filter_env,
            volume: 1.0,
            bypass: SynthBypass { env: true, ..SynthBypass::default() },
            ..SynthPatch::default()
        };
        voice.start(&patch, 0, 0.0, 1);
        voice.release_at(0.5);
        let out = render(&mut voice, 48_000);
        out.as_chunks::<2_400>().0.iter().map(|chunk| tone_level(chunk, 2_000.0)).collect()
    }

    #[test]
    fn a_filter_adsr_holds_its_sustain_until_the_release() {
        use super::patch::FilterEnv;
        let adsr = Adsr { attack: 0.001, decay: 0.1, sustain: 0.5, release: 0.1 };
        let held = swept(FilterEnv { adsr: Some(adsr), ..FilterEnv::default() }, 200.0);
        let legacy = swept(FilterEnv::default(), 200.0);
        // Half open from 0.1 s to the release at 0.5 s; the older one is shut by then.
        assert!(held[5] > 10.0 * legacy[5], "{held:?} {legacy:?}");
        assert!((held[4] - held[8]).abs() < 0.1 * held[4], "{held:?}");
        assert!(held[14] < 0.1 * held[8], "closed after its release: {held:?}");
    }

    #[test]
    fn a_filter_envelope_in_octaves_opens_the_low_end_gently() {
        use super::patch::{FilterEnv, FilterEnvCurve};
        // Held at half: 10 kHz from 200 Hz in Hz, 2 kHz in octaves.
        let adsr = Some(Adsr { attack: 0.001, decay: 0.001, sustain: 0.5, release: 0.1 });
        let linear = swept(FilterEnv { adsr, ..FilterEnv::default() }, 200.0);
        let octaves = swept(FilterEnv { adsr, curve: FilterEnvCurve::Octaves, ..FilterEnv::default() }, 200.0);
        assert!(
            octaves[5] < 0.9 * linear[5],
            "the 2 kHz partial at the cutoff, not far below it: {octaves:?} {linear:?}"
        );
        assert!(octaves[5] > 0.3 * linear[5], "but well open: {octaves:?} {linear:?}");
        let full = Some(Adsr { attack: 0.001, decay: 0.001, sustain: 1.0, release: 0.1 });
        let [linear, octaves] = [FilterEnvCurve::Linear, FilterEnvCurve::Octaves]
            .map(|curve| swept(FilterEnv { adsr: full, curve, ..FilterEnv::default() }, 200.0));
        assert!((octaves[5] - linear[5]).abs() < 1e-6 * linear[5], "the same top: {octaves:?} {linear:?}");
    }

    #[test]
    fn an_inverted_filter_envelope_closes_the_filter() {
        use super::patch::FilterEnv;
        let adsr = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.1 };
        let closed = swept(FilterEnv { adsr: Some(adsr), is_inverted: true, ..FilterEnv::default() }, 8_000.0);
        // Shut while held, open again once released.
        assert!(closed[5] < 0.05 * closed[14], "{closed:?}");
    }

    #[test]
    fn the_second_filter_follows_the_first() {
        let saw = |filter2| {
            let patch = SynthPatch {
                osc_gain: [1.0, 0.0, 0.0],
                osc_wave: [Wave::Sawtooth; 3],
                filter2,
                ..SynthPatch::default()
            };
            let out = held(patch, 24_000);
            [200.0, 3_000.0].map(|f| tone_level(&out[12_000..], f))
        };
        let open = saw(None);
        let cut = saw(Some(lowpass_500(Filter2Routing::Serial, 0.5)));
        assert!((cut[0] - open[0]).abs() < 0.2 * open[0], "{open:?} {cut:?}");
        assert!(cut[1] < 0.05 * open[1], "{open:?} {cut:?}");
    }

    /// A second filter: a lowpass at 500 Hz, `routing` with the first at `balance`.
    fn lowpass_500(routing: Filter2Routing, balance: f64) -> patch::Filter2 {
        patch::Filter2 { mode: FilterMode::Lowpass, freq: 500.0, q: 0.7, routing, balance }
    }

    #[test]
    fn the_second_filter_in_parallel_is_mixed_with_the_first_at_the_balance() {
        // The first filter is bypassed: in parallel, its side is the dry sound.
        let saw = |balance| {
            let patch = SynthPatch {
                osc_gain: [1.0, 0.0, 0.0],
                osc_wave: [Wave::Sawtooth; 3],
                filter2: Some(lowpass_500(Filter2Routing::Parallel, balance)),
                ..SynthPatch::default()
            };
            let out = held(patch, 24_000);
            [200.0, 3_000.0].map(|f| tone_level(&out[12_000..], f))
        };
        let [first, both, second] = [saw(0.0), saw(0.5), saw(1.0)];
        // The first alone: the dry sound; the second alone: the lowpass.
        assert!(second[1] < 0.05 * first[1], "{first:?} {second:?}");
        // Both at full level: the lows of the two add up, the highs of the first stay.
        assert!((both[0] - 2.0 * first[0]).abs() < 0.3 * first[0], "{first:?} {both:?}");
        assert!((both[1] - first[1]).abs() < 0.1 * first[1], "{first:?} {both:?}");
    }

    #[test]
    fn a_second_filter_in_parallel_plays_the_same_on_both_sides() {
        let patch = SynthPatch {
            osc_freq: [100.0; 3],
            osc_gain: [1.0, 0.0, 0.0],
            osc_wave: [Wave::Sawtooth; 3],
            volume: 1.0,
            bypass: raw_bypass(),
            filter2: Some(lowpass_500(Filter2Routing::Parallel, 0.5)),
            ..SynthPatch::default()
        };
        let mut voice = SynthVoice::default();
        voice.start(&patch, 0, 0.0, 1);
        let (mut left, mut right) = (vec![0.0; 2_000], vec![0.0; 2_000]);
        voice.render(48_000.0, 0, &[], &mut left, &mut right);
        assert!(peak(&left) > 0.1);
        assert_eq!(left, right);
    }

    #[test]
    fn a_delayed_lfo_fades_in_and_a_retriggered_one_starts_with_the_note() {
        let route = MatrixRoute { source: MatrixSource::Lfo1, target: MatrixTarget::Volume, amount: -1.0 };
        let base = routed(route);
        let delayed = SynthLfo { delay_seconds: 0.5, ..SynthLfo::free(Wave::Square, 4.0) };
        let out = held(SynthPatch { lfo1: delayed, ..base }, 48_000);
        // How far the level of each 10 ms moves: barely over the first tenth
        // of a second, all the way over the last half.
        let swing = |out: &[f32]| {
            let levels = out.as_chunks::<480>().0.iter().map(|chunk| peak(chunk));
            levels.clone().fold(0.0, f32::max) - levels.fold(f32::MAX, f32::min)
        };
        let (first, last) = (swing(&out[..4_800]), swing(&out[24_000..]));
        assert!(first < 0.25 * last, "{first} {last}");
        // A note starting later hears the same start of the cycle when it restarts.
        let note = |is_retriggered, start: f64| {
            let lfo1 = SynthLfo { is_retriggered, ..SynthLfo::free(Wave::Sine, 3.0) };
            let mut voice = SynthVoice::default();
            let bypass = raw_bypass();
            voice.start(&SynthPatch { osc_freq: [100.0; 3], volume: 1.0, bypass, lfo1, ..base }, 0, start, 1);
            let start_frame = (start * 48_000.0) as usize;
            let out = render(&mut voice, start_frame + 4_800);
            out[start_frame..].to_vec()
        };
        assert_eq!(note(true, 0.0), note(true, 0.25));
        assert_ne!(note(false, 0.0), note(false, 0.25));
    }

    #[test]
    fn a_note_played_over_glides_from_the_pitch_before() {
        let play = |how: Retrigger, glide_seconds: f64| {
            let mut voice = SynthVoice::default();
            let bypass = raw_bypass();
            let low = SynthPatch {
                osc_freq: [100.0; 3],
                osc_gain: [1.0, 0.0, 0.0],
                volume: 1.0,
                bypass,
                glide_seconds,
                ..SynthPatch::default()
            };
            voice.start(&low, 0, 0.0, 1);
            render(&mut voice, 4_800);
            voice.retrigger(&SynthPatch { osc_freq: [400.0; 3], ..low }, 0.1, 2, how);
            let l = render_from(&mut voice, 4_800, 9_600);
            // Cycles in the first and the last 20 ms after the new note.
            (cycles(&l[..960]), cycles(&l[8_640..]))
        };
        let (start, end) = play(Retrigger::Glide, 0.1);
        assert!(start < 5 && end == 8, "glides up to 400 Hz: {start} {end}");
        assert_eq!(play(Retrigger::Legato, 0.1).1, 8);
        let (start, _) = play(Retrigger::Restart, 0.1);
        assert!(start >= 7, "no glide: {start}");
        let (start, _) = play(Retrigger::Glide, 0.0);
        assert!(start >= 7, "no glide time, no glide: {start}");
    }

    #[test]
    fn the_noise_register_holds_its_value_between_two_steps() {
        // A clock at a sixth of the sample rate: each value lasts six samples.
        let slow = console_noise(NoiseMode::Long, 8_000.0, 600);
        assert!(slow[6..].chunks(6).all(|run| run.iter().all(|x| *x == run[0])));
    }

    #[test]
    fn the_matrix_moves_the_noise_clock_by_hertz() {
        let clocked = |noise_rate: f64, amount: f64| {
            let route = MatrixRoute { source: MatrixSource::Velocity, target: MatrixTarget::NoiseRate, amount };
            let mut matrix = [MatrixRoute::default(); MATRIX_SIZE];
            matrix[0] = route;
            let patch = SynthPatch {
                noise_mode: NoiseMode::Long,
                noise_rate,
                noise_mix: 1.0,
                velocity: 1.0,
                matrix,
                ..SynthPatch::default()
            };
            held(patch, 4_800)
        };
        let written = clocked(8_000.0, 0.0);
        assert!(written.iter().any(|x| *x != 0.0));
        assert_eq!(clocked(4_000.0, 0.5), written, "half of 8000 Hz more");
    }
}

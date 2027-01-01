//! What a synth note plays with: the patch, its LFOs, envelopes and bypasses,
//! and the choices they are made of.

use crate::lfo::Wave;
use crate::slope::{FilterMode, FilterSlope};

/// What a line of the matrix modulates: one control each. What a full
/// depth moves a target by, which some docs below give, is the table of
/// depths of the synth's modulation (`synth/modulation.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatrixTarget {
    #[default]
    Off,
    Volume,
    Osc1Gain,
    Osc1Detune,
    Osc1Octave,
    Osc2Gain,
    Osc2Detune,
    Osc2Octave,
    Osc3Gain,
    Osc3Detune,
    Osc3Octave,
    FilterFreq,
    FilterEnvAmount,
    FilterQ,
    NoiseMix,
    SubGain,
    Drive,
    NoiseFilterFreq,
    NoiseFilterQ,
    FmAmount,
    FmAlgorithm,
    EnvAttack,
    EnvDecay,
    EnvSustain,
    EnvRelease,
    ModEnvAttack,
    ModEnvDecay,
    ModEnvSustain,
    ModEnvRelease,
    /// The width of oscillator 1 ([`SynthPatch::osc_width`]; half a cycle at full depth).
    Osc1Width,
    /// The width of oscillator 2.
    Osc2Width,
    /// The width of oscillator 3.
    Osc3Width,
    /// The clock of the console noise (8 kHz at full depth).
    NoiseRate,
    /// The pitch envelope's offset (24 semitones at full depth).
    PitchEnvAmount,
    /// The pitch envelope's decay (0.25 s at full depth).
    PitchEnvDecay,
    /// How far oscillator 1 ring-modulates oscillator 2.
    Osc2Ring,
    /// Opens the filter towards its top: at 1, all the way.
    FilterOpen,
    /// The pitch of the three oscillators, an octave at 1.
    Pitch,
    /// More FM: at 1, twice the FM amount.
    FmBoost,
    /// Raises the oscillators' gains towards 1: at 1, all at full.
    Shape,
    /// The second filter's cutoff.
    Filter2Freq,
    /// The balance of the two filters in parallel, from the first (−) to the second (+).
    Filter2Balance,
}

impl MatrixTarget {
    /// Every target, each at its code.
    pub const ALL: [Self; 42] = [
        Self::Off,
        Self::Volume,
        Self::Osc1Gain,
        Self::Osc1Detune,
        Self::Osc1Octave,
        Self::Osc2Gain,
        Self::Osc2Detune,
        Self::Osc2Octave,
        Self::Osc3Gain,
        Self::Osc3Detune,
        Self::Osc3Octave,
        Self::FilterFreq,
        Self::FilterEnvAmount,
        Self::FilterQ,
        Self::NoiseMix,
        Self::SubGain,
        Self::Drive,
        Self::NoiseFilterFreq,
        Self::NoiseFilterQ,
        Self::FmAmount,
        Self::FmAlgorithm,
        Self::EnvAttack,
        Self::EnvDecay,
        Self::EnvSustain,
        Self::EnvRelease,
        Self::ModEnvAttack,
        Self::ModEnvDecay,
        Self::ModEnvSustain,
        Self::ModEnvRelease,
        Self::Osc1Width,
        Self::Osc2Width,
        Self::Osc3Width,
        Self::NoiseRate,
        Self::PitchEnvAmount,
        Self::PitchEnvDecay,
        Self::Osc2Ring,
        Self::FilterOpen,
        Self::Pitch,
        Self::FmBoost,
        Self::Shape,
        Self::Filter2Freq,
        Self::Filter2Balance,
    ];

    /// Its code: its place in [`Self::ALL`].
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// The clock rate of the console noise a patch starts with, Hz.
pub const NOISE_RATE_DEFAULT: f64 = 8000.0;
/// The octave of the sub-oscillator a patch starts with, from oscillator 1's.
pub const SUB_OCTAVE_DEFAULT: f64 = -1.0;
/// The decay of the pitch envelope a patch starts with, seconds.
pub const PITCH_ENV_DECAY_DEFAULT: f64 = 0.05;

/// What the noise generator draws its samples from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoiseMode {
    /// A new random value every sample.
    #[default]
    White,
    /// A 15-bit shift register clocked at [`SynthPatch::noise_rate`]: the console's rumble.
    Long,
    /// The same register cut to 7 bits: a short loop, a pitched, metallic buzz.
    Short,
}

impl NoiseMode {
    /// Every mode, each at its code.
    pub const ALL: [Self; 3] = [Self::White, Self::Long, Self::Short];

    /// Its code: its place in [`Self::ALL`].
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// What a matrix route reads: a value that moves while a note plays, or is
/// fixed by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatrixSource {
    /// The route is empty.
    #[default]
    Off,
    /// LFO 1 at its own rate and wave, from -1 to 1, whatever it targets.
    Lfo1,
    /// LFO 2, as LFO 1.
    Lfo2,
    /// The amplitude envelope, 0 to 1 (as it stood one sample ago).
    Envelope,
    /// The modulation envelope, 0 to 1: as it stood one sample ago, but for
    /// the targets moved where they are used (the filter, the pitch, FM, the
    /// shape), which read it as it is now.
    ModEnvelope,
    /// The note's velocity, 0 to 1.
    Velocity,
    /// The note's pitch around C3, -1 to 1 over two octaves down and up.
    Key,
    /// A value drawn once per note, -1 to 1.
    Random,
}

impl MatrixSource {
    /// Every source, each at its code.
    pub const ALL: [Self; 8] =
        [Self::Off, Self::Lfo1, Self::Lfo2, Self::Envelope, Self::ModEnvelope, Self::Velocity, Self::Key, Self::Random];

    /// Its code: its place in [`Self::ALL`].
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Routes of a patch's modulation matrix: room for the eight lines of an
/// older preset, the targets of its two LFOs and its modulation envelope's.
pub const MATRIX_SIZE: usize = 11;

/// One line of the matrix: `source`, times `amount`, times what one unit is
/// worth on `target`, is added to the target's value, every sample.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MatrixRoute {
    pub source: MatrixSource,
    pub target: MatrixTarget,
    /// From -1 to 1.
    pub amount: f64,
}

/// One LFO of a patch: a source of the matrix ([`MatrixSource::Lfo1`],
/// [`MatrixSource::Lfo2`]), which says where it lands and how far.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SynthLfo {
    pub wave: Wave,
    /// Hz; 0 or less is off.
    pub freq: f64,
    /// Seconds from the note's start over which the LFO fades in, from nothing (0: at once).
    pub delay_seconds: f64,
    /// Whether the LFO starts its cycle with each note, instead of running on the engine clock.
    pub is_retriggered: bool,
}

impl SynthLfo {
    /// An LFO of `wave` at `freq` Hz on the engine clock, at full depth from the note's start.
    #[must_use]
    pub const fn free(wave: Wave, freq: f64) -> Self {
        Self { wave, freq, delay_seconds: 0.0, is_retriggered: false }
    }
}

/// An ADSR, seconds and level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adsr {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

/// The pitch envelope: a note starts `amount` semitones off its pitch and
/// falls back to it exponentially, as an analog drum's pitch does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchEnv {
    /// Semitones, up or down; 0 is off.
    pub amount: f64,
    /// Seconds the offset takes to fall to a hundredth of itself.
    pub decay: f64,
}

/// The filter envelope: its stages, and which way and how it moves the cutoff.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FilterEnv {
    /// Its own ADSR; `None`: up over the amplitude envelope's attack, down
    /// over its decay, then off (the presets written before it had one).
    pub adsr: Option<Adsr>,
    /// Whether it closes the filter (towards its lowest cutoff) instead of opening it.
    pub is_inverted: bool,
    /// How its level moves the cutoff on the way to the end of the range.
    pub curve: FilterEnvCurve,
}

/// How the filter envelope moves the cutoff towards the top (or, inverted,
/// the bottom) of the range at a level between 0 and 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterEnvCurve {
    /// A share of the way in Hz: half the level from 200 Hz is already 10 kHz
    /// (the presets written before the choice).
    #[default]
    Linear,
    /// A share of the way in octaves: half the level from 200 Hz is 2 kHz.
    Octaves,
}

impl FilterEnvCurve {
    /// Every curve, each at its code.
    pub const ALL: [Self; 2] = [Self::Linear, Self::Octaves];

    /// Its code: its place in [`Self::ALL`].
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// The second filter: a 12 dB/oct stage of its own, after the first or beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Filter2 {
    pub mode: FilterMode,
    pub freq: f64,
    pub q: f64,
    pub routing: Filter2Routing,
    /// In parallel, how the two filters are mixed: 0 the first alone, 1 the
    /// second alone, ½ both at full level. In series it does nothing.
    pub balance: f64,
}

/// Where the second filter takes its input from, and where its output goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter2Routing {
    /// After the first filter: the slopes add up.
    #[default]
    Serial,
    /// Beside it, on the same input, the two outputs mixed by the balance:
    /// two bands at once (formants), or a notch between a lowpass and a highpass.
    Parallel,
}

impl Filter2Routing {
    /// Every routing, each at its code.
    pub const ALL: [Self; 2] = [Self::Serial, Self::Parallel];

    /// Its code: its place in [`Self::ALL`].
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// How a track's notes share a voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoiceMode {
    /// Each note a voice of its own.
    #[default]
    Poly,
    /// One voice: each note restarts the envelopes and glides from the pitch of the one before.
    Mono,
    /// One voice: a note that comes while the one before is held glides to
    /// its pitch and keeps the envelopes going; any other restarts them, without gliding.
    Legato,
}

impl VoiceMode {
    /// Every mode, each at its code.
    pub const ALL: [Self; 3] = [Self::Poly, Self::Mono, Self::Legato];

    /// Its code: its place in [`Self::ALL`].
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Stages switched off (`bypass*` of the preset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SynthBypass {
    pub noise: bool,
    pub filter: bool,
    pub env: bool,
    pub lfo1: bool,
    pub lfo2: bool,
    pub fm: bool,
    pub mod_env: bool,
    pub filter_env: bool,
    /// The pitch envelope: no swing, whatever the matrix does to its amount.
    pub pitch_env: bool,
    /// Each oscillator switched off: not heard, and modulating nothing (FM,
    /// ring; oscillator 1 its sub-oscillator too), whatever the matrix does.
    pub osc: [bool; 3],
}

/// Everything one note plays with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthPatch {
    /// Hz, before detune.
    pub osc_freq: [f64; 3],
    pub osc_gain: [f64; 3],
    /// Cents.
    pub osc_detune: [f64; 3],
    pub osc_wave: [Wave; 3],
    /// The shape an oscillator's wave takes, 0–1: a square's share of the
    /// cycle high (0.5: the plain square), a fold's drive, a warp's bend
    /// and a skew's share rising (0.5: the sine, the triangle), a wavetable's
    /// position (its first frame at the narrowest). Other waves have none.
    pub osc_width: [f64; 3],
    /// Where in its cycle each oscillator starts, 0–1.
    pub osc_phase: [f64; 3],
    /// Whether a note played over another (mono) starts the cycles again, so
    /// that every note sounds the same; else they go on.
    pub is_phase_restarted: bool,
    /// How far oscillator 1 ring-modulates oscillator 2, 0–1 (1: oscillator 2
    /// sounds as the product of the two).
    pub ring: f64,
    /// Whether oscillator 2 restarts its cycle with each cycle of oscillator 1 (hard sync).
    pub is_osc2_synced: bool,
    pub noise_mix: f64,
    pub noise_mode: NoiseMode,
    /// Hz the shift register of a [`NoiseMode::Long`] or [`NoiseMode::Short`] noise is clocked at.
    pub noise_rate: f64,
    pub noise_filter_type: FilterMode,
    pub noise_filter_freq: f64,
    pub noise_filter_q: f64,
    /// Whether the noise, past its own filter, goes past the others and the
    /// drive: an attack of noise stays bright over a closed filter.
    pub is_noise_direct: bool,
    pub filter_type: FilterMode,
    pub filter_freq: f64,
    pub filter_q: f64,
    pub filter_slope: FilterSlope,
    pub drive: f64,
    /// Whether the drive runs at a higher rate than the output's, which takes
    /// its aliasing off and makes a driven voice cost about twice as much. The one
    /// setting a preset does not hold: the engine's, for a slow computer.
    pub is_drive_oversampled: bool,
    pub pitch_env: PitchEnv,
    pub sub_gain: f64,
    /// The sub-oscillator's wave: [`Wave::Sine`], [`Wave::Triangle`] or [`Wave::Square`].
    pub sub_wave: Wave,
    /// Octaves from oscillator 1 to the sub-oscillator, whole, within [`super::SUB_OCTAVE_RANGE`].
    pub sub_octave: f64,
    /// Whether the sub-oscillator goes past the filters and the drive.
    pub is_sub_direct: bool,
    pub envelope: Adsr,
    /// Seconds the amplitude envelope stays at its peak before its decay.
    pub hold_seconds: f64,
    pub volume: f64,
    pub pan: f64,
    /// The note's peak level: its velocity through the patch's levels and accents.
    pub peak: f64,
    pub lfo1: SynthLfo,
    pub lfo2: SynthLfo,
    pub filter_env_amount: f64,
    pub filter_env: FilterEnv,
    /// The second filter; `None` when off.
    pub filter2: Option<Filter2>,
    pub voice_mode: VoiceMode,
    /// Seconds a glide takes to bring the pitch within a hundredth of the
    /// interval of the note (0: none). Mono and legato only.
    pub glide_seconds: f64,
    pub fm_amount: f64,
    /// Which oscillators modulate which, 0 to 4. A number and not an `enum`:
    /// an LFO sweeps it ([`MatrixTarget::FmAlgorithm`]), and it is rounded to
    /// the nearest routing sample by sample.
    pub fm_algorithm: f64,
    /// The modulation envelope: a source of the matrix ([`MatrixSource::ModEnvelope`]).
    pub mod_envelope: Adsr,
    pub bypass: SynthBypass,
    /// Layers each oscillator sounds as, 1 (none) to [`super::MAX_UNISON`].
    pub unison_count: usize,
    /// Cents between the pitch and the outermost layer, on each side.
    pub unison_detune: f64,
    /// How far the layers spread over the stereo field, 0–1.
    pub unison_spread: f64,
    /// The modulation matrix: where the LFOs and the other sources land.
    pub matrix: [MatrixRoute; MATRIX_SIZE],
    /// The note's velocity before the patch's levels, 0–1: [`MatrixSource::Velocity`].
    pub velocity: f64,
    /// The note's pitch from C3 in octaves, -1 to 1: [`MatrixSource::Key`].
    pub note_key: f64,
}

impl Default for SynthPatch {
    fn default() -> Self {
        let lfo = SynthLfo::free(Wave::Sine, 1.0);
        Self {
            osc_freq: [440.0; 3],
            osc_gain: [0.5; 3],
            osc_detune: [0.0; 3],
            osc_wave: [Wave::Sine; 3],
            osc_width: [0.5; 3],
            osc_phase: [0.0; 3],
            is_phase_restarted: false,
            ring: 0.0,
            is_osc2_synced: false,
            noise_mix: 0.0,
            noise_mode: NoiseMode::White,
            noise_rate: NOISE_RATE_DEFAULT,
            noise_filter_type: FilterMode::Lowpass,
            noise_filter_freq: 1000.0,
            noise_filter_q: 0.7,
            is_noise_direct: false,
            filter_type: FilterMode::Lowpass,
            filter_freq: 1000.0,
            filter_q: 0.7,
            filter_slope: FilterSlope::Db12,
            drive: 0.0,
            is_drive_oversampled: false,
            pitch_env: PitchEnv { amount: 0.0, decay: PITCH_ENV_DECAY_DEFAULT },
            sub_gain: 0.0,
            sub_wave: Wave::Sine,
            sub_octave: SUB_OCTAVE_DEFAULT,
            is_sub_direct: false,
            envelope: Adsr { attack: 0.01, decay: 0.1, sustain: 0.7, release: 0.1 },
            hold_seconds: 0.0,
            volume: 0.8,
            pan: 0.0,
            peak: 0.8,
            lfo1: lfo,
            lfo2: lfo,
            filter_env_amount: 0.0,
            filter_env: FilterEnv::default(),
            filter2: None,
            voice_mode: VoiceMode::Poly,
            glide_seconds: 0.0,
            fm_amount: 0.0,
            fm_algorithm: 0.0,
            mod_envelope: Adsr { attack: 0.01, decay: 0.1, sustain: 0.0, release: 0.1 },
            bypass: SynthBypass::default(),
            unison_count: 1,
            unison_detune: 0.0,
            unison_spread: 0.0,
            matrix: [MatrixRoute::default(); MATRIX_SIZE],
            velocity: 0.8,
            note_key: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_sits_at_its_code() {
        for (code, target) in MatrixTarget::ALL.iter().enumerate() {
            assert_eq!(usize::from(target.code()), code);
        }
        for (code, source) in MatrixSource::ALL.iter().enumerate() {
            assert_eq!(usize::from(source.code()), code);
        }
        for (code, mode) in NoiseMode::ALL.iter().enumerate() {
            assert_eq!(usize::from(mode.code()), code);
        }
        for (code, curve) in FilterEnvCurve::ALL.iter().enumerate() {
            assert_eq!(usize::from(curve.code()), code);
        }
        for (code, routing) in Filter2Routing::ALL.iter().enumerate() {
            assert_eq!(usize::from(routing.code()), code);
        }
        for (code, mode) in VoiceMode::ALL.iter().enumerate() {
            assert_eq!(usize::from(mode.code()), code);
        }
    }
}

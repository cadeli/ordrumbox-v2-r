//! Audio processing of orDrumbox: sample voice, synth voice, channel strip,
//! the shared returns, master bus.
//!
//! Rule for the whole crate: nothing in a render path allocates, locks or
//! blocks.
//!
//! Arithmetic is in `f64`, delay and reverb memories and parameters in
//! `f32`; parameters are read once per block (k-rate).

/// Parameter set of a processor: a struct of `f32` fields with their
/// `AudioParam` default and nominal range.
///
/// Switches (`filter_on`, `delay_on`) and modes (`filter_mode`,
/// `delay_mode`, `saturation_type`) are `f32` too, on purpose: the table
/// stays uniform, so [`approach`](StripSettings::approach) glides every field
/// alike and `clamped` bounds every field alike. A processor reads a switch
/// or a mode by its nearest code, so it flips halfway through the glide; a
/// `bool` or an `enum` would flip at once and change the sound (the audio
/// snapshots). The domain's types (`FilterType`, `DelayType`) stop at the
/// engine, which writes their codes here.
macro_rules! audio_params {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $(#[$fmeta:meta])* $field:ident = $default:expr, $min:expr, $max:expr; )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct $name {
            $( $(#[$fmeta])* pub $field: f32, )*
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $( $field: $default, )* }
            }
        }

        impl $name {
            /// The lowest value of each parameter, which [`Self::clamped`] keeps.
            pub const MIN: Self = Self { $( $field: $min, )* };
            /// The highest value of each parameter, which [`Self::clamped`] keeps.
            pub const MAX: Self = Self { $( $field: $max, )* };

            /// Every value moved toward `target` by one step of an exponential
            /// approach: `keep` is
            /// `exp(-step / time_constant)`, 0 jumps to the target.
            pub fn approach(&mut self, target: &Self, keep: f32) {
                $( self.$field = target.$field + (self.$field - target.$field) * keep; )*
            }

            /// Values clamped to their nominal range.
            #[must_use]
            pub fn clamped(&self) -> Self {
                Self { $( $field: self.$field.clamp(Self::MIN.$field, Self::MAX.$field), )* }
            }
        }
    };
}

/// Decibels per neper: `20 / ln 10`.
const DB_PER_NEPER: f64 = 20.0 / std::f64::consts::LN_10;

/// The linear gain of `db` decibels: 0 dB is 1. The same rule as
/// `ordrumbox_core::num::db_to_gain`, through `exp`, the faster.
#[inline]
#[must_use]
pub(crate) fn db_to_gain(db: f64) -> f64 {
    (db / DB_PER_NEPER).exp()
}

/// The decibels of the linear gain `gain`: 1 is 0 dB, 0 minus infinity. The
/// same rule as `ordrumbox_core::num::gain_to_db`.
#[inline]
#[must_use]
pub(crate) fn gain_to_db(gain: f64) -> f64 {
    gain.ln() * DB_PER_NEPER
}

/// Whether a switch setting is on: from 0.5, its nearest code. The same rule
/// as `ordrumbox_core::automation::is_on`, which writes the switches.
#[inline]
#[must_use]
pub fn is_on(value: f32) -> bool {
    value >= 0.5
}

/// The value of a switch setting that is on, or off. The same rule as
/// `ordrumbox_core::automation::switch_value`.
#[inline]
#[must_use]
pub const fn switch_value(is_on: bool) -> f32 {
    if is_on { 1.0 } else { 0.0 }
}

/// The share of its value a one-pole smoother keeps each sample when its
/// time constant is `seconds` at `sample_rate`: `exp(-1 / (seconds * rate))`.
#[inline]
#[must_use]
pub(crate) fn pole_keep(seconds: f64, sample_rate: f64) -> f64 {
    (-1.0 / (seconds * sample_rate)).exp()
}

/// The share of the way to its target a one-pole smoother of time constant
/// `seconds` covers each sample at `sample_rate`: `1 -` [`pole_keep`].
#[inline]
#[must_use]
pub(crate) fn pole_step(seconds: f64, sample_rate: f64) -> f64 {
    1.0 - pole_keep(seconds, sample_rate)
}

/// The gains, left and right, of the equal-power pan law at `pan` (-1
/// left, 1 right): the cosine and sine of a quarter turn from the left.
#[inline]
#[must_use]
pub(crate) fn equal_power_pan(pan: f64) -> (f64, f64) {
    let angle = (pan + 1.0) * std::f64::consts::PI / 4.0;
    (angle.cos(), angle.sin())
}

/// `x` wrapped into `[0, period)` ([`f64::rem_euclid`]); a tiny negative `x`,
/// which `rem_euclid` rounds up to `period`, is `0`, so the result can index
/// a buffer of `period` frames. NaN stays NaN.
#[inline]
pub(crate) fn wrap(x: f64, period: f64) -> f64 {
    let r = x.rem_euclid(period);
    if r == period { 0.0 } else { r }
}

mod denormal;
pub mod lfo;
pub mod master_bus;
pub mod region;
pub mod returns;
pub mod sample;
pub mod slope;
pub mod strip;
mod svf;
pub mod synth;
pub mod voice;

pub use master_bus::{MasterBus, MasterSettings, gain_reduction};
pub use returns::ReturnSettings;
pub use sample::SampleBuffer;
pub use strip::{Strip, StripSettings};
pub use synth::patch::SynthPatch;
pub use synth::{Retrigger, SynthVoice};
pub use voice::{SampleShape, SampleVoice, VoiceStart};

/// Lowest frequency a filter cutoff can take, in Hz.
pub const MIN_FILTER_FREQ: f64 = 20.0;

/// Semitones in an octave.
pub const SEMITONES_PER_OCTAVE: f64 = 12.0;
/// Cents in an octave.
pub const CENTS_PER_OCTAVE: f64 = 1200.0;
/// Highest frequency a filter cutoff can take, in Hz.
pub const MAX_FILTER_FREQ: f64 = 20_000.0;
/// Lowest and highest Q (resonance) of a synth's filters: the knob's range,
/// and what the sound uses.
pub const SYNTH_MIN_Q: f64 = 0.1;
pub const SYNTH_MAX_Q: f64 = 24.0;
/// Lowest Q (resonance) a filter can take.
pub const MIN_FILTER_Q: f64 = 0.707;
/// Highest Q (resonance) a filter can take.
pub const MAX_FILTER_Q: f64 = 18.707;

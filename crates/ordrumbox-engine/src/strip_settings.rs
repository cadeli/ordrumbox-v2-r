//! A track's settings as strip parameters,
//! and its LFOs as per-tick parameter values.
//!
//! Each type does what its name says: `slap` is one clean echo, `tape` has
//! wow and a darker feedback, `pingpong` starts on the left and alternates
//! at one time, `spring` disperses, `gated` is gated, `hall` and
//! `plate` have a pre-delay, and `allpass` skips the filter. A delay longer
//! than the line plays at the longest halving of its beats that fits.
// audit: allow(function size): `strip_settings` copies a track's fields to the strip's, one line each.

use ordrumbox_core::json::Object;
use ordrumbox_core::lfo;
use ordrumbox_core::num::finite_or;
use ordrumbox_core::num::ms_to_seconds;
use ordrumbox_core::song::beat_seconds;
use ordrumbox_core::track::DELAY_FEEDBACK_RANGE;
use ordrumbox_core::{AutomationTarget, DelayType, FilterType, Note, ReverbType, SaturationType, Track};
use ordrumbox_dsp::slope::FilterMode;
use ordrumbox_dsp::strip::{DelayMode, Saturation};
use ordrumbox_dsp::{StripSettings, is_on, switch_value};

/// A reverb type's settings: room, damp and width (`reverb_preset`), then
/// pre-delay (seconds), dispersion and gate (seconds).
#[derive(Debug, Clone, Copy)]
struct ReverbPreset {
    room: f32,
    damping: f32,
    width: f32,
    predelay: f32,
    dispersion: f32,
    gate: f32,
}

fn reverb_preset(reverb: ReverbType) -> ReverbPreset {
    let preset = |room, damping, width, predelay, dispersion, gate| ReverbPreset {
        room,
        damping,
        width,
        predelay,
        dispersion,
        gate,
    };
    match reverb {
        ReverbType::None => preset(0.0, 0.5, 0.0, 0.0, 0.0, 0.0),
        ReverbType::Room => preset(0.5, 0.5, 0.8, 0.0, 0.0, 0.0),
        ReverbType::Hall => preset(0.85, 0.3, 1.0, 0.03, 0.0, 0.0),
        ReverbType::Plate => preset(0.7, 0.4, 0.9, 0.01, 0.0, 0.0),
        ReverbType::Spring => preset(0.45, 0.6, 0.5, 0.0, 0.6, 0.0),
        // A large bright room cut short: the drum sound of the 1980s.
        ReverbType::Gated => preset(0.9, 0.2, 1.0, 0.0, 0.0, 0.25),
    }
}

/// The saturation drive added at full amount, over 1.
const SATURATION_DRIVE_RANGE: f64 = 6.0;
/// The makeup gain taken off at full amount, to make up for the drive.
const SATURATION_MAKEUP_DROP: f64 = 0.15;

/// Wow depth (seconds) and feedback tone of the `tape` delay.
const TAPE_WOW_SECONDS: f32 = 0.0015;
const TAPE_TONE: f32 = 0.3;

/// The beats a delay of `beats` plays at `bpm`: halved until it fits the
/// delay line (the editor shows the value used).
#[must_use]
pub fn delay_beats_used(beats: f64, bpm: f64) -> f64 {
    // The longest delay the strip holds, seconds: its `delay_time_*` range.
    let max_seconds = f64::from(StripSettings::MAX.delay_left_seconds);
    let mut used = beats;
    while used > 0.0 && beat_seconds(bpm) * used > max_seconds {
        used /= 2.0;
    }
    used
}

/// The strip's filter mode of a track's filter type; `None` for `Allpass`,
/// which skips the filter.
fn filter_mode(filter_type: FilterType) -> Option<FilterMode> {
    Some(match filter_type {
        FilterType::Allpass => return None,
        FilterType::Lowpass => FilterMode::Lowpass,
        FilterType::Highpass => FilterMode::Highpass,
        FilterType::Bandpass => FilterMode::Bandpass,
        FilterType::Notch => FilterMode::Notch,
    })
}

/// Whether `s` plays a slap delay (one echo, no feedback).
#[must_use]
pub fn is_slap(s: &StripSettings) -> bool {
    DelayMode::from_setting(f64::from(s.delay_mode)) == DelayMode::Slap
}

/// The strip parameters set for `track` on a new strip at `bpm`, its mute
/// and solo aside: whether it is heard depends on the other tracks, and the
/// caller silences it (an audition plays it all the same).
#[must_use]
pub fn strip_settings(track: &Track, bpm: f64) -> StripSettings {
    let mut s = StripSettings::default();

    // Filter: `allpass` skips it (the cutoff opens).
    if let Some(mode) = filter_mode(track.filter_type) {
        s.filter_mode = f32::from(mode.code());
        if track.filter_cutoff_lfo.is_none() {
            s.cutoff = guarded(track.filter_cutoff, ordrumbox_dsp::MIN_FILTER_FREQ, |s| s.cutoff);
        }
        if track.filter_q_lfo.is_none() {
            s.q = guarded(track.filter_q, ordrumbox_dsp::MIN_FILTER_Q, |s| s.q);
        }
        s.filter_slope = track.filter_slope.db_per_octave() as f32;
    } else {
        s.cutoff = ordrumbox_dsp::MAX_FILTER_FREQ as f32;
        s.filter_on = switch_value(false);
    }

    // A value that is not a number takes the track's default: a file holds
    // none and an edit refuses them, but a track built in code may not, and one
    // would silence the strip.
    let defaults = Track::default();
    // Equalizer: off, its bands are flat, which skips them.
    if track.eq_on {
        s.eq_low_db = guarded(track.eq_low_db, defaults.eq_low_db, |s| s.eq_low_db);
        s.eq_mid_db = guarded(track.eq_mid_db, defaults.eq_mid_db, |s| s.eq_mid_db);
        s.eq_high_db = guarded(track.eq_high_db, defaults.eq_high_db, |s| s.eq_high_db);
    }
    s.eq_mid_hz = guarded(track.eq_mid_hz, defaults.eq_mid_hz, |s| s.eq_mid_hz);

    // Compressor: its mix is its amount, 0 skips it.
    s.comp_mix = fraction(track.comp_mix) as f32;
    s.comp_threshold_db = finite_or(track.comp_threshold_db, defaults.comp_threshold_db) as f32;
    s.comp_ratio = finite_or(track.comp_ratio, defaults.comp_ratio) as f32;
    s.comp_attack_seconds = ms_to_seconds(finite_or(track.comp_attack_ms, defaults.comp_attack_ms));
    s.comp_release_seconds = ms_to_seconds(finite_or(track.comp_release_ms, defaults.comp_release_ms));

    // Sidechain ducking (the engine gives the strip its key).
    s.duck_amount = fraction(track.duck_amount) as f32;
    s.duck_release_seconds = ms_to_seconds(finite_or(track.duck_release_ms, defaults.duck_release_ms));

    // Saturation.
    let amount = if track.saturation_on { fraction(track.saturation_drive) } else { 0.0 };
    let curve = match track.saturation_type {
        SaturationType::Soft => Saturation::Tanh,
        SaturationType::Hard => Saturation::HardClip,
        SaturationType::Tape => Saturation::Tape,
        SaturationType::Tube => Saturation::Tube,
        SaturationType::Fold => Saturation::Fold,
    };
    s.saturation_type = f32::from(curve.code());
    set_saturation(&mut s, amount);
    s.saturation_bias = guarded(track.saturation_bias, defaults.saturation_bias, |s| s.saturation_bias);
    s.saturation_tone = guarded(track.saturation_tone, defaults.saturation_tone, |s| s.saturation_tone);
    s.saturation_split_hz = guarded(track.saturation_split_hz, defaults.saturation_split_hz, |s| s.saturation_split_hz);
    s.saturation_blend = guarded(track.saturation_blend, defaults.saturation_blend, |s| s.saturation_blend);
    s.saturation_output_db =
        guarded(track.saturation_output_db, defaults.saturation_output_db, |s| s.saturation_output_db);
    // Bitcrusher and hard clipper, in the saturation's panel: its LED counts.
    let in_panel = |amount: f64| if track.saturation_on { fraction(amount) as f32 } else { 0.0 };
    s.crush = in_panel(track.bitcrush);
    s.clip = in_panel(track.hard_clip);

    // Reverb.
    let amount = if track.reverb_on { fraction(track.reverb_mix) } else { 0.0 };
    let p = reverb_preset(track.reverb_type);
    s.reverb_room = p.room;
    s.reverb_damping = p.damping;
    s.reverb_width = p.width;
    s.reverb_predelay_seconds = p.predelay;
    s.reverb_dispersion = p.dispersion;
    s.reverb_gate_seconds = p.gate;
    if track.reverb_type == ReverbType::None {
        s.reverb_on = switch_value(false);
        s.reverb_mix = 0.0;
    } else {
        s.reverb_mix = amount as f32;
    }

    // Delay: 'none' skips it. Without an amount it is still set up, silent,
    // for an automation lane to raise.
    let amount = if track.delay_on { fraction(track.delay_mix) } else { 0.0 };
    match track.delay_type {
        DelayType::None => {
            s.delay_on = switch_value(false);
            s.delay_mix = 0.0;
        }
        DelayType::Slap => {
            // One echo.
            set_delay(&mut s, track, bpm, amount, DelayMode::Slap);
            s.delay_feedback = 0.0;
        }
        DelayType::Tape => {
            set_delay(&mut s, track, bpm, amount, DelayMode::Tape);
            s.delay_wow_seconds = TAPE_WOW_SECONDS;
            s.delay_tone = TAPE_TONE;
        }
        DelayType::PingPong => {
            set_delay(&mut s, track, bpm, amount, DelayMode::PingPong);
            s.delay_mono_in = switch_value(true);
        }
    }

    s.echo_send = fraction(track.echo_send) as f32;
    s.reverb_send = fraction(track.reverb_send) as f32;

    if track.volume_lfo.is_none() {
        s.volume = guarded(track.volume, defaults.volume, |s| s.volume);
    }
    if track.pan_lfo.is_none() {
        s.pan = guarded(track.pan, defaults.pan, |s| s.pan);
    }
    s
}

/// The delay time, `amount`, feedback and `mode` of `track`'s delay at `bpm`.
fn set_delay(s: &mut StripSettings, track: &Track, bpm: f64, amount: f64, mode: DelayMode) {
    let defaults = Track::default();
    let beats = finite_or(track.delay_beats, defaults.delay_beats);
    let seconds = (beat_seconds(bpm) * delay_beats_used(beats, bpm)) as f32;
    s.delay_left_seconds = seconds;
    s.delay_right_seconds = seconds;
    s.delay_mode = f32::from(mode.code());
    s.delay_mix = amount as f32;
    s.delay_feedback = finite_or(track.delay_feedback, defaults.delay_feedback)
        .clamp(DELAY_FEEDBACK_RANGE.0, DELAY_FEEDBACK_RANGE.1) as f32;
}

/// The saturation `amount` (0 to 1) as the strip's drive, makeup gain and on/off.
pub fn set_saturation(s: &mut StripSettings, amount: f64) {
    s.saturation_drive = (1.0 + amount * SATURATION_DRIVE_RANGE) as f32;
    s.saturation_makeup = (1.0 - amount * SATURATION_MAKEUP_DROP) as f32;
    s.saturation_on = if amount > 0.0 { 1.0 } else { 0.0 };
}

/// The saturation amount (0 to 1) `s` was set to by [`set_saturation`].
#[must_use]
pub fn saturation_amount(s: &StripSettings) -> f64 {
    if s.saturation_on > 0.0 {
        ((f64::from(s.saturation_drive) - 1.0) / SATURATION_DRIVE_RANGE).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// What `s` sets the send or the effect amount `target` to, in the
/// control's unit; `None` for a control the strip's LFOs carry (volume,
/// pan, cutoff, Q) or a switch.
#[must_use]
pub fn strip_control(s: &StripSettings, target: AutomationTarget) -> Option<f32> {
    Some(match target {
        AutomationTarget::EchoSend => s.echo_send,
        AutomationTarget::ReverbSend => s.reverb_send,
        AutomationTarget::ReverbMix => s.reverb_mix,
        AutomationTarget::DelayMix => s.delay_mix,
        AutomationTarget::DelayFeedback => s.delay_feedback,
        AutomationTarget::Saturation => saturation_amount(s) as f32,
        AutomationTarget::Bitcrush => s.crush,
        AutomationTarget::HardClip => s.clip,
        AutomationTarget::CompMix => s.comp_mix,
        _ => return None,
    })
}

/// `s` with the send or the effect amount `target` at `value` (the
/// inverse of [`strip_control`]); a control it does not carry is left.
pub fn set_strip_control(s: &mut StripSettings, target: AutomationTarget, value: f32) {
    match target {
        AutomationTarget::EchoSend => s.echo_send = value,
        AutomationTarget::ReverbSend => s.reverb_send = value,
        AutomationTarget::ReverbMix => s.reverb_mix = value,
        AutomationTarget::DelayMix => s.delay_mix = value,
        AutomationTarget::DelayFeedback => s.delay_feedback = value,
        AutomationTarget::Saturation => set_saturation(s, f64::from(value)),
        AutomationTarget::Bitcrush => s.crush = value,
        AutomationTarget::HardClip => s.clip = value,
        AutomationTarget::CompMix => s.comp_mix = value,
        _ => {}
    }
}

/// `x` as a fraction, 0–1: 0 when not finite.
fn fraction(x: f64) -> f64 {
    finite_or(x, 0.0).clamp(0.0, 1.0)
}

/// `x` as the strip plays it in the parameter `field` reads: `fallback` when
/// not finite, kept within that parameter's range (`StripSettings::MIN`,
/// `MAX`). A track's setting and its LFO's values both go through it.
fn guarded(x: f64, fallback: f64, field: fn(&StripSettings) -> f32) -> f32 {
    (finite_or(x, fallback) as f32).clamp(field(&StripSettings::MIN), field(&StripSettings::MAX))
}

/// What a note's parameter locks set on its track's strip while it plays: a
/// note of a track with locks gives all three, each either its lock or, with
/// `None`, the strip's own value, so a lock lasts until the next note. A
/// lock wins over the track's LFOs and the song's lanes ([`Self::hold`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StripLock {
    /// Filter cutoff, Hz.
    pub cutoff: Option<f32>,
    pub reverb_mix: Option<f32>,
    pub delay_mix: Option<f32>,
}

impl StripLock {
    /// The locks of `note`.
    #[must_use]
    pub fn of(note: &Note) -> Self {
        Self {
            cutoff: note.lock_cutoff_hz().map(|hz| hz as f32),
            reverb_mix: note.lock_reverb_mix().map(|mix| mix as f32),
            delay_mix: note.lock_delay_mix().map(|mix| mix as f32),
        }
    }

    /// Set the lockable values of `target` from this lock, `base` being the
    /// strip as its track sets it. A lock switches on what the track has off:
    /// the filter (a lowpass) and the reverb (a room); a delay of type
    /// `none` stays off.
    pub fn apply(&self, base: &StripSettings, target: &mut StripSettings) {
        // What the lock of the note before switched on goes back as the track has it.
        target.filter_on = base.filter_on;
        target.cutoff = base.cutoff;
        target.reverb_on = base.reverb_on;
        target.reverb_room = base.reverb_room;
        target.reverb_damping = base.reverb_damping;
        target.reverb_width = base.reverb_width;
        target.reverb_mix = base.reverb_mix;
        target.delay_mix = base.delay_mix;
        if self.cutoff.is_some() {
            target.filter_on = switch_value(true);
        }
        if self.reverb_mix.is_some() && !is_on(base.reverb_on) {
            let room = reverb_preset(ReverbType::Room);
            target.reverb_on = switch_value(true);
            target.reverb_room = room.room;
            target.reverb_damping = room.damping;
            target.reverb_width = room.width;
        }
        self.hold(target);
    }

    /// Set the locked values on `target` again, over what an LFO or a lane
    /// set on it; what is not locked is left.
    pub fn hold(&self, target: &mut StripSettings) {
        if let Some(hz) = self.cutoff {
            target.cutoff = hz;
        }
        if let Some(mix) = self.reverb_mix {
            target.reverb_mix = mix;
        }
        if let Some(mix) = self.delay_mix
            && is_on(target.delay_on)
        {
            target.delay_mix = mix;
        }
    }
}

/// What a track's LFOs set on its strip at each tick of a pass (each list is
/// empty when that LFO is off, else one value per tick).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StripLfo {
    pub track: usize,
    pub volume: Vec<f32>,
    pub pan: Vec<f32>,
    pub cutoff: Vec<f32>,
    pub q: Vec<f32>,
    /// The sends and effect amounts the track's LFOs and the song's lanes set
    /// ([`strip_control`]), one value per tick each, a control once at most.
    pub controls: Vec<(AutomationTarget, Vec<f32>)>,
}

impl StripLfo {
    /// Whether it sets nothing: every LFO off.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.volume.is_empty()
            && self.pan.is_empty()
            && self.cutoff.is_empty()
            && self.q.is_empty()
            && self.controls.is_empty()
    }

    /// The same without its volume LFO, as a silent track has it (its
    /// strip stays at 0); `None` when nothing is left.
    #[must_use]
    pub fn silenced(mut self) -> Option<Self> {
        self.volume.clear();
        (!self.is_empty()).then_some(self)
    }

    /// Apply the values of `tick` to `settings`.
    pub fn apply(&self, tick: usize, settings: &mut StripSettings) {
        let at = |values: &[f32]| values.get(tick).or(values.last()).copied();
        if let Some(v) = at(&self.volume) {
            settings.volume = v;
        }
        if let Some(v) = at(&self.pan) {
            settings.pan = v;
        }
        if let Some(v) = at(&self.cutoff) {
            settings.cutoff = v;
        }
        if let Some(v) = at(&self.q) {
            settings.q = v;
        }
        for (target, values) in &self.controls {
            if let Some(v) = at(values) {
                set_strip_control(settings, *target, v);
            }
        }
    }
}

/// The strip LFO values of `track` for `ticks` ticks from transport tick
/// `first_tick`; `None` when the track has no strip LFO.
#[must_use]
pub fn strip_lfo(index: usize, track: &Track, first_tick: u64, ticks: u32) -> Option<StripLfo> {
    let defaults = Track::default();
    let result = StripLfo {
        track: index,
        volume: lfo_values(track.volume_lfo.as_ref(), first_tick, ticks, |v| guarded(v, defaults.volume, |s| s.volume)),
        pan: lfo_values(track.pan_lfo.as_ref(), first_tick, ticks, |v| guarded(track.pan + v, defaults.pan, |s| s.pan)),
        cutoff: lfo_values(track.filter_cutoff_lfo.as_ref(), first_tick, ticks, |v| {
            guarded(track.filter_cutoff + v, ordrumbox_dsp::MIN_FILTER_FREQ, |s| s.cutoff)
        }),
        q: lfo_values(track.filter_q_lfo.as_ref(), first_tick, ticks, |v| {
            guarded(track.filter_q + v, ordrumbox_dsp::MIN_FILTER_Q, |s| s.q)
        }),
        controls: control_lfos(track, first_tick, ticks),
    };
    (!result.is_empty()).then_some(result)
}

/// The values the LFOs of `track`'s sends and delay give, those off left out.
fn control_lfos(track: &Track, first_tick: u64, ticks: u32) -> Vec<(AutomationTarget, Vec<f32>)> {
    // A slap is one echo: no feedback to set.
    let feedback = track.delay_feedback_lfo.as_ref().filter(|_| track.delay_type != DelayType::Slap);
    let lfos = [
        (AutomationTarget::EchoSend, track.echo_send_lfo.as_ref()),
        (AutomationTarget::ReverbSend, track.reverb_send_lfo.as_ref()),
        (AutomationTarget::DelayMix, track.delay_mix_lfo.as_ref()),
        (AutomationTarget::DelayFeedback, feedback),
    ];
    lfos.into_iter()
        .filter(|(_, lfo)| lfo.is_some())
        .map(|(target, lfo)| {
            let max = if target == AutomationTarget::DelayFeedback { DELAY_FEEDBACK_RANGE.1 } else { 1.0 };
            (target, lfo_values(lfo, first_tick, ticks, |v| fraction(v).min(max) as f32))
        })
        .collect()
}

/// The values of `lfo` (none when off) for `ticks` ticks from `first_tick`, through `map`.
fn lfo_values(lfo: Option<&Object>, first_tick: u64, ticks: u32, map: impl Fn(f64) -> f32) -> Vec<f32> {
    lfo.map_or_else(Vec::new, |lfo| {
        (0..u64::from(ticks)).map(|t| map(lfo::value(lfo, (first_tick + t) as f64))).collect()
    })
}

#[cfg(test)]
mod tests;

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

/// The strip parameters set for `track` on a new strip at `bpm`. Solo is not
/// a track setting: the caller silences the other tracks.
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
        s.volume = unmuted_volume(track);
    }
    if track.pan_lfo.is_none() {
        s.pan = guarded(track.pan, defaults.pan, |s| s.pan);
    }
    if track.mute {
        s.volume = 0.0;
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

/// The volume of `track`'s strip, its mute aside: within the strip's range,
/// the default's when it is not a number.
pub(crate) fn unmuted_volume(track: &Track) -> f32 {
    guarded(track.volume, Track::default().volume, |s| s.volume)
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
mod tests {
    use super::*;

    #[test]
    fn a_note_without_lock_puts_back_what_the_lock_before_switched_on() {
        let base = StripSettings { filter_on: 0.0, reverb_on: 0.0, ..StripSettings::default() };
        let mut target = base;
        let lock = StripLock { cutoff: Some(500.0), reverb_mix: Some(0.5), delay_mix: None };
        lock.apply(&base, &mut target);
        assert_eq!((target.filter_on, target.cutoff, target.reverb_on), (1.0, 500.0, 1.0));
        StripLock::default().apply(&base, &mut target);
        assert_eq!(target, base);
    }

    #[test]
    fn a_lock_holds_over_an_lfo_and_leaves_what_it_does_not_lock() {
        let lock = StripLock { cutoff: Some(500.0), reverb_mix: None, delay_mix: Some(0.7) };
        let mut target = StripSettings { cutoff: 3_000.0, reverb_mix: 0.4, delay_mix: 0.1, ..StripSettings::default() };
        lock.hold(&mut target);
        assert_eq!((target.cutoff, target.reverb_mix, target.delay_mix), (500.0, 0.4, 0.7));
        // A delay that is off stays off.
        let mut off = StripSettings { delay_on: 0.0, delay_mix: 0.1, ..StripSettings::default() };
        lock.hold(&mut off);
        assert_eq!(off.delay_mix, 0.1);
    }

    #[test]
    fn defaults_are_a_clean_strip() {
        let s = strip_settings(&Track::default(), 120.0);
        assert_eq!(s.cutoff, 20_000.0);
        assert_eq!((s.saturation_on, s.reverb_mix, s.delay_mix), (0.0, 0.0, 0.0));
        assert_eq!((s.volume, s.pan), (1.0, 0.0));
    }

    #[test]
    fn delay_follows_the_tempo() {
        let track = Track { delay_type: DelayType::PingPong, delay_beats: 0.5, delay_mix: 0.4, ..Track::default() };
        let s = strip_settings(&track, 120.0);
        assert_eq!((s.delay_left_seconds, s.delay_right_seconds, s.delay_mode, s.delay_mix), (0.25, 0.25, 2.0, 0.4));
        assert_eq!((s.delay_mono_in, s.delay_feedback), (1.0, 0.4));
    }

    #[test]
    fn a_delay_without_amount_is_set_up_silent_and_none_is_off() {
        let silent = strip_settings(&Track { delay_beats: 0.5, delay_mix: 0.0, ..Track::default() }, 120.0);
        assert_eq!((silent.delay_on, silent.delay_mix, silent.delay_left_seconds), (1.0, 0.0, 0.25));
        let none =
            Track { delay_type: DelayType::None, reverb_type: ReverbType::None, delay_mix: 0.5, ..Track::default() };
        let none = strip_settings(&none, 120.0);
        assert_eq!((none.delay_on, none.delay_mix, none.reverb_on, none.reverb_mix), (0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn the_saturation_amount_reads_back() {
        let mut s = StripSettings::default();
        assert_eq!(saturation_amount(&s), 0.0);
        set_saturation(&mut s, 0.25);
        assert_eq!((s.saturation_drive, s.saturation_on, saturation_amount(&s)), (2.5, 1.0, 0.25));
    }

    #[test]
    fn the_equalizer_is_flat_when_off_and_stays_in_its_range() {
        let track =
            Track { eq_low_db: 4.0, eq_mid_db: -30.0, eq_mid_hz: 400.0, eq_high_db: f64::NAN, ..Track::default() };
        let gains = |s: StripSettings| (s.eq_low_db, s.eq_mid_db, s.eq_high_db);
        let s = strip_settings(&track, 120.0);
        assert_eq!((gains(s), s.eq_mid_hz), ((4.0, -12.0, 0.0), 400.0));
        let off = Track { eq_on: false, ..track };
        assert_eq!(gains(strip_settings(&off, 120.0)), (0.0, 0.0, 0.0));
    }

    #[test]
    fn the_saturation_s_settings_stay_in_their_range_and_a_lane_leaves_them() {
        let track = Track {
            saturation_type: SaturationType::Fold,
            saturation_bias: 0.5,
            saturation_tone: f64::NAN,
            saturation_split_hz: 5.0,
            saturation_blend: 0.25,
            saturation_output_db: 40.0,
            ..Track::default()
        };
        let shape = |s: &StripSettings| {
            let levels = (s.saturation_blend, s.saturation_output_db);
            (s.saturation_type, s.saturation_bias, s.saturation_tone, s.saturation_split_hz, levels)
        };
        let expected = (4.0, 0.5, 0.0, 20.0, (0.25, 12.0));
        let mut s = strip_settings(&track, 120.0);
        assert_eq!((shape(&s), s.saturation_on), (expected, 0.0), "no drive: off");
        set_strip_control(&mut s, AutomationTarget::Saturation, 0.5);
        assert_eq!((shape(&s), s.saturation_on), (expected, 1.0));
    }

    #[test]
    fn the_bitcrush_and_clip_follow_the_saturation_led() {
        let crushed = Track { bitcrush: 0.4, hard_clip: 0.6, ..Track::default() };
        let on = strip_settings(&crushed, 120.0);
        assert_eq!((on.crush, on.clip), (0.4, 0.6));
        let off = strip_settings(&Track { saturation_on: false, ..crushed }, 120.0);
        assert_eq!((off.crush, off.clip), (0.0, 0.0));
    }

    #[test]
    fn the_compressor_takes_the_tracks_settings() {
        let track = Track { comp_mix: 0.7, comp_threshold_db: -30.0, comp_attack_ms: 5.0, ..Track::default() };
        let s = strip_settings(&track, 120.0);
        assert_eq!((s.comp_mix, s.comp_threshold_db, s.comp_ratio), (0.7, -30.0, 4.0));
        assert_eq!((s.comp_attack_seconds, s.comp_release_seconds), (0.005, 0.1));
        assert_eq!(strip_settings(&Track::default(), 120.0).comp_mix, 0.0);
    }

    #[test]
    fn each_delay_type_sounds_its_own() {
        let delay = |kind: DelayType| {
            let track = Track { delay_type: kind, delay_mix: 0.5, delay_feedback: 0.7, ..Track::default() };
            strip_settings(&track, 120.0)
        };
        let (slap, tape, ping_pong) = (delay(DelayType::Slap), delay(DelayType::Tape), delay(DelayType::PingPong));
        assert_eq!((slap.delay_feedback, slap.delay_wow_seconds), (0.0, 0.0));
        assert_eq!((tape.delay_feedback, tape.delay_wow_seconds, tape.delay_tone), (0.7, TAPE_WOW_SECONDS, TAPE_TONE));
        assert_eq!((ping_pong.delay_feedback, ping_pong.delay_mono_in), (0.7, 1.0));
    }

    #[test]
    fn a_delay_too_long_halves_its_beats() {
        assert_eq!(delay_beats_used(4.0, 120.0), 4.0);
        assert_eq!(delay_beats_used(4.0, 90.0), 2.0);
        assert_eq!(delay_beats_used(4.0, 20.0), 0.5);
        let track = Track { delay_beats: 4.0, delay_mix: 0.5, ..Track::default() };
        assert_eq!(strip_settings(&track, 60.0).delay_left_seconds, 2.0);
    }

    #[test]
    fn each_reverb_type_sounds_its_own() {
        let reverb = |reverb_type| strip_settings(&Track { reverb_type, reverb_mix: 0.5, ..Track::default() }, 120.0);
        use ReverbType::{Gated, Hall, Plate, Spring};
        assert!(reverb(Gated).reverb_gate_seconds > 0.0 && reverb(Hall).reverb_gate_seconds == 0.0);
        assert!(reverb(Spring).reverb_dispersion > 0.0 && reverb(Plate).reverb_dispersion == 0.0);
        assert!(reverb(Hall).reverb_predelay_seconds > reverb(Plate).reverb_predelay_seconds);
        assert_eq!(strip_settings(&Track::default(), 120.0).filter_on, 0.0);
    }

    #[test]
    fn volume_pan_cutoff_and_q_are_finite_and_in_range() {
        let wild = |volume, pan, filter_cutoff, filter_q| {
            let track =
                Track { volume, pan, filter_cutoff, filter_q, filter_type: FilterType::Lowpass, ..Track::default() };
            let s = strip_settings(&track, 120.0);
            [s.volume, s.pan, s.cutoff, s.q]
        };
        let (min, max) = (StripSettings::MIN, StripSettings::MAX);
        assert_eq!(wild(f64::NAN, f64::NAN, f64::NAN, f64::INFINITY), [1.0, 0.0, min.cutoff, min.q]);
        assert_eq!(wild(3.0, 2.0, 5.0, 50.0), [max.volume, max.pan, min.cutoff, max.q]);
        assert_eq!(wild(-1.0, -2.0, 90_000.0, 0.1), [min.volume, min.pan, max.cutoff, min.q]);
    }

    #[test]
    fn an_lfo_on_a_wild_setting_stays_in_range() {
        let lfo = ordrumbox_core::json::parse(r#"{"freq":1,"min":0,"max":0,"type":"sine"}"#).unwrap();
        let track = Track {
            pan: f64::NAN,
            filter_cutoff: 1.0,
            pan_lfo: lfo.as_object().cloned(),
            filter_cutoff_lfo: lfo.as_object().cloned(),
            ..Track::default()
        };
        let l = strip_lfo(0, &track, 0, 1).unwrap();
        assert_eq!((l.pan[0], l.cutoff[0]), (0.0, StripSettings::MIN.cutoff));
    }

    #[test]
    fn lfo_values_per_tick() {
        let lfo = ordrumbox_core::json::parse(r#"{"freq":1,"min":-0.5,"max":0.5,"type":"sine"}"#).unwrap();
        let track = Track { pan: 0.8, pan_lfo: lfo.as_object().cloned(), ..Track::default() };
        let four_beats = 4 * ordrumbox_core::steps::TICK;
        let l = strip_lfo(2, &track, 0, four_beats).unwrap();
        assert_eq!((l.track, l.pan.len(), l.volume.len()), (2, four_beats as usize, 0));
        assert_eq!(l.pan[0], 0.3); // sine starts at its minimum
        assert_eq!(l.pan[four_beats as usize / 2], 1.0); // 0.8 + 0.5, clamped
        assert!(strip_lfo(0, &Track::default(), 0, four_beats).is_none());
    }

    #[test]
    fn each_strip_lfo_fills_its_own_values_only() {
        let lfo = |min: f64, max: f64| {
            ordrumbox_core::json::parse(&format!(r#"{{"freq":1,"min":{min},"max":{max},"type":"sine"}}"#))
                .unwrap()
                .as_object()
                .cloned()
        };
        let ticks = ordrumbox_core::steps::TICK;
        let lengths = |track: &Track| {
            let l = strip_lfo(0, track, 0, ticks).unwrap();
            [l.volume.len(), l.pan.len(), l.cutoff.len(), l.q.len()]
        };
        let n = ticks as usize;
        assert_eq!(lengths(&Track { volume_lfo: lfo(0.0, 1.0), ..Track::default() }), [n, 0, 0, 0]);
        assert_eq!(lengths(&Track { pan_lfo: lfo(-1.0, 1.0), ..Track::default() }), [0, n, 0, 0]);
        assert_eq!(lengths(&Track { filter_cutoff_lfo: lfo(0.0, 1.0), ..Track::default() }), [0, 0, n, 0]);
        assert_eq!(lengths(&Track { filter_q_lfo: lfo(0.0, 1.0), ..Track::default() }), [0, 0, 0, n]);
        let silent = Track { volume_lfo: lfo(0.0, 1.0), ..Track::default() };
        assert!(strip_lfo(0, &silent, 0, ticks).unwrap().silenced().is_none(), "a silent track gets no volume LFO");
    }

    #[test]
    fn the_sends_and_the_delay_swing_between_the_ends_of_their_lfos() {
        let lfo = ordrumbox_core::json::parse(r#"{"sync":"1/1","min":0.2,"max":1}"#).unwrap().as_object().cloned();
        let mut track = Track {
            echo_send: 0.5,
            echo_send_lfo: lfo.clone(),
            reverb_send_lfo: lfo.clone(),
            delay_mix_lfo: lfo.clone(),
            delay_feedback_lfo: lfo,
            ..Track::default()
        };
        let half_cycle = 2 * ordrumbox_core::steps::TICK as usize;
        let at = |track: &Track, tick: usize| {
            let mut settings = strip_settings(track, 120.0);
            strip_lfo(0, track, 0, 4 * ordrumbox_core::steps::TICK).unwrap().apply(tick, &mut settings);
            [settings.echo_send, settings.reverb_send, settings.delay_mix, settings.delay_feedback]
        };
        assert_eq!(at(&track, 0), [0.2; 4], "in place of the track's own");
        assert_eq!(at(&track, half_cycle), [1.0, 1.0, 1.0, 0.95], "the feedback at its highest");
        track.delay_type = DelayType::Slap;
        assert_eq!(at(&track, half_cycle)[3], 0.0, "a slap is one echo");
    }

    /// A track setting the strip plays as one of its parameters: the key,
    /// the parameter, and the factor from the track's unit to the strip's.
    type Mapped = (&'static str, fn(&StripSettings) -> f32, f64);

    /// The settings `strip_settings` bounds with `guarded`: the strip's range
    /// is the clamp, so it must be the one an edit clamps to.
    const GUARDED: [Mapped; 12] = [
        ("pan", |s| s.pan, 1.0),
        ("filterCutoff", |s| s.cutoff, 1.0),
        ("filterQ", |s| s.q, 1.0),
        ("eqLowDb", |s| s.eq_low_db, 1.0),
        ("eqMidDb", |s| s.eq_mid_db, 1.0),
        ("eqMidHz", |s| s.eq_mid_hz, 1.0),
        ("eqHighDb", |s| s.eq_high_db, 1.0),
        ("saturationBias", |s| s.saturation_bias, 1.0),
        ("saturationTone", |s| s.saturation_tone, 1.0),
        ("saturationSplitHz", |s| s.saturation_split_hz, 1.0),
        ("saturationBlend", |s| s.saturation_blend, 1.0),
        ("saturationOutputDb", |s| s.saturation_output_db, 1.0),
    ];

    /// The other settings played as one parameter: what an edit allows must
    /// fit in the strip's range (the volume's goes higher, for its LFO).
    const WITHIN: [Mapped; 13] = [
        ("volume", |s| s.volume, 1.0),
        ("compMix", |s| s.comp_mix, 1.0),
        ("compThresholdDb", |s| s.comp_threshold_db, 1.0),
        ("compRatio", |s| s.comp_ratio, 1.0),
        ("compAttackMs", |s| s.comp_attack_seconds, 0.001),
        ("compReleaseMs", |s| s.comp_release_seconds, 0.001),
        ("duckAmount", |s| s.duck_amount, 1.0),
        ("duckReleaseMs", |s| s.duck_release_seconds, 0.001),
        ("delayFeedback", |s| s.delay_feedback, 1.0),
        ("delayMix", |s| s.delay_mix, 1.0),
        ("reverbMix", |s| s.reverb_mix, 1.0),
        ("bitcrush", |s| s.crush, 1.0),
        ("hardClip", |s| s.clip, 1.0),
    ];

    /// The range of `key` an edit clamps to, in the strip's unit.
    fn track_range(key: &str, factor: f64) -> (f32, f32) {
        let (min, max) = Track::value_range(key).unwrap_or_else(|| panic!("{key} has no range"));
        ((min * factor) as f32, (max * factor) as f32)
    }

    fn strip_range(field: fn(&StripSettings) -> f32) -> (f32, f32) {
        (field(&StripSettings::MIN), field(&StripSettings::MAX))
    }

    #[test]
    fn a_guarded_setting_has_the_range_of_its_edit() {
        for (key, field, factor) in GUARDED {
            assert_eq!(track_range(key, factor), strip_range(field), "{key}");
        }
    }

    #[test]
    fn what_an_edit_allows_the_strip_plays() {
        for (key, field, factor) in WITHIN {
            let ((min, max), (strip_min, strip_max)) = (track_range(key, factor), strip_range(field));
            assert!(strip_min <= min && max <= strip_max, "{key}: {min}..{max} outside {strip_min}..{strip_max}");
        }
    }
}

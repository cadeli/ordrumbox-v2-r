//! Offline renders: a pattern or a song
//! through the same engine as playback, as fast as it computes, at the rate
//! of its `RenderSetup`.
//! The length is the pattern's loops or the song's measures, without a tail.

use std::borrow::Cow;
use std::sync::Arc;

use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Library, LoopVariation, Rng, Scales, song::playing_bpm, steps::MEASURE_TICKS};

use crate::controller::{Controller, Mode};
use crate::engine::{EVERY_TRACK, HostMix};
use crate::kit::SampleBank;
use crate::pass::{frames_per_tick, song_strips};
use crate::synth_preset::SynthPresets;
use ordrumbox_core::track::MAX_TRACKS;
use ordrumbox_dsp::{MasterSettings, ReturnSettings};

/// Sample rate of the exports.
pub const EXPORT_RATE: u32 = 44_100;
/// Frames rendered per engine call (the callback size of playback).
const CHUNK: usize = 512;

/// What a render needs besides the library.
#[derive(Debug, Clone)]
pub struct RenderSetup {
    pub bank: Arc<SampleBank>,
    pub scales: Scales,
    pub synths: SynthPresets,
    /// Kit the tracks get their samples from.
    pub kit: String,
    pub sample_rate: u32,
    /// Seed of the random choices (sound assignment, probabilities, variations).
    pub seed: u64,
    /// The master bus the mix goes through; the stems are taken before it.
    pub master: MasterSettings,
    /// The shared echo and reverb the tracks send to.
    pub returns: ReturnSettings,
    /// The tracks placed for headphones, not panned.
    pub is_binaural: bool,
}

/// Frames of `ticks` ticks at `bpm`, not rounded: a pattern takes the
/// whole frames under it, a song the frames that cover it.
fn exact_frames(ticks: f64, bpm: f64, rate: u32) -> f64 {
    ticks * frames_per_tick(bpm, f64::from(rate))
}

/// Called before each pass of a pattern render is built, with its number:
/// where the tracks in auto mode get their new lines, and what Perform mode
/// plays in that pass. It changes the render's own copy of the library,
/// never the caller's.
pub type BeforePass<'a> = &'a mut dyn FnMut(&mut Library, usize, u64) -> LoopVariation;

/// A stereo signal, left then right.
pub type Stereo = (Vec<f32>, Vec<f32>);

/// What a render gives back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Output {
    /// The mix, through the master bus.
    Mix,
    /// Each track apart, as its strip leaves it: before the master bus.
    Stems { track_count: usize },
}

/// `length` frames of `library` playing `mode` from a cold start with
/// `setup`, as playback gives them: the mix, or each track apart
/// (`output`), with `before_pass` called before each pass of a pattern.
fn render(
    library: &Library,
    mode: Mode,
    length: usize,
    output: Output,
    setup: &RenderSetup,
    mut before_pass: Option<BeforePass<'_>>,
) -> (Stereo, Vec<Stereo>) {
    let mut library = Cow::Borrowed(library);
    let mut loop_start = |library: &mut Cow<'_, Library>, controller: &mut Controller, number: u64| {
        if let (Some(hook), Mode::Pattern(p)) = (before_pass.as_mut(), mode) {
            controller.set_variation(number, hook(library.to_mut(), p, number));
        }
    };
    let (mut controller, mut audio) = Controller::with_rng(
        // A sample rate is a whole number far under 2^24: exact in an f32.
        setup.sample_rate as f32,
        setup.bank.clone(),
        setup.scales.clone(),
        setup.synths.clone(),
        Rng::new(setup.seed),
    );
    controller.set_kit(&setup.kit);
    controller.set_binaural(setup.is_binaural);
    audio.settle_output(setup.master, setup.returns);
    let track_count = match output {
        Output::Mix => 0,
        Output::Stems { track_count } => track_count.min(MAX_TRACKS),
    };
    // Every track split from the mix: each is given to `aux`.
    audio.set_host_mix(HostMix { split: if track_count == 0 { 0 } else { EVERY_TRACK }, ..HostMix::default() });
    loop_start(&mut library, &mut controller, 0);
    controller.play(&library, mode);
    // The mix comes out late: that much more is rendered, and taken off its start.
    let late = audio.latency_frames();
    let rendered = length + late;
    let (mut left, mut right) = (vec![0.0; rendered], vec![0.0; rendered]);
    let mut stems: Vec<Stereo> = (0..track_count).map(|_| (vec![0.0; length], vec![0.0; length])).collect();
    for from in (0..rendered).step_by(CHUNK) {
        let to = (from + CHUNK).min(rendered);
        if let Some(number) = controller.pending_pass() {
            loop_start(&mut library, &mut controller, number);
        }
        controller.update(&library);
        audio.render_split(&mut left[from..to], &mut right[from..to], |track, at, l, r| {
            if let Some((stem_left, stem_right)) = stems.get_mut(track) {
                // On time, a stem ends before the mix does.
                let start = (from + at).min(length);
                let frames = l.len().min(length - start);
                stem_left[start..start + frames].copy_from_slice(&l[..frames]);
                stem_right[start..start + frames].copy_from_slice(&r[..frames]);
            }
        });
    }
    left.drain(..late);
    right.drain(..late);
    ((left, right), stems)
}

/// Frames a pattern played `loops` times lasts.
fn pattern_length(library: &Library, index: usize, loops: u32, rate: u32) -> Option<usize> {
    let pattern = library.patterns.get(index)?;
    let ticks = f64::from(pattern.beat_count()) * f64::from(TICK) * f64::from(loops.max(1));
    // Positive and far below `usize::MAX`: the cast is exact.
    Some(exact_frames(ticks, playing_bpm(library.bpm), rate).floor() as usize)
}

/// Frames song `index` lasts, `None` without a playable clip.
fn song_length(library: &Library, index: usize, rate: u32) -> Option<usize> {
    let song = library.songs.get(index)?;
    if !song.clips.iter().any(|c| library.patterns.iter().any(|p| p.id == c.pattern_id)) {
        return None; // no playable clip
    }
    let measures = song.length_measures().max(1.0);
    let ticks = (measures * f64::from(MEASURE_TICKS)).ceil();
    // Positive and far below `usize::MAX`: the cast is exact.
    Some(exact_frames(ticks, playing_bpm(song.bpm), rate).ceil() as usize)
}

/// The most memory a render takes, bytes: of a mix, over six hours, more than
/// a WAV file holds; of stems, less by their number. Whoever renders a
/// library read from a file checks it first ([`mix_bytes`], [`stems_bytes`]).
pub const MAX_RENDER_BYTES: u64 = 8 << 30;

/// The memory `track_count` stereo signals of `length` frames take, bytes.
fn signal_bytes(length: usize, track_count: usize) -> u64 {
    let frame_bytes = 2 * size_of::<f32>() as u64;
    (length as u64).saturating_mul(track_count as u64).saturating_mul(frame_bytes)
}

/// Frames `mode` lasts, a pattern played `loops` times; `None` when there is nothing to play.
fn mode_length(library: &Library, mode: Mode, loops: u32, rate: u32) -> Option<usize> {
    match mode {
        Mode::Pattern(index) => pattern_length(library, index, loops, rate),
        Mode::Song(index) => song_length(library, index, rate),
    }
}

/// The memory the mix of `mode` takes to render, a pattern played `loops` times, bytes.
#[must_use]
pub fn mix_bytes(library: &Library, mode: Mode, loops: u32, rate: u32) -> Option<u64> {
    Some(signal_bytes(mode_length(library, mode, loops, rate)?, 1))
}

/// The memory the stems of `mode` take to render, the mix beside them, bytes.
#[must_use]
pub fn stems_bytes(library: &Library, mode: Mode, rate: u32) -> Option<u64> {
    let track_count = stem_names(library, mode)?.len();
    Some(signal_bytes(mode_length(library, mode, 1, rate)?, track_count.min(MAX_TRACKS) + 1))
}

/// The name of each stem of `mode`, in their order: the tracks of a pattern,
/// or the instruments of a song (its strips, one per track name).
#[must_use]
pub fn stem_names(library: &Library, mode: Mode) -> Option<Vec<&str>> {
    let patterns = &library.patterns;
    Some(match mode {
        Mode::Pattern(index) => patterns.get(index)?.tracks.iter().map(|t| t.name.as_str()).collect(),
        Mode::Song(index) => {
            let strips = song_strips(library.songs.get(index)?, patterns);
            strips.into_iter().map(|(p, t)| patterns[p].tracks[t].name.as_str()).collect()
        }
    })
}

/// Pattern `index` played `loops` times; `before_pass`
/// regenerates its auto-mode tracks loop after loop.
pub fn render_pattern(
    library: &Library,
    index: usize,
    loops: u32,
    setup: &RenderSetup,
    before_pass: Option<BeforePass<'_>>,
) -> Option<Stereo> {
    let length = pattern_length(library, index, loops, setup.sample_rate)?;
    Some(render(library, Mode::Pattern(index), length, Output::Mix, setup, before_pass).0)
}

/// Song `index`, its whole song once.
pub fn render_song(library: &Library, index: usize, setup: &RenderSetup) -> Option<Stereo> {
    let length = song_length(library, index, setup.sample_rate)?;
    Some(render(library, Mode::Song(index), length, Output::Mix, setup, None).0)
}

/// Pattern `index` played once, each of its tracks apart (see [`Output::Stems`]),
/// in the order of the tracks, all as long as the pattern; `before_pass` as in
/// [`render_pattern`].
pub fn render_pattern_stems(
    library: &Library,
    index: usize,
    setup: &RenderSetup,
    before_pass: Option<BeforePass<'_>>,
) -> Option<Vec<Stereo>> {
    let length = pattern_length(library, index, 1, setup.sample_rate)?;
    let track_count = library.patterns.get(index)?.tracks.len();
    Some(render(library, Mode::Pattern(index), length, Output::Stems { track_count }, setup, before_pass).1)
}

/// Song `index`, its whole song once, each instrument apart: the tracks of
/// one name over its patterns are one stem ([`stem_names`]).
pub fn render_song_stems(library: &Library, index: usize, setup: &RenderSetup) -> Option<Vec<Stereo>> {
    let length = song_length(library, index, setup.sample_rate)?;
    let track_count = stem_names(library, Mode::Song(index))?.len();
    Some(render(library, Mode::Song(index), length, Output::Stems { track_count }, setup, None).1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{BankSample, KitSample};
    use ordrumbox_dsp::SampleBuffer;

    fn setup() -> RenderSetup {
        let instrument = KitSample {
            key: Some("KICK".into()),
            display_name: "k".into(),
            path: "k".into(),
            decay_ms: Some(200.0),
            ..Default::default()
        };
        let buffer = SampleBuffer::mono(vec![0.5; 2000], 44_100);
        RenderSetup {
            bank: Arc::new(SampleBank::from_samples(vec![BankSample {
                kit: "x".into(),
                sample: instrument,
                buffer: buffer.into(),
            }])),
            scales: Scales::default(),
            synths: SynthPresets::default(),
            kit: "x".into(),
            sample_rate: EXPORT_RATE,
            seed: 7,
            master: Default::default(),
            returns: Default::default(),
            is_binaural: false,
        }
    }

    #[test]
    fn a_binaural_render_places_a_panned_track_and_leaves_one_ahead() {
        let render = |pan: f64, is_binaural: bool| {
            let json = format!(
                r#"{{"patterns":[{{"name":"p","beatCount":1,"tracks":[{{"name":"KICK","pan":{pan},"notes":[{{}}]}}]}}]}}"#
            );
            let (library, _) = Library::parse(&json).unwrap();
            render_pattern(&library, 0, 1, &RenderSetup { is_binaural, ..setup() }, None).unwrap()
        };
        let energy = |ear: &[f32]| ear.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
        let (left, right) = render(-1.0, false);
        assert!(energy(&right) < energy(&left) * 1e-6, "panned: one ear hears nothing");
        let (left, right) = render(-1.0, true);
        assert!(energy(&right) > energy(&left) * 0.3, "placed: both hear it, {} {}", energy(&left), energy(&right));
        let start = |ear: &[f32]| ear.iter().position(|s| s.abs() > 1e-3).unwrap();
        assert!((20..40).contains(&(start(&right) - start(&left))), "{} {}", start(&left), start(&right));
        let (left, right) = render(0.0, true);
        assert!(left.iter().zip(&right).all(|(l, r)| (l - r).abs() < 1e-6));
    }

    #[test]
    fn lengths_and_repeatability() {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"id":"p","name":"p","bpm":100,"beatCount":3,"tracks":[{"name":"KICK","notes":[{},{"beat":1}]}]}],
                "songs":[{"id":"s","name":"s","bpm":90,"clips":[{"pattern":"p","startMeasure":1,"measureCount":2}]}]}"#,
        )
        .unwrap();
        let setup = setup();
        let (left, _) = render_pattern(&library, 0, 2, &setup, None).unwrap();
        // 3 beats × 2 loops at 100 bpm = 3.6 s.
        assert_eq!(left.len(), 158_760);
        // Two channels of 4 bytes a sample; the stem of its one track, beside the mix.
        assert_eq!(mix_bytes(&library, Mode::Pattern(0), 2, EXPORT_RATE), Some(158_760 * 8));
        assert_eq!(stems_bytes(&library, Mode::Pattern(0), EXPORT_RATE), Some(158_760 / 2 * 8 * 2));
        assert_eq!(mix_bytes(&library, Mode::Pattern(9), 2, EXPORT_RATE), None);
        assert!(left.iter().any(|s| s.abs() > 0.01));
        assert_eq!(render_pattern(&library, 0, 2, &setup, None).unwrap().0, left, "same seed, same render");
        // The hook runs before each pass, on a copy.
        let mut passes = Vec::new();
        let mut hook = |library: &mut Library, p: usize, number: u64| {
            library.patterns[p].tracks[0].notes.clear();
            passes.push(number);
            LoopVariation::new()
        };
        let (silent, _) = render_pattern(&library, 0, 2, &setup, Some(&mut hook)).unwrap();
        assert!(silent.iter().all(|s| s.abs() < 1e-6));
        // (the engine asks for the third pass ahead, before the render ends)
        assert!(passes.starts_with(&[0, 1, 2]), "{passes:?}");
        assert_eq!(library.patterns[0].tracks[0].notes.len(), 2);
        // 3 measures at 90 bpm = 8 s; the first measure is silent.
        let (song, _) = render_song(&library, 0, &setup).unwrap();
        assert_eq!(song.len(), 352_800);
        assert!(song[..117_000].iter().all(|s| s.abs() < 1e-6));
        assert!(song[117_600..].iter().any(|s| s.abs() > 0.01));
        assert!(render_song(&library, 3, &setup).is_none());
    }

    #[test]
    fn stems_give_each_track_apart_as_long_as_the_render() {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"id":"p","name":"p","bpm":100,"beatCount":3,"tracks":[
                {"name":"KICK","notes":[{}]},{"name":"SNARE","notes":[]}]}],
                "songs":[{"id":"s","name":"s","bpm":90,"clips":[{"pattern":"p","startMeasure":1,"measureCount":1}]}]}"#,
        )
        .unwrap();
        let setup = setup();
        let stems = render_pattern_stems(&library, 0, &setup, None).unwrap();
        let (mix, _) = render_pattern(&library, 0, 1, &setup, None).unwrap();
        assert_eq!(stems.len(), 2);
        assert!(stems.iter().all(|(l, r)| l.len() == mix.len() && r.len() == mix.len()));
        assert!(stems[0].0.iter().any(|s| s.abs() > 0.01), "the kick is heard");
        assert!(stems[1].0.iter().all(|s| s.abs() < 1e-6), "the snare has no note");
        let song = render_song_stems(&library, 0, &setup).unwrap();
        assert_eq!(song.len(), 2);
        assert!(song[0].0[..44_000].iter().all(|s| s.abs() < 1e-6), "the first measure is silent");
        assert!(song[0].0.iter().any(|s| s.abs() > 0.01));
        assert!(render_pattern_stems(&library, 5, &setup, None).is_none());
    }
}

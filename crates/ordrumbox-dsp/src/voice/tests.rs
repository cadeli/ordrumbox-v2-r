
use super::*;

const RATE: f32 = 1000.0;
/// [`RATE`], as a sample's own rate.
const SAMPLE_RATE: u32 = 1000;

/// The gain of each side of a voice panned to the middle.
fn center() -> f32 {
    std::f32::consts::FRAC_PI_4.cos()
}

fn ones(frames: usize) -> SampleBuffer {
    SampleBuffer::mono(vec![1.0; frames], SAMPLE_RATE)
}

fn params() -> VoiceStart {
    VoiceStart {
        sample: 0,
        track: 0,
        ratio: 1.0,
        peak: 1.0,
        decay_seconds: 0.1,
        pan: 0.0,
        delay_frames: 0,
        length_seconds: 0.0,
        shape: SampleShape::default(),
    }
}

fn render(voice: &mut SampleVoice, buffer: &SampleBuffer, frames: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    voice.render(buffer, &mut l, &mut r);
    (l, r)
}

#[test]
fn envelope_rises_then_decays_to_minus_60_db() {
    let buffer = ones(1000);
    let mut voice = SampleVoice::default();
    voice.start(&params(), &buffer, RATE, 1);
    let (l, _) = render(&mut voice, &buffer, 200);
    let center = center();
    assert_eq!(l[0], 0.0); // attack starts from silence
    assert!((l[5] / center - 1.0).abs() < 1e-3, "peak after 5 ms: {}", l[5]);
    // Last frame of the 100 ms decay, one step above -60 dB.
    assert!((l[104] / center / MIN_GAIN - 1.0).abs() < 0.1, "-60 dB after the decay: {}", l[104]);
    assert!(!voice.is_active());
    assert_eq!(l[150], 0.0);
}

#[test]
fn delay_and_ratio() {
    let buffer = ones(10);
    let mut voice = SampleVoice::default();
    voice.start(&VoiceStart { ratio: 2.0, delay_frames: 3, decay_seconds: 10.0, ..params() }, &buffer, RATE, 1);
    let (l, _) = render(&mut voice, &buffer, 20);
    assert_eq!(&l[..4], &[0.0; 4]);
    assert!(l[4] > 0.0);
    assert_eq!(l[9], 0.0, "10 frames read at ratio 2 last 5 output frames");
}

#[test]
fn stereo_panner_is_equal_power() {
    let [l, _, r, _] = mono_panner(0.0);
    assert!((l - r).abs() < 1e-6 && (l - 0.70710677).abs() < 1e-6);
    assert!(mono_panner(-1.0)[2].abs() < 1e-6);
    assert_eq!(stereo_panner(0.0), [1.0, (FRAC_PI_2).cos(), 0.0, 1.0]);
    let [ll, rl, lr, rr] = stereo_panner(1.0);
    assert!(ll.abs() < 1e-6 && rl == 0.0 && (lr - 1.0).abs() < 1e-6 && rr == 1.0);
}

#[test]
fn release_fades_in_15_ms() {
    let buffer = ones(1000);
    let mut voice = SampleVoice::default();
    voice.start(&VoiceStart { decay_seconds: 10.0, ..params() }, &buffer, RATE, 1);
    render(&mut voice, &buffer, 10);
    voice.release(RATE);
    let (l, _) = render(&mut voice, &buffer, 30);
    assert!(l[14] < 0.002 && !voice.is_active());
}

/// A ramp of `frames` frames, 0, 1, 2…: each frame says where it was read.
fn ramp(frames: usize) -> SampleBuffer {
    SampleBuffer::mono((0..frames).map(|i| i as f32).collect(), SAMPLE_RATE)
}

fn shaped(shape: SampleShape) -> VoiceStart {
    VoiceStart { decay_seconds: 10.0, shape: SampleShape { attack_seconds: 0.001, ..shape }, ..params() }
}

#[test]
fn start_and_end_cut_the_region() {
    let buffer = ramp(100);
    let mut voice = SampleVoice::default();
    voice.start(
        &shaped(SampleShape { start_seconds: 0.02, end_seconds: Some(0.04), ..SampleShape::default() }),
        &buffer,
        RATE,
        1,
    );
    let (l, _) = render(&mut voice, &buffer, 60);
    assert!(l[0] == 0.0 && l[1] > 0.0, "the first read frame is frame 20, not 0");
    assert_eq!(l[21], 0.0, "stops at the end, after 20 frames");
    assert!(!voice.is_active());
}

#[test]
fn reverse_reads_the_region_backwards() {
    let buffer = ramp(100);
    let mut voice = SampleVoice::default();
    voice.start(
        &shaped(SampleShape { end_seconds: Some(0.05), reverse: true, ..SampleShape::default() }),
        &buffer,
        RATE,
        1,
    );
    let (l, _) = render(&mut voice, &buffer, 80);
    // Frame 49 first, then 48…: the ramp falls while the gain is steady.
    assert!(l[20] > l[30] && l[30] > l[40], "{} {} {}", l[20], l[30], l[40]);
    assert_eq!(l[60], 0.0, "ends after the 50 frames of the region");
}

#[test]
fn a_loop_plays_until_the_decay_ends() {
    let buffer = ones(10);
    let mut voice = SampleVoice::default();
    voice.start(&shaped(SampleShape { looping: true, ..SampleShape::default() }), &buffer, RATE, 1);
    let (l, _) = render(&mut voice, &buffer, 5000);
    assert!(l[500] > 0.0 && l[900] > 0.0, "still playing long after the 10 frames");
    assert!(l[4900] > 0.0 && voice.is_active(), "the 10 s decay is far from over");
}

/// Where a voice of `shape` reads, frame by frame, over `frames` frames
/// of a 100-frame sample: a ramp's level over a flat one's.
fn read_positions(shape: SampleShape, frames: usize) -> Vec<f32> {
    let (ramp, flat) = (ramp(100), ones(100));
    let (mut a, mut b) = (SampleVoice::default(), SampleVoice::default());
    a.start(&shaped(shape), &ramp, RATE, 1);
    b.start(&shaped(shape), &flat, RATE, 1);
    let (l, _) = render(&mut a, &ramp, frames);
    let (gain, _) = render(&mut b, &flat, frames);
    l.iter().zip(&gain).map(|(v, g)| if *g > 0.0 { v / g } else { -1.0 }).collect()
}

#[test]
fn a_loop_inside_the_region_plays_its_way_in_then_loops() {
    let (loop_start, loop_end) = (Some(0.06), Some(0.08));
    let shape = SampleShape {
        looping: true,
        loop_start_seconds: loop_start,
        loop_end_seconds: loop_end,
        ..SampleShape::default()
    };
    let read = read_positions(shape, 600);
    assert!((read[10] - 10.0).abs() < 1e-3 && (read[50] - 50.0).abs() < 1e-3, "from the start: {read:?}");
    let looped = &read[100..];
    assert!(looped.iter().all(|&p| (60.0..80.0).contains(&p)), "then frames 60 to 80 only");
    // Backwards: from the region's end down into the loop, then the loop.
    let read = read_positions(SampleShape { reverse: true, ..shape }, 600);
    assert!((read[5] - 94.0).abs() < 1e-3, "from the end: {}", read[5]);
    assert!(read[100..].iter().all(|&p| (60.0..80.0).contains(&p)));
    // Without loop points, the whole region loops, as before.
    let whole = read_positions(SampleShape { looping: true, ..SampleShape::default() }, 600);
    assert!(whole[150..].iter().any(|&p| p < 20.0) && whole[150..].iter().any(|&p| p > 80.0));
}

#[test]
fn loop_points_are_kept_inside_the_region() {
    // A loop end past the region's end, a loop start before its start.
    let shape = SampleShape {
        start_seconds: 0.02,
        end_seconds: Some(0.05),
        looping: true,
        loop_start_seconds: Some(0.0),
        loop_end_seconds: Some(0.09),
        ..SampleShape::default()
    };
    let read = read_positions(shape, 400);
    let outside: Vec<_> = read.iter().enumerate().skip(1).filter(|(_, p)| !(20.0..50.0).contains(*p)).take(5).collect();
    assert!(outside.is_empty(), "within frames 20 to 50: {outside:?}");
}

#[test]
fn hold_keeps_the_peak_before_the_decay() {
    let buffer = ones(1000);
    let mut voice = SampleVoice::default();
    let shape = SampleShape { hold_seconds: 0.1, ..SampleShape::default() };
    voice.start(&VoiceStart { decay_seconds: 0.1, shape, ..params() }, &buffer, RATE, 1);
    let (l, _) = render(&mut voice, &buffer, 300);
    let center = center();
    assert!((l[50] / center - 1.0).abs() < 1e-3 && (l[100] / center - 1.0).abs() < 1e-3, "{} {}", l[50], l[100]);
    assert!(l[150] < l[100] * 0.5, "the decay has begun: {}", l[150]);
}

#[test]
fn a_gated_voice_holds_until_the_note_ends() {
    let buffer = ones(100);
    let mut voice = SampleVoice::default();
    let shape = SampleShape { gated: true, looping: true, ..SampleShape::default() };
    voice.start(&VoiceStart { decay_seconds: 0.1, length_seconds: 0.3, shape, ..params() }, &buffer, RATE, 1);
    let (l, _) = render(&mut voice, &buffer, 600);
    let center = center();
    assert!((l[290] / center - 1.0).abs() < 1e-3, "still at the peak just before the note ends: {}", l[290]);
    assert!(l[350] < l[290] * 0.5, "the decay follows the note end: {}", l[350]);
    assert!(!voice.is_active());
}

#[test]
fn a_loop_crossfades_its_ends_without_a_jump() {
    // A ramp's ends are far apart: a hard loop jumps by the whole ramp.
    let buffer = ramp(100);
    for reverse in [false, true] {
        let mut voice = SampleVoice::default();
        let shape = SampleShape { looping: true, reverse, ..SampleShape::default() };
        voice.start(&shaped(shape), &buffer, RATE, 1);
        let (l, _) = render(&mut voice, &buffer, 600);
        let center = center();
        let jump = l[20..500].windows(2).map(|w| (w[1] - w[0]).abs() / center).fold(0.0, f32::max);
        assert!(jump < 10.0, "reverse {reverse}: the loop seam jumps by {jump}");
    }
}

#[test]
fn inaudible_or_empty_starts_nothing() {
    let mut voice = SampleVoice::default();
    voice.start(&VoiceStart { peak: 0.0, ..params() }, &ones(10), RATE, 1);
    assert!(!voice.is_active());
    voice.start(&params(), &SampleBuffer::default(), RATE, 1);
    assert!(!voice.is_active());
}

#[test]
fn a_loop_crossfades_both_sides_alike() {
    let ramp: Vec<f32> = (0..100).map(|i| i as f32).collect();
    let buffer = SampleBuffer::from_channels(ramp.clone(), Some(ramp), SAMPLE_RATE);
    let mut voice = SampleVoice::default();
    voice.start(&shaped(SampleShape { looping: true, ..SampleShape::default() }), &buffer, RATE, 1);
    let (l, r) = render(&mut voice, &buffer, 600);
    let apart = l.iter().zip(&r).map(|(l, r)| (l - r).abs()).fold(0.0, f32::max);
    assert!(l[200] > 0.0 && apart < 1e-3, "{apart}");
}

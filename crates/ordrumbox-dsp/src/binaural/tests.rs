use super::*;

const RATE: f32 = 48_000.0;

/// `input` (left and right the same) placed at `side`, `distance`.
fn placed(input: &[f32], side: f64, distance: f64) -> (Vec<f32>, Vec<f32>) {
    let mut binaural = Binaural::new(RATE);
    binaural.settle(true);
    let (mut left, mut right) = (input.to_vec(), input.to_vec());
    for (l, r) in left.chunks_mut(MAX_BLOCK).zip(right.chunks_mut(MAX_BLOCK)) {
        binaural.process(true, Place { side, distance }, l, r);
    }
    (left, right)
}

fn click(frames: usize) -> Vec<f32> {
    let mut input = vec![0.0; frames];
    input[0] = 1.0;
    input
}

/// The frames of the direct sound, ahead of every reflection.
const DIRECT: usize = 150;

fn loudest(signal: &[f32]) -> usize {
    (0..signal.len()).max_by(|&a, &b| signal[a].abs().total_cmp(&signal[b].abs())).unwrap()
}

/// The level of a sine of `hz` in the direct sound of a click, dB.
fn level_at(click: &[f32], hz: f64) -> f64 {
    let step = 2.0 * PI * hz / f64::from(RATE);
    let sum = |wave: fn(f64) -> f64| {
        click[..DIRECT].iter().enumerate().map(|(i, &s)| f64::from(s) * wave(step * i as f64)).sum::<f64>()
    };
    20.0 * sum(f64::cos).hypot(sum(f64::sin)).log10()
}

#[test]
fn a_sound_ahead_is_the_same_in_both_ears_and_as_it_was() {
    let (left, right) = placed(&click(2_048), 0.0, NEAREST);
    assert_eq!(left, right);
    let at = loudest(&left);
    assert!((left[at] - 1.0).abs() < 1e-6, "{}", left[at]);
    let rest = left[..DIRECT].iter().enumerate().filter(|(i, _)| *i != at);
    assert!(rest.map(|(_, s)| s.abs()).fold(0.0, f32::max) < 1e-6, "late, nothing else");
}

#[test]
fn a_sound_at_one_side_is_early_and_bright_in_its_ear() {
    let (left, right) = placed(&click(2_048), 1.0, NEAREST);
    let late = (loudest(&left) as f64 - loudest(&right) as f64) / f64::from(RATE) * 1e6;
    assert!((600.0..720.0).contains(&late), "a head's width: {late} µs");
    let between = |hz: f64| level_at(&right, hz) - level_at(&left, hz);
    assert!(between(150.0).abs() < 1.5, "the lows go round the head: {} dB", between(150.0));
    assert!((10.0..20.0).contains(&between(6_000.0)), "the highs do not: {} dB", between(6_000.0));
    let (other_left, other_right) = placed(&click(2_048), -1.0, NEAREST);
    for (a, b) in left.iter().zip(&other_right).chain(right.iter().zip(&other_left)) {
        assert!((a - b).abs() < 1e-6, "the left mirrors the right");
    }
}

#[test]
fn a_sound_keeps_its_tone_all_round() {
    for side in [-1.0, -0.6, -0.2, 0.1, 0.5, 0.9] {
        let (left, right) = placed(&click(2_048), side, NEAREST);
        for hz in [100.0, 1_000.0, 4_000.0, 10_000.0] {
            let power = |ear: &[f32]| 10f64.powf(level_at(ear, hz) / 10.0);
            let both = 10.0 * ((power(&left) + power(&right)) / 2.0).log10();
            assert!(both.abs() < 1.3, "{side} at {hz} Hz: {both} dB");
        }
    }
}

#[test]
fn a_sound_further_away_has_more_of_the_room() {
    let room = |distance: f64| {
        let (left, _) = placed(&click(4_096), 0.3, distance);
        left[DIRECT..].iter().map(|s| f64::from(*s).powi(2)).sum::<f64>()
    };
    assert!(room(FURTHEST) > 3.0 * room(NEAREST), "{} {}", room(FURTHEST), room(NEAREST));
    assert_eq!(Place::of_track(0.0, 0.5).distance, 2.0 * Place::of_track(0.0, 1.0).distance);
    assert_eq!(Place::of_track(0.0, 0.0).distance, FURTHEST);
}

#[test]
fn every_way_fits_the_memory_and_none_is_early() {
    for rate in [8_000.0, 44_100.0, 192_000.0] {
        let binaural = Binaural::new(rate);
        let room = binaural.middle.samples.len() - MAX_BLOCK - 4;
        for step in 0..=400 {
            let place = Place { side: f64::from(step) / 200.0 - 1.0, distance: NEAREST + f64::from(step % 9) / 4.0 };
            let paths = Paths::from(place, f64::from(rate), binaural.lead);
            for way in paths.walls.iter().chain([&paths.direct]) {
                assert!(way.delay.iter().all(|&d| d >= 1.0 && d < room as f64), "{rate}: {place:?} {way:?}");
            }
        }
    }
}

#[test]
fn moving_and_switching_make_no_click() {
    let mut binaural = Binaural::new(RATE);
    let sine = |i: usize| (i as f32 * 2.0 * std::f32::consts::PI * 200.0 / RATE).sin() * 0.5;
    let mut heard = Vec::new();
    for block in 0..400 {
        let mut left: Vec<f32> = (0..MAX_BLOCK).map(|i| sine(block * MAX_BLOCK + i)).collect();
        let mut right = left.clone();
        let place =
            Place { side: if block % 100 < 50 { -1.0 } else { 1.0 }, distance: 1.0 + f64::from(block as u8 % 3) };
        binaural.process(block % 90 < 60, place, &mut left, &mut right);
        heard.extend(left);
    }
    let jump = heard.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    // The sine's own steepest step is 0.013.
    assert!(jump < 0.03, "{jump}");
    assert!(heard.iter().all(|s| s.is_finite()));
}

#[test]
fn off_it_ends_on_the_sound_as_it_came() {
    let mut binaural = Binaural::new(RATE);
    binaural.settle(true);
    let place = Place { side: 1.0, distance: 2.0 };
    for _ in 0..40 {
        binaural.process(false, place, &mut [0.5; MAX_BLOCK], &mut [0.25; MAX_BLOCK]);
    }
    assert_eq!(binaural.mix(), 0.0);
    let (mut left, mut right) = ([0.5; MAX_BLOCK], [0.25; MAX_BLOCK]);
    binaural.process(false, place, &mut left, &mut right);
    assert_eq!((left, right), ([0.5; MAX_BLOCK], [0.25; MAX_BLOCK]));
}

#[test]
fn turned_back_on_it_plays_nothing_of_the_sound_before() {
    for is_playing in [false, true] {
        let ahead = Place { side: 0.0, distance: FURTHEST };
        let mut binaural = Binaural::new(RATE);
        binaural.settle(true);
        for _ in 0..20 {
            binaural.process(true, ahead, &mut [0.5; MAX_BLOCK], &mut [0.2; MAX_BLOCK]);
        }
        binaural.settle(false);
        if !is_playing {
            binaural.settle(true);
        }
        for _ in 0..20 {
            let (mut left, mut right) = ([0.0; MAX_BLOCK], [0.0; MAX_BLOCK]);
            binaural.process(true, ahead, &mut left, &mut right);
            assert!(left.iter().chain(&right).all(|&s| s == 0.0), "silence in, silence out");
        }
    }
}

#[test]
fn a_sample_not_finite_leaves_the_placement() {
    for bad in [f32::NAN, f32::INFINITY] {
        let mut binaural = Binaural::new(48_000.0);
        binaural.settle(true);
        let mut play = |first: f32| {
            let mut left = [0.2; MAX_BLOCK];
            left[0] = first;
            let mut right = left;
            binaural.process(true, Place::of_track(0.5, 0.7), &mut left, &mut right);
            left
        };
        play(bad);
        // Long enough for the sample to come out of the reflections.
        for _ in 0..100 {
            play(0.2);
        }
        assert!(play(0.2).iter().all(|s| s.is_finite() && s.abs() > 0.01), "{bad}");
    }
}

#[test]
fn a_side_wall_is_heard_from_its_angle_not_from_the_ear() {
    let ahead = Paths::from(Place { side: 0.0, distance: FURTHEST }, f64::from(RATE), 0.0);
    let aside = Paths::from(Place { side: -1.0, distance: FURTHEST }, f64::from(RATE), 0.0);
    let between_ears = |way: &Way| way.delay[1] - way.delay[0];
    let widest = between_ears(&aside.direct);
    let [left, right, front, _] = &ahead.walls;
    assert!((0.7 * widest..0.9 * widest).contains(&between_ears(left)), "{} of {widest}", between_ears(left));
    assert!((between_ears(left) + between_ears(right)).abs() < 1e-9, "the right mirrors the left");
    assert!(between_ears(front).abs() < 1e-9);
}

#[test]
fn a_wall_dulls_what_it_gives_back() {
    // Ahead and near, the wall behind answers first, 6.4 m later: alone until the next.
    let (left, _) = placed(&click(2_048), 0.0, NEAREST);
    let back = &left[850..850 + DIRECT];
    let lost = level_at(back, 100.0) - level_at(back, WALL_HZ);
    assert!((2.0..6.0).contains(&lost), "3 dB from the pole, and a little between samples: {lost}");
}

#[test]
fn a_way_goes_from_its_first_gain_to_its_second_over_a_block() {
    let mut history = History::new(64);
    history.write(std::iter::repeat_n(1.0, 48));
    let mut out = [0.0; 10];
    history.add_to(&mut out, (4.0, 4.0), (0.0, 1.0));
    for (i, value) in out.into_iter().enumerate() {
        assert!((value - (i + 1) as f64 / 10.0).abs() < 1e-9, "{i}: {value}");
    }
}

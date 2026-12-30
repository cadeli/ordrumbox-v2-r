use std::f64::consts::TAU;

use super::*;
use crate::lfo::WAVE_NAMES;

/// The waves that are tables, in order.
fn table_waves() -> impl Iterator<Item = Wave> {
    Wave::ALL.into_iter().skip(usize::from(Wave::Vowel.code()))
}

/// The amount of harmonic `k` in `cycle`.
fn harmonic_level(cycle: &Cycle, k: usize) -> f64 {
    let n = CYCLE_SIZE as f64;
    let (re, im) = cycle.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, x)| {
        let angle = TAU * (k * i) as f64 / n;
        (re + f64::from(*x) * angle.cos(), im + f64::from(*x) * angle.sin())
    });
    2.0 * (re * re + im * im).sqrt() / n
}

#[test]
fn every_table_wave_has_its_recipe() {
    assert_eq!(table_waves().count(), RECIPES.len());
    assert_eq!(
        &WAVE_NAMES[usize::from(Wave::Vowel.code())..],
        ["vowel", "organ", "resonant", "metal", "digital", "hardsync", "crash", "cowbell", "tom", "hitom", "ride"]
    );
    for (index, wave) in table_waves().enumerate() {
        assert_eq!(table_index(wave), index);
    }
}

#[test]
fn every_cycle_peaks_at_1_at_most_and_carries_no_dc() {
    let bank = wavetables();
    for table in 0..TABLE_COUNT {
        for frame in 0..FRAME_COUNT {
            let richest = bank.cycle(table, frame, 0);
            let peak = richest.iter().fold(0.0_f32, |p, x| p.max(x.abs()));
            assert!(peak > 0.3 && peak <= 1.0, "table {table} frame {frame}: {peak}");
            let dc = richest.iter().map(|x| f64::from(*x)).sum::<f64>() / CYCLE_SIZE as f64;
            assert!(dc.abs() < 1e-6, "table {table} frame {frame}: {dc}");
            for level in 0..LEVEL_COUNT {
                assert!(bank.cycle(table, frame, level).iter().all(|x| x.abs() <= 1.0));
            }
        }
    }
}

#[test]
fn each_level_keeps_its_harmonics_and_no_more() {
    let bank = wavetables();
    // The synced sawtooth's last frame: rich, every harmonic present.
    let hard_sync = table_index(Wave::HardSync);
    for level in 0..LEVEL_COUNT {
        let top = MAX_HARMONICS >> level;
        let cycle = bank.cycle(hard_sync, FRAME_COUNT - 1, level);
        assert!(harmonic_level(cycle, top) > 1e-4, "level {level} keeps harmonic {top}");
        assert!(harmonic_level(cycle, top + 1) < 1e-5, "level {level} drops harmonic {}", top + 1);
    }
}

#[test]
fn a_note_reads_the_richest_level_under_half_the_sample_rate() {
    assert_eq!(level(0.0), 0);
    assert_eq!(level(f64::NAN), LEVEL_COUNT - 1);
    // 100 Hz at 48 kHz: 240 harmonics fit, 128 are read.
    assert_eq!(level(100.0 / 48_000.0), 1);
    // 5 kHz: 4 harmonics fit (20 kHz).
    assert_eq!(level(5_000.0 / 48_000.0), LEVEL_COUNT - 3);
    assert_eq!(level(0.49), LEVEL_COUNT - 1);
    for dt in [0.0001, 0.001, 0.01, 0.1, 0.3] {
        assert!((MAX_HARMONICS >> level(dt)) as f64 * dt <= 0.5, "{dt}");
    }
}

#[test]
fn the_width_moves_through_the_frames() {
    let bank = wavetables();
    let vowel = table_index(Wave::Vowel);
    let at = |width: f64| bank.read_level(vowel, 0.1, 0, width);
    let frame = |frame: usize| cycle_lookup(bank.cycle(vowel, frame, 0), 0.1);
    assert!((at(WIDTH_MIN) - frame(0)).abs() < 1e-12);
    assert!((at(WIDTH_MAX) - frame(FRAME_COUNT - 1)).abs() < 1e-12);
    let middle = (frame(3) + frame(4)) * 0.5;
    assert!((at(0.5) - middle).abs() < 1e-9, "{} {middle}", at(0.5));
    assert!(frame(0) != frame(FRAME_COUNT - 1), "frames differ");
}

#[test]
fn the_tables_differ_from_one_another() {
    let pictures: Vec<Vec<f64>> =
        table_waves().map(|wave| (0..64).map(|i| table_value(wave, f64::from(i) / 64.0, 0.5)).collect()).collect();
    for (a, first) in pictures.iter().enumerate() {
        for second in &pictures[a + 1..] {
            assert!(first.iter().zip(second).any(|(x, y)| (x - y).abs() > 0.1));
        }
    }
    assert_eq!(table_value(Wave::Sine, 0.3, 0.5), 0.0);
}

#[test]
fn a_shape_is_read_as_its_harmonics() {
    let sine: [f64; CYCLE_SIZE] = sine_cycle();
    let shape = Recipe::Shape(|_, phase| (TAU * phase).sin() + 0.5 * (TAU * 3.0 * phase).cos());
    for (k, (cos, sin)) in harmonics(&shape, 0.0, &sine).into_iter().enumerate() {
        let expected = (if k == 3 { 0.5 } else { 0.0 }, if k == 1 { 1.0 } else { 0.0 });
        assert!((cos - expected.0).abs() < 1e-9 && (sin - expected.1).abs() < 1e-9, "{k}: {cos} {sin}");
    }
}

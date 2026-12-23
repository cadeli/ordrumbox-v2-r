//! What the tests of the orDrumbox crates share: the folder of a crate's
//! fixtures, its text snapshots, a scratch folder, measures of a signal
//! (level, peak, correlation, range), a noise burst and a MIDI file.
//! A dev-dependency only: nothing that ships depends on it.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test support: a failed expectation fails the test that called it"
)]

use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};

/// The `tests/fixtures/` folder of the crate at `manifest_dir`: pass
/// `env!("CARGO_MANIFEST_DIR")`.
#[must_use]
pub fn fixtures(manifest_dir: &str) -> PathBuf {
    Path::new(manifest_dir).join("tests").join("fixtures")
}

/// The text of fixture `name` of the crate at `manifest_dir`.
#[must_use]
pub fn fixture_text(manifest_dir: &str, name: &str) -> String {
    let path = fixtures(manifest_dir).join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The bytes of fixture `name` of the crate at `manifest_dir`.
#[must_use]
pub fn fixture_bytes(manifest_dir: &str, name: &str) -> Vec<u8> {
    let path = fixtures(manifest_dir).join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The text of `assets/data/<name>`, a file the program reads at run time
/// (`kits.json`, `synth_presets.json`…).
#[must_use]
pub fn asset_text(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data").join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The text of the demo library the tests of several crates play: `song.json`
/// of `ordrumbox-core`'s fixtures.
#[must_use]
pub fn demo_song_text() -> String {
    fixture_text(concat!(env!("CARGO_MANIFEST_DIR"), "/../ordrumbox-core"), "song.json")
}

/// The synth presets `synth_presets.json` ships for the kit's sounds, one
/// each: a synth track of these instruments plays one.
pub const KIT_SOUND_PRESETS: [&str; 8] =
    ["KICK_SYNTH", "SNARE_SYNTH", "TOM_SYNTH", "CLAP_SYNTH", "COWBELL_SYNTH", "CHH_SYNTH", "OHH_SYNTH", "CRASH_SYNTH"];

/// A text snapshot of `tests/fixtures/`, one line of output a line of the file.
#[derive(Debug, Clone)]
pub struct TextSnapshot {
    path: PathBuf,
}

impl TextSnapshot {
    /// The snapshot `file` of the crate at `manifest_dir` (`env!("CARGO_MANIFEST_DIR")`).
    #[must_use]
    pub fn new(manifest_dir: &str, file: &str) -> Self {
        Self { path: fixtures(manifest_dir).join(file) }
    }

    /// The snapshot's file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes `lines` over the snapshot, each ended by a line feed: the
    /// `--ignored` test that rewrites it, for a change of behaviour meant.
    pub fn write(&self, lines: &[String]) {
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        fs::write(&self.path, text).unwrap_or_else(|e| panic!("{}: {e}", self.path.display()));
    }

    /// Checks `lines` against the snapshot. The lines are compared before
    /// their count, so a line added or lost shows the first one that differs.
    pub fn check(&self, lines: &[String]) {
        let text = fs::read_to_string(&self.path).unwrap_or_else(|e| panic!("{}: {e}", self.path.display()));
        assert_lines(lines, &text, &self.path.display().to_string());
    }
}

/// Largest difference allowed between a render and its snapshot: the math
/// functions of the platforms may differ in their last bit (AGENTS.md, "Snapshots").
pub const AUDIO_TOLERANCE: f32 = 2e-5;

/// Every frame below this one is kept in a render snapshot, then one in the
/// stride that `thin` takes.
pub const FULL_FRAMES: usize = 1024;

/// The frames a render snapshot keeps of `left` and `right`, left then right:
/// the first `FULL_FRAMES`, then one in `stride`.
#[must_use]
pub fn thin((left, right): (Vec<f32>, Vec<f32>), stride: usize) -> Vec<f32> {
    let kept = |(i, _): &(usize, f32)| *i < FULL_FRAMES || i % stride == 0;
    let side = |s: Vec<f32>| s.into_iter().enumerate().filter(kept).map(|(_, x)| x);
    side(left).chain(side(right)).collect()
}

/// A snapshot of renders in `tests/fixtures/`: the frames of each case, one
/// case after the other, as little-endian `f32`.
#[derive(Debug, Clone)]
pub struct RenderSnapshot {
    path: PathBuf,
}

impl RenderSnapshot {
    /// The snapshot `file` of the crate at `manifest_dir` (`env!("CARGO_MANIFEST_DIR")`).
    #[must_use]
    pub fn new(manifest_dir: &str, file: &str) -> Self {
        Self { path: fixtures(manifest_dir).join(file) }
    }

    /// Writes `renders` over the snapshot, for a change of sound meant.
    pub fn write(&self, renders: &[(&str, Vec<f32>)]) {
        let bytes: Vec<u8> = renders.iter().flat_map(|(_, s)| s).flat_map(|x| x.to_le_bytes()).collect();
        fs::write(&self.path, bytes).unwrap_or_else(|e| panic!("{}: {e}", self.path.display()));
    }

    /// Checks each case of `renders` against the snapshot within
    /// `AUDIO_TOLERANCE`, then that the snapshot holds no more frames: every
    /// case that differs is named, before any count.
    pub fn check(&self, renders: &[(&str, Vec<f32>)]) {
        let bytes = fs::read(&self.path).unwrap_or_else(|e| panic!("{}: {e}", self.path.display()));
        let stored: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        let mut rest = stored.as_slice();
        let mut failures = Vec::new();
        for (name, samples) in renders {
            let (expected, after) = rest.split_at(samples.len().min(rest.len()));
            rest = after;
            // A NaN on either side, the render's or the snapshot's, stays
            // the worst error: `f32::max` would pass over it.
            let worst =
                samples.iter().zip(expected).map(|(got, want)| (got - want).abs()).fold(0.0_f32, |worst, error| {
                    if worst.is_nan() || error.is_nan() { f32::NAN } else { worst.max(error) }
                });
            if expected.len() < samples.len() {
                failures.push(format!("{name}: {} frames stored of {}", expected.len(), samples.len()));
            } else if worst.is_nan() || worst > AUDIO_TOLERANCE {
                failures.push(format!("{name}: max error {worst:.1e}"));
            }
        }
        if !rest.is_empty() {
            failures.push(format!("{} frames stored past the last case", rest.len()));
        }
        assert!(failures.is_empty(), "{}:\n{}", self.path.display(), failures.join("\n"));
    }
}

/// Checks `actual` against the lines of `expected`, the first that differs
/// first, then the count; `name` says which text in a failure.
pub fn assert_lines(actual: &[String], expected: &str, name: &str) {
    let expected: Vec<&str> = expected.lines().collect();
    for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(actual, expected, "{name}, line {}", index + 1);
    }
    assert_eq!(actual.len(), expected.len(), "{name}: line count");
}

/// A test's folder ([`scratch_dir`]), used as its path: removed with all it
/// holds when it goes out of scope, whether the test passed or failed.
#[derive(Debug)]
pub struct ScratchDir(PathBuf);

impl Deref for ScratchDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for ScratchDir {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let removed = fs::remove_dir_all(&self.0);
        // A second panic, in a test that failed already, would hide the first.
        if !std::thread::panicking() {
            removed.expect("the scratch folder is removed");
        }
    }
}

/// A folder of its own for test `name`, empty: removed first if an earlier
/// run left it, and at the end of the test. The process id keeps two runs of
/// the tests apart.
#[must_use]
pub fn scratch_dir(name: &str) -> ScratchDir {
    let dir = std::env::temp_dir().join(format!("ordrumbox-{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("an earlier scratch folder is removed");
    }
    fs::create_dir_all(&dir).expect("the scratch folder is made");
    ScratchDir(dir)
}

/// Root mean square of `signal`, 0 when it is empty.
#[must_use]
pub fn rms(signal: &[f32]) -> f64 {
    let energy: f64 = signal.iter().map(|&s| f64::from(s).powi(2)).sum();
    (energy / signal.len().max(1) as f64).sqrt()
}

/// The largest magnitude of `signal`, 0 when it is empty.
#[must_use]
pub fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

/// The Pearson correlation of `a` and `b`, over the length of the shorter:
/// 1 when they move together, -1 when they move apart.
#[must_use]
pub fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / n as f64;
    let (mean_a, mean_b) = (mean(a), mean(b));
    let (mut cov, mut var_a, mut var_b) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        cov += (x - mean_a) * (y - mean_b);
        var_a += (x - mean_a).powi(2);
        var_b += (y - mean_b).powi(2);
    }
    cov / (var_a * var_b).sqrt()
}

/// The lowest and the highest of `series`.
#[must_use]
pub fn min_max(series: &[f64]) -> (f64, f64) {
    series.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &x| (low.min(x), high.max(x)))
}

/// A repeatable white noise, -1 to 1 (1 excluded), from `seed`: the same numbers on
/// every system (a linear congruential generator).
#[derive(Debug, Clone)]
pub struct Noise {
    state: u32,
}

impl Noise {
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self { state: seed }
    }
}

impl Iterator for Noise {
    type Item = f64;

    fn next(&mut self) -> Option<f64> {
        self.state = self.state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        // The top 24 bits, which the generator mixes best.
        Some(f64::from(self.state >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0)
    }
}

/// A Standard MIDI File: its header (`format`, `track_count` tracks,
/// `division` ticks a beat), then a track chunk for each of `bodies`. The
/// header may count tracks the file does not hold.
#[must_use]
pub fn smf(format: u16, track_count: u16, division: u16, bodies: &[&[u8]]) -> Vec<u8> {
    let mut bytes = b"MThd\0\0\0\x06".to_vec();
    for n in [format, track_count, division] {
        bytes.extend(n.to_be_bytes());
    }
    for body in bodies {
        bytes.extend(b"MTrk");
        bytes.extend(u32::try_from(body.len()).expect("a track under 4 GB").to_be_bytes());
        bytes.extend(*body);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_line_that_differs_fails_before_the_count() {
        let failure = std::panic::catch_unwind(|| assert_lines(&["a".into(), "x".into()], "a\nb\nc\n", "t"));
        let message = failure.expect_err("lines differ");
        let message = message.downcast_ref::<String>().expect("a formatted message");
        assert!(message.contains("t, line 2"), "{message}");
    }

    #[test]
    fn a_line_lost_at_the_end_fails_on_the_count() {
        assert_lines(&["a".into()], "a\n", "t");
        assert!(std::panic::catch_unwind(|| assert_lines(&["a".into()], "a\nb\n", "t")).is_err());
    }

    #[test]
    fn a_nan_in_the_snapshot_fails_the_check() {
        let dir = std::env::temp_dir().join(format!("ordrumbox-render-snapshot-{}", std::process::id()));
        fs::create_dir_all(dir.join("tests/fixtures")).expect("a scratch folder");
        let snapshot = RenderSnapshot::new(&dir.to_string_lossy(), "nan.bin");
        snapshot.write(&[("case", vec![0.0, f32::NAN])]);
        let checked = std::panic::catch_unwind(|| snapshot.check(&[("case", vec![0.0, 0.0])]));
        fs::remove_dir_all(&dir).expect("the scratch folder removed");
        assert!(checked.is_err());
    }

    #[test]
    fn the_rms_of_a_square_is_its_level() {
        assert_eq!(rms(&[0.5, -0.5, 0.5, -0.5]), 0.5);
        assert_eq!(rms(&[]), 0.0);
    }

    #[test]
    fn a_peak_a_range_and_a_correlation_are_measured() {
        assert_eq!(peak(&[0.1, -0.7, 0.3]), 0.7);
        assert_eq!(min_max(&[3.0, 1.0, 2.0]), (1.0, 3.0));
        assert!((correlation(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.0]) - 1.0).abs() < 1e-12);
        assert!((correlation(&[1.0, 2.0, 3.0], &[3.0, 2.0, 1.0]) + 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_noise_is_the_same_from_the_same_seed() {
        let a: Vec<f64> = Noise::new(7).take(64).collect();
        assert_eq!(a, Noise::new(7).take(64).collect::<Vec<_>>());
        assert!(a.iter().all(|x| (-1.0..1.0).contains(x)));
    }

    #[test]
    fn a_midi_file_holds_its_header_and_its_tracks() {
        let file = smf(0, 1, 96, &[&[0x00, 0xff, 0x2f, 0x00]]);
        assert_eq!(file, b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x04\0\xff\x2f\0");
    }
}

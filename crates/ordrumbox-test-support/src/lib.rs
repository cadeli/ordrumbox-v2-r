//! What the tests of the orDrumbox crates share: the folder of a crate's
//! fixtures, its text snapshots, a scratch folder, the level of a signal.
//! A dev-dependency only: nothing that ships depends on it.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test support: a failed expectation fails the test that called it"
)]

use std::fs;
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
            let worst = samples.iter().zip(expected).map(|(got, want)| (got - want).abs()).fold(0.0_f32, f32::max);
            if expected.len() < samples.len() {
                failures.push(format!("{name}: {} frames stored of {}", expected.len(), samples.len()));
            } else if worst.is_nan() || worst > AUDIO_TOLERANCE || samples.iter().any(|x| x.is_nan()) {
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

/// A folder of its own for test `name`, empty: removed first if an earlier
/// run left it. The process id keeps two runs of the tests apart.
#[must_use]
pub fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ordrumbox-{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("an earlier scratch folder is removed");
    }
    fs::create_dir_all(&dir).expect("the scratch folder is made");
    dir
}

/// Root mean square of `signal`, 0 when it is empty.
#[must_use]
pub fn rms(signal: &[f32]) -> f64 {
    let energy: f64 = signal.iter().map(|&s| f64::from(s).powi(2)).sum();
    (energy / signal.len().max(1) as f64).sqrt()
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
    fn the_rms_of_a_square_is_its_level() {
        assert_eq!(rms(&[0.5, -0.5, 0.5, -0.5]), 0.5);
        assert_eq!(rms(&[]), 0.0);
    }
}

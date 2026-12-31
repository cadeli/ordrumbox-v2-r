//! Offline render of a pattern or a song to a WAV file, as the app exports
//! it, timing how much faster than real time it runs.
//!
//! ```sh
//! cargo run --release -p ordrumbox-engine --example render -- <assets> <pattern-id> [loops] [out.wav]
//! cargo run --release -p ordrumbox-engine --example render -- <assets> song:<song-id> [out.wav]
//! ```
//! `<assets>` is the repository's `assets` folder; `--binaural`, anywhere,
//! places the tracks for headphones.

#![expect(clippy::expect_used, clippy::panic, clippy::print_stderr, reason = "a developer tool, run from a terminal")]

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use ordrumbox_core::json::{self, Value};
use ordrumbox_core::{Library, Scales};
use ordrumbox_engine::offline::{EXPORT_RATE, RenderSetup, render_pattern, render_song};
use ordrumbox_engine::{SampleBank, SynthPresets, kits_from_json, wav};

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    json::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn main() {
    let (flags, args): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|arg| arg == "--binaural");
    let [assets, what, rest @ ..] = args.as_slice() else {
        eprintln!("usage: render <assets> <pattern-id> [loops] [out.wav] | render <assets> song:<id> [out.wav]");
        std::process::exit(2);
    };
    let assets = Path::new(assets);
    let data = assets.join("data");
    let (library, report) = Library::from_json(&read_json(&data.join("library.json")));
    if let Some(line) = report.summary("library.json") {
        eprintln!("{line}");
    }
    let (kits, kit_issues) = kits_from_json(&read_json(&data.join("kits.json"))).expect("kits.json");
    for issue in &kit_issues {
        eprintln!("kits.json: {}: {}", issue.at, issue.message);
    }
    let (bank, errors) = SampleBank::load(&kits, |url| std::fs::read(assets.join("kits").join(url)));
    if !errors.is_empty() {
        eprintln!("{} sample(s) not loaded, first: {}", errors.len(), errors[0]);
    }
    let (scales, scale_issues) = Scales::from_json(&read_json(&data.join("scales.json")));
    for issue in &scale_issues {
        eprintln!("scales.json: {}: {}", issue.at, issue.message);
    }
    let setup = RenderSetup {
        bank: Arc::new(bank),
        scales,
        synths: SynthPresets::from_json(&read_json(&data.join("synth_presets.json"))).expect("synth_presets.json"),
        kit: kits.first().map(|k| k.name.clone()).unwrap_or_default(),
        sample_rate: EXPORT_RATE,
        seed: 1,
        master: Default::default(),
        returns: Default::default(),
        is_binaural: !flags.is_empty(),
    };

    let started = Instant::now();
    let (rendered, out) = if let Some(id) = what.strip_prefix("song:") {
        let index = library.song_index(id);
        (index.and_then(|i| render_song(&library, i, &setup)), rest.first())
    } else {
        let index = library.pattern_index(what);
        let loops = rest.first().map_or(1, |l| l.parse().expect("loops"));
        (index.and_then(|i| render_pattern(&library, i, loops, &setup, None)), rest.get(1))
    };
    let Some((left, right)) = rendered else {
        let ids: Vec<&str> = library.patterns.iter().map(|p| p.id.as_str()).collect();
        let songs: Vec<String> = library.songs.iter().map(|s| format!("song:{}", s.id)).collect();
        eprintln!("nothing to render for {what}; patterns: {}; songs: {}", ids.join(" "), songs.join(" "));
        std::process::exit(1);
    };
    let elapsed = started.elapsed().as_secs_f64();
    let seconds = left.len() as f64 / f64::from(EXPORT_RATE);
    let peak = left.iter().chain(&right).fold(0.0_f32, |m, s| m.max(s.abs()));
    println!("{what}: {seconds:.2} s rendered in {elapsed:.3} s ({:.0}x real time), peak {peak:.3}", seconds / elapsed);
    if let Some(out) = out {
        let bytes = wav::encode(&left, &right, EXPORT_RATE).unwrap_or_else(|e| panic!("{out}: {e}"));
        std::fs::write(out, bytes).unwrap_or_else(|e| panic!("{out}: {e}"));
        println!("wrote {out}");
    }
}

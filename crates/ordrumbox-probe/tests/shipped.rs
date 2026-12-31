//! What the app ships with (`assets/`), end to end: every sample of every kit
//! is in the format the kits are made in and needs no repair, and every
//! demo pattern (the starter library's and those of `demos/`) plays notes that
//! are well formed and renders audio that sounds and does not clip, with the
//! first kit and another in turn; so does every demo song.
//!
//! Nothing here is a snapshot: the demos and the kits change without
//! the code changing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ordrumbox_core::json::{self, Value};
use ordrumbox_core::{Library, Pattern, Rng, Scales, Track, expand_hits};
use ordrumbox_engine::offline::{self, EXPORT_RATE, RenderSetup};
use ordrumbox_engine::{Kit, KitSample, SampleBank, SynthPresets, kits_from_json, wav};
use ordrumbox_probe::balance;
use ordrumbox_probe::fix::{FixSettings, fix};
use ordrumbox_probe::kit::root_flag;
use ordrumbox_probe::kit_files::read_kits;
use ordrumbox_probe::measure::{measure, median};

/// The sample rate of a kit sample.
const KIT_RATE: u32 = 44_100;
/// Passes of each pattern whose notes are checked.
const PASS_COUNT: u32 = 4;

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn data(name: &str) -> Value {
    let path = assets().join("data").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    json::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The kits as the app reads them: its kit folders, as `kits.json` describes them.
fn kits() -> Vec<Kit> {
    let (described, issues) = kits_from_json(&data("kits.json")).unwrap();
    assert!(issues.is_empty(), "kits.json: {issues:#?}");
    let (kits, issues) = read_kits(&assets().join("kits"), &described).unwrap();
    assert!(issues.is_empty(), "kits/: {issues:#?}");
    kits
}

/// Library file `name` of `data/`, read without a value repaired.
fn library_file(name: &str) -> Library {
    let (library, report) = Library::from_json(&data(name));
    assert!(report.issues.is_empty(), "{name}: {:#?}", report.issues);
    assert!(report.dropped_clips.is_empty(), "{name}: {:#?}", report.dropped_clips);
    library
}

/// Every demo: the starter library's patterns and songs and those of each
/// style of `demos/` (the starter's again among them), in one library.
fn library() -> Library {
    let mut library = library_file("library.json");
    let mut names: Vec<String> = std::fs::read_dir(assets().join("data").join("demos"))
        .unwrap()
        .map(|entry| format!("demos/{}", entry.unwrap().file_name().to_string_lossy()))
        .collect();
    names.sort();
    assert!(!names.is_empty());
    for name in names {
        let style = library_file(&name);
        let new_patterns: Vec<_> = style.patterns.into_iter().filter(|p| library.pattern(&p.id).is_none()).collect();
        let new_songs: Vec<_> = style.songs.into_iter().filter(|s| library.song_index(&s.id).is_none()).collect();
        library.patterns.extend(new_patterns);
        library.songs.extend(new_songs);
    }
    library
}

/// The shipped scales, every one read.
fn scales() -> Scales {
    let (scales, issues) = Scales::from_json(&data("scales.json"));
    assert!(issues.is_empty(), "{issues:#?}");
    scales
}

fn setup(bank: &Arc<SampleBank>, kit: &str) -> RenderSetup {
    RenderSetup {
        bank: bank.clone(),
        scales: scales(),
        synths: SynthPresets::from_json(&data("synth_presets.json")).unwrap(),
        kit: kit.to_owned(),
        sample_rate: EXPORT_RATE,
        seed: 1,
        master: Default::default(),
        returns: Default::default(),
        is_binaural: false,
    }
}

fn bank(kits: &[Kit]) -> Arc<SampleBank> {
    let (bank, errors) = SampleBank::load(kits, |path| std::fs::read(assets().join("kits").join(path)));
    assert!(errors.is_empty(), "{errors:#?}");
    Arc::new(bank)
}

/// What is wrong with a render, if anything.
fn fault((left, right): &(Vec<f32>, Vec<f32>)) -> Option<String> {
    let mut peak = 0.0_f32;
    for &sample in left.iter().chain(right) {
        if !sample.is_finite() {
            return Some("a sample that is not a number".to_owned());
        }
        peak = peak.max(sample.abs());
    }
    if peak == 0.0 {
        Some("silent".to_owned())
    } else if peak > 1.0 {
        Some(format!("clips (peak {peak})"))
    } else {
        None
    }
}

/// The faults `faults_of` finds in each of `count` things, a thread a processor taking the next one.
fn faults_of_each(count: usize, faults_of: impl Fn(usize) -> Vec<String> + Sync) -> Vec<String> {
    let next = AtomicUsize::new(0);
    let work = || {
        let indices = std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|&i| i < count));
        indices.flat_map(&faults_of).collect::<Vec<String>>()
    };
    std::thread::scope(|scope| {
        let thread_count = std::thread::available_parallelism().map_or(1, usize::from);
        let threads: Vec<_> = (0..thread_count).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|thread| thread.join().expect("the renders")).collect()
    })
}

/// The format tag, channel count, sample rate and bits of a WAV file's
/// `fmt ` chunk, found by walking the chunks after the `RIFF` header.
fn wav_format(bytes: &[u8]) -> Option<(u16, u16, u32, u16)> {
    let mut at = 12;
    let field = loop {
        let header = bytes.get(at..at + 8)?;
        let size = usize::try_from(u32::from_le_bytes([header[4], header[5], header[6], header[7]])).ok()?;
        if &header[..4] == b"fmt " {
            break bytes.get(at + 8..at + 8 + 16)?;
        }
        // A chunk of an odd size is padded to an even one.
        at += 8 + size + size % 2;
    };
    let u16_at = |i: usize| u16::from_le_bytes([field[i], field[i + 1]]);
    Some((u16_at(0), u16_at(2), u32::from_le_bytes([field[4], field[5], field[6], field[7]]), u16_at(14)))
}

#[test]
fn every_kit_sample_is_mono_16_or_24_bit_pcm_at_44_1_khz_and_needs_no_repair() {
    let mut faults = Vec::new();
    let mut count = 0;
    for kit in kits() {
        for sample in &kit.samples {
            count += 1;
            let bytes = std::fs::read(assets().join("kits").join(&sample.path)).expect(&sample.path);
            match wav_format(&bytes) {
                Some((1, 1, KIT_RATE, 16 | 24)) => {}
                format => {
                    faults.push(format!(
                        "{}: format {format:?}, not mono 16- or 24-bit PCM at {KIT_RATE} Hz",
                        sample.path
                    ));
                }
            }
            let buffer = wav::decode(&bytes).unwrap_or_else(|e| panic!("{}: {e}", sample.path));
            // What `ordrumbox-probe fix` would do: a late start, a loud end, DC, a peak off −3 dB.
            for change in fix(&buffer, &FixSettings::default()).changes {
                faults.push(format!("{}: {change}", sample.path));
            }
        }
    }
    assert!(count > 0);
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn every_melodic_kit_sample_sounds_its_root_note() {
    let kits = kits();
    let melodic = |sample: &&KitSample| sample.key.as_deref().is_some_and(balance::is_melodic);
    let samples: Vec<&KitSample> = kits.iter().flat_map(|kit| &kit.samples).filter(melodic).collect();
    assert!(!samples.is_empty());
    let faults = faults_of_each(samples.len(), |s| {
        let path = &samples[s].path;
        let bytes = std::fs::read(assets().join("kits").join(path)).expect(path);
        let buffer = wav::decode(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
        root_flag(samples[s], &measure(&buffer)).map(|flag| format!("{path}: {flag}")).into_iter().collect()
    });
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn every_demo_pattern_plays_well_formed_notes() {
    let library = library();
    let scales = scales();
    for pattern in &library.patterns {
        let ticks = ordrumbox_core::pattern_engine::pattern_pass_ticks(pattern);
        let mut played = 0;
        for pass in 0..PASS_COUNT {
            for seed in [1, 2] {
                for (tick, hits) in expand_hits(pattern, pass, &mut Rng::new(seed), &scales) {
                    assert!(tick < ticks, "{} pass {pass}: a note at tick {tick} of {ticks}", pattern.id);
                    for hit in &hits {
                        let track = pattern.tracks.get(hit.track).expect("the note's track");
                        assert!(hit.source.is_none_or(|s| s < track.notes.len()), "{}: source", pattern.id);
                        assert!((0.0..=1.0).contains(&hit.velocity), "{}: velocity {}", pattern.id, hit.velocity);
                        assert!((-1.0..=1.0).contains(&hit.pan), "{}: pan {}", pattern.id, hit.pan);
                        assert!(hit.pitch.is_finite(), "{}: pitch {}", pattern.id, hit.pitch);
                    }
                    played += hits.len();
                }
            }
        }
        assert!(played > 0, "{} plays nothing", pattern.id);
    }
}

/// Why a demo's track keeps its synth preset or its sample, where the kit could play it.
const HELD: &str = "notes held longer than the samples of the kits";
const GLIDES: &str = "legato notes that glide, which a sample does not";
const SUBJECT: &str = "the sound is what the demo is about";
const BOWED: &str = "held strings, where auto sample can give a pizzicato";
const ZAPS: &str = "laser zaps, where the kits hold a dub siren";
const SIREN: &str = "a dub siren, which one kit holds: another would play a hit or a crash";
const STABS: &str = "chord stabs whose level goes from one pad to another by 25 dB";

/// The tracks of the demos, melodic or an effect, that keep a synth preset or a sample though a kit holds their instrument:
/// the start of the pattern's id, the track and why. Any other is in auto sample.
const FIXED_SOUNDS: [(&str, &str, &str); 55] = [
    ("amapiano-", "SYNTHPAD", HELD),
    ("ambient-pads", "SYNTHPAD", HELD),
    ("blues-organ", "ORGAN", HELD),
    ("chiptune-arp", "SYNTHLEAD", SUBJECT),
    ("chiptune-demoscene", "ORGAN", SUBJECT),
    ("chiptune-demoscene", "SYNTHLEAD", SUBJECT),
    ("concrete-objets-", "CROMAPERC", SUBJECT),
    ("deep-tech-roller-", "BASS", GLIDES),
    ("deep-tech-roller-", "ORGAN", HELD),
    ("deep-tech-roller-", "SYNTHLEAD", SUBJECT),
    ("detroit-deep-", "SYNTHPAD", HELD),
    ("drift-phonk", "BASS", GLIDES),
    ("dub-reggae-", "SYNTHLEAD", SUBJECT),
    ("dub-reggae-", "SYNTHPAD", HELD),
    ("dub-techno-", "SYNTHPAD", STABS),
    ("dubstep-", "BASS", GLIDES),
    ("dubstep-", "SYNTHPAD", HELD),
    ("electro-punk-", "GUITAR", HELD),
    ("electroclash-", "SYNTHPAD", STABS),
    ("electrofunk-clav", "PIANO", SUBJECT),
    ("electrofunk-slow-jam", "SYNTHPAD", HELD),
    ("footwork-", "BASS", GLIDES),
    ("footwork-", "SYNTHLEAD", SUBJECT),
    ("funk-clav", "PIANO", SUBJECT),
    ("future-bass-drop", "SYNTHPAD", SUBJECT),
    ("hyperpop", "BASS", GLIDES),
    ("hyperpop", "SYNTHLEAD", SUBJECT),
    ("hyperpop-rush-", "SYNTHPAD", SUBJECT),
    ("industrial-techno-", "SYNTHPAD", HELD),
    ("juke-", "BASS", GLIDES),
    ("juke-", "SYNTHLEAD", SUBJECT),
    ("laid-back-trap-", "BASS", GLIDES),
    ("laid-back-trap-", "SYNTHLEAD", GLIDES),
    ("laid-back-trap-", "SYNTHPAD", HELD),
    ("lofi-hiphop-", "SYNTHPAD", HELD),
    ("marimba-phasing", "CROMAPERC", SUBJECT),
    ("minimal-deep-tech-", "SYNTHPAD", HELD),
    ("minimal-house-", "SYNTHPAD", HELD),
    ("psytrance-", "SYNTHPAD", HELD),
    ("reggaeton-", "SYNTHPAD", HELD),
    ("rockers-dub-", "SYNTHLEAD", SUBJECT),
    ("steppers-dub-", "SYNTHLEAD", SUBJECT),
    ("synthwave-lead", "SYNTHLEAD", SUBJECT),
    ("trance-supersaw", "SYNTHLEAD", SUBJECT),
    ("bossa-pizz", "STRINGS", SUBJECT),
    ("concrete-objets-b", "SYNTHEFFECT", SUBJECT),
    ("detroit-deep-", "STRINGS", BOWED),
    ("disco-strings-brass", "STRINGS", BOWED),
    ("dub-techno-deep", "STRINGS", BOWED),
    ("electroclash-", "SYNTHEFFECT", ZAPS),
    ("dub-reggae-", "SYNTHEFFECT", SIREN),
    ("industrial-techno-", "SYNTHEFFECT", SIREN),
    ("rockers-dub-", "SYNTHEFFECT", SIREN),
    ("steppers-dub-", "SYNTHEFFECT", SIREN),
    ("space-age-parade-a", "SYNTHEFFECT", SUBJECT),
];

/// The tracks of the demos with a sound of their own (a synth preset, a fixed sample) though a
/// kit holds their instrument, with their pattern's id.
fn fixed_tracks(library: &Library) -> Vec<(&str, &str)> {
    let catalog = ordrumbox_core::instruments::catalog();
    let instrument = |name: &str| catalog.by_id(name).or_else(|| catalog.by_name(name));
    let group = |name: &str| instrument(name).map(|i| i.variant_of.clone().unwrap_or(i.id.clone()));
    let kits = kits();
    let in_a_kit = |name: &str| {
        let wanted = group(name);
        kits.iter().flat_map(|kit| &kit.samples).any(|s| s.key.as_deref().is_some_and(|key| group(key) == wanted))
    };
    library
        .patterns
        .iter()
        .flat_map(|p| p.tracks.iter().map(move |t| (p, t)))
        .filter(|(_, t)| t.use_synth || !t.auto_assign)
        .filter(|(_, t)| in_a_kit(&t.name))
        .map(|(p, t)| (p.id.as_str(), t.name.as_str()))
        .collect()
}

#[test]
fn a_track_of_the_demos_follows_the_kit_but_for_a_reason() {
    // Changing the kit while a demo plays changes its sounds: no fixed sample, no synth preset.
    // A sound no kit holds keeps its own, which the kit could only give a stand-in for.
    let library = library();
    let fixed = fixed_tracks(&library);
    let is_named =
        |(start, track, _): &(&str, &str, &str), (id, name): &(&str, &str)| id.starts_with(start) && track == name;
    let unexplained: Vec<_> = fixed.iter().filter(|t| !FIXED_SOUNDS.iter().any(|f| is_named(f, t))).collect();
    assert!(unexplained.is_empty(), "a fixed sound, not in FIXED_SOUNDS: {unexplained:#?}");
    let outdated: Vec<_> = FIXED_SOUNDS.iter().filter(|f| !fixed.iter().any(|t| is_named(f, t))).collect();
    assert!(outdated.is_empty(), "in FIXED_SOUNDS, but in auto sample: {outdated:#?}");
}

/// The kit a demo's description recommends, at its end.
fn recommended_kit(description: &str) -> Option<&str> {
    description.strip_suffix('.')?.rsplit_once("Recommended kit: ").map(|(_, kit)| kit)
}

#[test]
fn every_demo_recommends_a_kit_that_has_its_melodic_sounds() {
    // The two whose sounds are all their own: no kit changes them.
    const NO_KIT: [&str; 2] = ["marimba-phasing", "objets-sonores"];
    let library = library();
    let kits = kits();
    let in_a_song = |p: &Pattern| library.songs.iter().any(|s| s.clips.iter().any(|c| c.pattern_id == p.id));
    let songs = library.songs.iter().map(|song| {
        let played = library.patterns.iter().filter(|p| song.clips.iter().any(|c| c.pattern_id == p.id));
        (&song.id, &song.description, played.collect::<Vec<_>>())
    });
    let alone = library.patterns.iter().filter(|p| !in_a_song(p)).map(|p| (&p.id, &p.description, vec![p]));
    let mut faults = Vec::new();
    for (id, description, patterns) in songs.chain(alone).filter(|(id, ..)| !NO_KIT.contains(&id.as_str())) {
        let Some(kit) = recommended_kit(description).and_then(|name| kits.iter().find(|k| k.name == name)) else {
            faults.push(format!("{id}: no known kit recommended"));
            continue;
        };
        let has = |name: &str| kit.samples.iter().any(|s| s.key.as_deref() == Some(name));
        let tracks = patterns.iter().flat_map(|p| &p.tracks).filter(|t| !t.use_synth && balance::is_melodic(&t.name));
        faults.extend(tracks.filter(|t| !has(&t.name)).map(|t| format!("{id}: {} has no {}", kit.name, t.name)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn no_drum_track_of_the_demos_has_a_fixed_sound() {
    let catalog = ordrumbox_core::instruments::catalog();
    let is_drum = |name: &str| catalog.by_id(name).or_else(|| catalog.by_name(name)).is_some_and(|i| i.is_drum);
    // The catalog counts an effect among the drums; a zap is no siren, whatever the kit.
    let drums: Vec<_> = FIXED_SOUNDS.iter().filter(|(_, track, _)| is_drum(track) && *track != "SYNTHEFFECT").collect();
    assert!(drums.is_empty(), "{drums:#?}");
}

#[test]
fn the_rock_parts_fit_together() {
    // Any part follows any other in a song: the same drums at the same place and
    // level in each, and a fill as long as the one measure a clip is placed on.
    let style = library_file("demos/10-rock_pop.json");
    let parts: Vec<(&Pattern, &str)> = style
        .patterns
        .iter()
        .filter_map(|pattern| Some((pattern, pattern.style_tag()?.strip_prefix("rock ")?)))
        .collect();
    let drums = |pattern: &Pattern| -> Vec<_> {
        let drum = |t: &Track| (t.name.clone(), t.volume, t.pan, t.transpose, t.choke_group, t.reverb_mix);
        pattern.tracks.iter().map(drum).collect()
    };
    let first = drums(parts.first().expect("the rock parts").0);
    for (pattern, kind) in parts {
        assert_eq!(drums(pattern), first, "{}: other drums", pattern.id);
        assert!(
            kind != "fills" || pattern.beat_count() == 4,
            "{}: a fill of {} beats",
            pattern.id,
            pattern.beat_count()
        );
    }
}

#[test]
fn every_demo_pattern_and_every_kit_render_clean_audio() {
    let library = library();
    let kits = kits();
    let bank = bank(&kits);
    // Every pattern with every kit is thousands of renders: each pattern goes
    // with the first kit, the one the app starts with, and one of the others in turn.
    let (first, others) = kits.split_first().unwrap();
    assert!(library.patterns.len() >= others.len(), "a kit is left out");
    let setups: Vec<RenderSetup> = kits.iter().map(|kit| setup(&bank, &kit.name)).collect();
    let faults = faults_of_each(library.patterns.len(), |p| {
        let render = |k: usize| offline::render_pattern(&library, p, 1, &setups[k], None).expect("a pattern");
        let turn = p % others.len();
        [(first, 0), (&others[turn], turn + 1)]
            .into_iter()
            .filter_map(|(kit, k)| {
                Some(format!("{} with {}: {}", library.patterns[p].id, kit.name, fault(&render(k))?))
            })
            .collect()
    });
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn every_demo_song_renders_clean_audio() {
    let library = library();
    let kits = kits();
    let bank = bank(&kits);
    assert!(!library.songs.is_empty());
    let setup = setup(&bank, &kits[0].name);
    let faults = faults_of_each(library.songs.len(), |s| {
        let render = offline::render_song(&library, s, &setup).expect("a song with clips");
        fault(&render).map(|fault| format!("song {}: {fault}", library.songs[s].id)).into_iter().collect()
    });
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// One note of a preset or a kit sample: its instrument, its name, whether
/// it is a synth preset (else a kit sample) and its energy, dB.
struct Level {
    instrument: String,
    name: String,
    is_preset: bool,
    energy_db: f64,
}

/// The energy of a note of every shipped preset and kit sample that names an instrument.
fn levels() -> Vec<Level> {
    let mut levels = Vec::new();
    let presets = data("synth_presets.json");
    for (name, preset) in presets.as_object().unwrap().iter() {
        let Some(instrument) = preset.get("instrument").and_then(Value::as_str) else { continue };
        let energy_db = balance::preset_energy_db(preset).unwrap_or_else(|e| panic!("{name}: {e}"));
        levels.push(Level { instrument: instrument.to_owned(), name: name.to_owned(), is_preset: true, energy_db });
    }
    for kit in kits() {
        for sample in &kit.samples {
            let Some(instrument) = sample.key.clone() else { continue };
            let bytes = std::fs::read(assets().join("kits").join(&sample.path)).expect(&sample.path);
            let buffer = wav::decode(&bytes).unwrap_or_else(|e| panic!("{}: {e}", sample.path));
            let energy_db = balance::sample_energy_db(sample, &buffer);
            levels.push(Level { instrument, name: sample.path.clone(), is_preset: false, energy_db });
        }
    }
    levels
}

/// The loudest a note of a melodic preset or kit sample may be, dB of
/// [`balance::energy_db`]: 3 dB under a kit's kick, which plays one hit a
/// beat where a bass or a lead plays several notes and holds them.
const MELODIC_CEILING_DB: f64 = -24.0;
/// How far the presets of a drum instrument may sit from its kit samples, dB
/// between their medians: some instruments have one sample and one preset.
const DRUM_TOLERANCE_DB: f64 = 4.5;

#[test]
fn the_synth_presets_play_as_loud_as_the_kit_samples() {
    let levels = levels();
    let mut faults = Vec::new();
    for level in levels.iter().filter(|l| balance::is_melodic(&l.instrument)) {
        if level.energy_db > MELODIC_CEILING_DB {
            faults.push(format!(
                "{} ({}): {:.1} dB, over {MELODIC_CEILING_DB} dB",
                level.name, level.instrument, level.energy_db
            ));
        }
    }
    let mut instruments: Vec<&str> = levels.iter().map(|l| l.instrument.as_str()).collect();
    instruments.sort_unstable();
    instruments.dedup();
    let mut compared = 0;
    for instrument in instruments.into_iter().filter(|i| !balance::is_melodic(i)) {
        let energies = |is_preset: bool| -> Vec<f64> {
            levels
                .iter()
                .filter(|l| l.instrument == instrument && l.is_preset == is_preset)
                .map(|l| l.energy_db)
                .collect()
        };
        let (presets, samples) = (energies(true), energies(false));
        if presets.is_empty() || samples.is_empty() {
            continue;
        }
        compared += 1;
        let difference = median(&presets).unwrap() - median(&samples).unwrap();
        if difference.abs() > DRUM_TOLERANCE_DB {
            faults.push(format!("{instrument}: the presets {difference:+.1} dB from the samples"));
        }
    }
    assert!(compared > 0);
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

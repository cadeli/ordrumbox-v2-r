//! `ordrumbox-probe`: measures synth presets and WAV files, reviews and
//! repairs kits (`AGENTS.md`, "Kits and samples").

mod options;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ordrumbox_core::json::{self, Object, Value};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::SynthPresets;
use ordrumbox_engine::offline::{EXPORT_RATE, RenderSetup};
use ordrumbox_engine::synth_preset::note_seconds;
use ordrumbox_engine::{SampleBank, kits_from_json, wav};
use ordrumbox_probe::choke::{HAT_GROUP, left_to_text, render_choke};
use ordrumbox_probe::fix::fix;
use ordrumbox_probe::kit::{sample_flags, summarize};
use ordrumbox_probe::kit_files::read_kits;
use ordrumbox_probe::measure::{Measures, amplitude_db, measure};
use ordrumbox_probe::mix::measure_mix;
use ordrumbox_probe::plot::to_svg;
use ordrumbox_probe::render::{Repeat, render_note, repeat_difference_db};
use ordrumbox_probe::report::{
    compare, kit_to_json, kit_to_text, mix_to_json, mix_to_text, report_to_json, sound_to_json, sound_to_text,
};
use ordrumbox_probe::sample_tables::{DATA_FILE, DATA_FOLDER, SOURCES, frames, to_rust};

use options::{Options, USAGE, in_checkout, parse_options};

const WAV_EXTENSION: &str = "wav";
const MAX_INDENT: usize = 2;

/// `buffer` in one channel, its two summed at half level: a note at the
/// middle of the field (pan 0) gives the same level in both.
fn mono(buffer: &SampleBuffer) -> SampleBuffer {
    let left = match buffer.right() {
        Some(right) => buffer.left().iter().zip(right).map(|(l, r)| (l + r) * 0.5).collect(),
        None => buffer.left().to_vec(),
    };
    SampleBuffer::mono(left, buffer.sample_rate())
}

/// Every WAV file under `folder`, sorted.
fn wav_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    collect_wav_files(folder, &mut files)?;
    files.sort();
    Ok(files)
}

/// Adds the WAV files of `folder` and its subfolders to `files`, in the order the system lists them.
fn collect_wav_files(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", folder.display()))?.path();
        if path.is_dir() {
            collect_wav_files(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(WAV_EXTENSION)) {
            files.push(path);
        }
    }
    Ok(())
}

/// A name for each file: its stem, or with its folder when two share a stem.
fn unique_names(files: &[String]) -> Vec<String> {
    let stem = |file: &String| {
        Path::new(file).with_extension("").file_name().map_or(file.clone(), |s| s.to_string_lossy().into_owned())
    };
    files
        .iter()
        .map(|file| {
            let name = stem(file);
            if files.iter().filter(|other| stem(other) == name).count() == 1 {
                return name;
            }
            let parent = Path::new(file).parent().and_then(Path::file_name);
            parent.map_or(name.clone(), |folder| format!("{}/{name}", folder.to_string_lossy()))
        })
        .collect()
}

fn read_wav(path: &Path) -> Result<SampleBuffer, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    wav::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_svg(name: &str, m: &Measures, options: &Options) -> Result<(), String> {
    let Some(folder) = &options.svg else { return Ok(()) };
    fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let file: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let path = folder.join(format!("{file}.svg"));
    fs::write(&path, to_svg(name, m)).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_report(report: &Value, options: &Options) -> Result<(), String> {
    let Some(path) = &options.json else { return Ok(()) };
    fs::write(path, report.to_json_pretty(MAX_INDENT)).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    json::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Write what the options ask for and print the sound.
#[derive(Debug, Default)]
struct Outputs {
    sounds: Vec<Value>,
}

impl Outputs {
    fn add(&mut self, name: &str, m: &Measures, repeat: Option<Repeat>, options: &Options) -> Result<(), String> {
        print!("{}", sound_to_text(name, m, repeat));
        self.sounds.push(sound_to_json(name, m, repeat));
        write_svg(name, m, options)
    }

    fn finish(self, settings: Object, options: &Options) -> Result<(), String> {
        write_report(&report_to_json(settings, self.sounds), options)
    }
}

fn run_presets(arguments: &[String]) -> Result<(), String> {
    let options = parse_options(arguments)?;
    let path = options.presets_file()?;
    let value = read_json(&path)?;
    let presets = SynthPresets::from_json(&value).map_err(|e| format!("{}: {e}", path.display()))?;
    let names: Vec<String> = if options.all {
        presets.keys().iter().map(|&key| key.to_owned()).collect()
    } else {
        options.positional.clone()
    };
    if names.is_empty() {
        return Err(format!("give preset names or --all; {} holds: {}", path.display(), presets.keys().join(" ")));
    }
    let settings = options.settings;
    let mut outputs = Outputs::default();
    for name in &names {
        let preset = presets
            .get(name)
            .ok_or_else(|| format!("no preset {name}; {} holds: {}", path.display(), presets.keys().join(" ")))?;
        let buffer = render_note(preset, &settings).map_err(|e| format!("{name}: {e}"))?;
        let repeat = repeat_difference_db(preset, &settings, &buffer).map_err(|e| format!("{name}: {e}"))?;
        if let Some(folder) = &options.wav {
            let path = folder.join(format!("{}.{WAV_EXTENSION}", name.to_lowercase()));
            let bytes = wav::encode_pcm16(&mono(&buffer)).map_err(|e| format!("{}: {e}", path.display()))?;
            fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        outputs.add(name, &measure(&buffer), Some(repeat), &options)?;
    }
    let mut described = Object::new();
    described.insert("note", Value::from(options.note_text.as_deref().unwrap_or("C3")));
    described.insert("velocity", Value::from(settings.velocity));
    described.insert("pan", Value::from(settings.pan));
    described.insert("bpm", Value::from(settings.bpm));
    described.insert("gateSeconds", Value::from(settings.gate()));
    described.insert("sampleRate", Value::from(settings.sample_rate));
    outputs.finish(described, &options)
}

fn run_wavs(arguments: &[String]) -> Result<(), String> {
    let options = parse_options(arguments)?;
    if options.positional.is_empty() {
        return Err(format!("give WAV files\n\n{USAGE}"));
    }
    let mut outputs = Outputs::default();
    for (file, name) in options.positional.iter().zip(unique_names(&options.positional)) {
        outputs.add(&name, &measure(&read_wav(Path::new(file))?), None, &options)?;
    }
    outputs.finish(Object::new(), &options)
}

/// Review each kit: its folder is a kit, its samples are named `kit/sample`. A
/// sample that cannot be read is listed and fails the run, after the others.
fn run_kits(arguments: &[String]) -> Result<(), String> {
    let options = parse_options(arguments)?;
    let root = options.kits_folder()?;
    let entries = fs::read_dir(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    let mut folders = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", root.display()))?.path();
        if path.is_dir() {
            folders.push(path);
        }
    }
    folders.sort();
    let kit_name = |folder: &PathBuf| folder.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let known: Vec<String> = folders.iter().map(kit_name).collect();
    if let Some(unknown) = options.positional.iter().find(|name| !known.contains(name)) {
        return Err(format!("no kit {unknown}; {} holds: {}", root.display(), known.join(" ")));
    }
    let (mut sounds, mut kits, mut unreadable) = (Vec::new(), Vec::new(), Vec::new());
    for (folder, kit) in folders.iter().zip(&known) {
        if !options.positional.is_empty() && !options.positional.contains(kit) {
            continue;
        }
        let files = wav_files(folder)?;
        let mut samples = Vec::new();
        for file in &files {
            let relative = file.strip_prefix(folder).unwrap_or(file).with_extension("");
            let name = format!("{kit}/{}", relative.display());
            match read_wav(file) {
                Ok(buffer) => {
                    let m = measure(&buffer);
                    sounds.push(sound_to_json(&name, &m, None));
                    write_svg(&name, &m, &options)?;
                    samples.push((name, m));
                }
                Err(message) => unreadable.push(message),
            }
        }
        let summary = summarize(kit, &samples);
        print!("{}", kit_to_text(&summary));
        kits.push(kit_to_json(&summary));
    }
    let mut settings = Object::new();
    settings.insert("kits", Value::from(kits));
    write_report(&report_to_json(settings, sounds), &options)?;
    if unreadable.is_empty() {
        return Ok(());
    }
    Err(format!("{} samples could not be read:\n{}", unreadable.len(), unreadable.join("\n")))
}

fn run_mixes(arguments: &[String]) -> Result<(), String> {
    let options = parse_options(arguments)?;
    if options.positional.is_empty() {
        return Err(format!("give WAV files\n\n{USAGE}"));
    }
    let settings = options.settings;
    let step_ms = options.bpm_given.then(|| note_seconds(settings.bpm, settings.steps_per_beat) * 1000.0);
    let mut sounds = Vec::new();
    for (file, name) in options.positional.iter().zip(unique_names(&options.positional)) {
        let buffer = read_wav(Path::new(file))?;
        let mut m = measure(&buffer);
        let mix = measure_mix(&buffer, step_ms);
        print!("{}", mix_to_text(&name, &m, &mix));
        sounds.push(mix_to_json(&name, &m, &mix));
        // A mix has no one pitch: the picture would show the detector's guesses.
        m.pitch_track.clear();
        m.note = None;
        write_svg(&name, &m, &options)?;
    }
    write_report(&report_to_json(Object::new(), sounds), &options)
}

/// Repair each WAV file given, or under each folder given: list what is done
/// and what is still worth a look, and save it only with `--write`.
fn run_fix(arguments: &[String]) -> Result<(), String> {
    let options = parse_options(arguments)?;
    if options.positional.is_empty() {
        return Err(format!("give WAV files or folders\n\n{USAGE}"));
    }
    let mut files = Vec::new();
    for given in &options.positional {
        let path = PathBuf::from(given);
        if path.is_dir() {
            files.extend(wav_files(&path)?);
        } else {
            files.push(path);
        }
    }
    let mut fixed_count = 0;
    for file in &files {
        let fixed = fix(&read_wav(file)?, &options.fix);
        let name = file.display().to_string();
        let m = measure(&fixed.buffer);
        let level_db = options.fix.peak_db.unwrap_or_else(|| amplitude_db(m.peak));
        let remaining = sample_flags(&name, &m, level_db, options.fix.peak_db);
        if fixed.changes.is_empty() && remaining.is_empty() {
            continue;
        }
        println!("{name}");
        for change in &fixed.changes {
            println!("  {change}");
        }
        for flag in &remaining {
            println!("  still: {flag}");
        }
        if fixed.changes.is_empty() {
            continue;
        }
        fixed_count += 1;
        if options.write {
            let bytes = wav::encode_pcm16(&fixed.buffer).map_err(|e| format!("{}: {e}", file.display()))?;
            fs::write(file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        }
    }
    let outcome = if options.write || fixed_count == 0 { "" } else { ": give --write to save them" };
    println!("{fixed_count} of {} files to repair{outcome}", files.len());
    Ok(())
}

/// Render the choke pattern with each kit given (every kit when none is),
/// with the hi-hats in a choke group and in none: print what is left of the
/// open hi-hat after the closed one, and write the mixes with `--wav`.
fn run_choke(arguments: &[String]) -> Result<(), String> {
    let options = parse_options(arguments)?;
    let root = options.kits_folder()?;
    let kits_file = options.kits_file()?;
    let (described, _) =
        kits_from_json(&read_json(&kits_file)?).map_err(|e| format!("{}: {e}", kits_file.display()))?;
    let (kits, issues) = read_kits(&root, &described)?;
    for issue in &issues {
        println!("{}: {}: {}", root.display(), issue.at, issue.message);
    }
    let names: Vec<&str> = kits.iter().map(|kit| kit.name.as_str()).collect();
    if let Some(unknown) = options.positional.iter().find(|name| !names.contains(&name.as_str())) {
        return Err(format!("no kit {unknown}; {} holds: {}", root.display(), names.join(" ")));
    }
    let (bank, unreadable) = SampleBank::load(&kits, |path| fs::read(root.join(path)));
    if !unreadable.is_empty() {
        return Err(format!("{} samples could not be read:\n{}", unreadable.len(), unreadable.join("\n")));
    }
    let presets = options.presets_file()?;
    let mut setup = RenderSetup {
        bank: std::sync::Arc::new(bank),
        scales: Default::default(),
        synths: SynthPresets::from_json(&read_json(&presets)?).map_err(|e| format!("{}: {e}", presets.display()))?,
        kit: String::new(),
        sample_rate: EXPORT_RATE,
        seed: 1,
        returns: Default::default(),
    };
    println!("what is left of the open hi-hat 30 ms after the closed one, against its level");
    for name in
        names.iter().filter(|name| options.positional.is_empty() || options.positional.iter().any(|p| p == *name))
    {
        setup.kit = (*name).to_owned();
        let on = render_choke(&setup, Some(HAT_GROUP))?;
        let off = render_choke(&setup, None)?;
        println!(
            "{name:<16} open {:>6.1} dB   choke {:>10}   no choke {:>10}",
            on.open_db,
            left_to_text(on.left_db),
            left_to_text(off.left_db)
        );
        let Some(folder) = &options.wav else { continue };
        fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for (render, state) in [(&on, "on"), (&off, "off")] {
            let path = folder.join(format!("choke-{name}-{state}.{WAV_EXTENSION}"));
            let bytes = wav::encode(&render.mix.0, &render.mix.1, EXPORT_RATE)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Make the wavetables of [`SOURCES`] from their samples: say whether
/// `data.rs` holds them, and write it with `--write`.
fn run_tables(arguments: &[String]) -> Result<(), String> {
    let options = parse_options(arguments)?;
    let root = options.kits_folder()?;
    let mut tables = Vec::new();
    for (name, source) in SOURCES {
        let buffer = mono(&read_wav(&root.join(source))?);
        let samples: Vec<f64> = buffer.left().iter().map(|x| f64::from(*x)).collect();
        tables.push((name, source, frames(&samples, f64::from(buffer.sample_rate()))));
    }
    let text = to_rust(&tables);
    let file = in_checkout(DATA_FOLDER, "--kits")?.join(DATA_FILE);
    if options.write {
        return fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()));
    }
    let current = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let state = if current == text { "up to date" } else { "differs: give --write to write it" };
    println!("{}: {state}", file.display());
    Ok(())
}

fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.split_first() {
        Some((command, rest)) if command == "preset" => run_presets(rest),
        Some((command, rest)) if command == "wav" => run_wavs(rest),
        Some((command, rest)) if command == "kit" => run_kits(rest),
        Some((command, rest)) if command == "mix" => run_mixes(rest),
        Some((command, rest)) if command == "fix" => run_fix(rest),
        Some((command, rest)) if command == "choke" => run_choke(rest),
        Some((command, rest)) if command == "tables" => run_tables(rest),
        Some((command, [before, after])) if command == "compare" => {
            print!("{}", compare(&read_json(Path::new(before))?, &read_json(Path::new(after))?)?);
            Ok(())
        }
        Some((command, _)) if command == "--help" || command == "-h" => {
            print!("{USAGE}");
            Ok(())
        }
        _ => Err(USAGE.to_owned()),
    }
}

#[expect(clippy::print_stderr, reason = "a command-line tool: its terminal is where a failure goes")]
fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_written_in_one_channel() {
        let stereo = SampleBuffer::from_channels(vec![0.5, -1.0], Some(vec![0.5, 0.0]), 44_100);
        let one = mono(&stereo);
        assert_eq!((one.left(), one.right(), one.sample_rate()), (&[0.5, -0.5][..], None, 44_100));
    }

    #[test]
    fn names_are_unique() {
        let files = ["a/kick.wav", "b/kick.wav", "b/snare.wav"].map(str::to_owned);
        assert_eq!(unique_names(&files), ["a/kick", "b/kick", "snare"]);
    }
}

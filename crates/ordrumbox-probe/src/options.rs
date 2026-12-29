//! The command line of `ordrumbox-probe`: its usage, its options, and the
//! files of this checkout they default to.

use std::path::PathBuf;

use ordrumbox_core::midi_keys::semitone_ratio;
use ordrumbox_core::midi_keys::{C3_KEY, MIDI_KEYS, parse_key_name};
use ordrumbox_probe::fix::FixSettings;
use ordrumbox_probe::render::NoteSettings;

pub(crate) const USAGE: &str = "\
ordrumbox-probe preset <name>... | --all  [options]   measure synth presets
ordrumbox-probe wav <file>...  [--json f] [--svg d]   measure WAV files, one sound each
ordrumbox-probe kit [<kit>...]  [--kits d] [...]      review kits: a summary and what is worth a look
ordrumbox-probe mix <file>...  [--bpm n] [...]        measure exports: loudness, true peak, hits
ordrumbox-probe compare <before.json> <after.json>    what changed between two reports
ordrumbox-probe fix <file|folder>...  [--write] [...] repair what kit flags: lists it, saves it with --write
ordrumbox-probe choke [<kit>...]  [--wav d] [...]     an open hi-hat cut by a closed one, with and without choke
ordrumbox-probe tables  [--kits d] [--write]          the synth's wavetables made from kit samples: is data.rs up to date

options of preset:
  --presets <file>        presets file (default: assets/data/synth_presets.json of this checkout)
  --note <C3>             note played (default C3)
  --velocity <0-1>        default 0.8
  --pan <-1..1>           default 0
  --bpm <n>               default 120
  --steps-per-beat <n>    default 4; the app holds a synth note for one step
  --gate <seconds>        hold the note this long instead
  --rate <hz>             default 48000
  --wav <folder>          also write each note there, <name>.wav in lower case: mono, 16-bit PCM
options of kit, choke and tables:
  --kits <folder>         one folder per kit (default: assets/kits of this checkout)
options of kit and choke:
  --kits-file <file>      the kits.json of --kits (default: assets/data/kits.json of this checkout); kit checks the
                          root notes of the melodic samples against it, and skips that for other kits without one
options of choke:
  --presets <file>        presets file (default: assets/data/synth_presets.json of this checkout)
  --wav <folder>          also write the mixes there, choke-<kit>-on.wav and choke-<kit>-off.wav
options of tables:
  --write                 write them over the synth's recipes/data.rs
options of mix:
  --bpm <n>               check the hits on a grid of this tempo
  --steps-per-beat <n>    of that grid, default 4
options of fix:
  --write                 save the repaired files over the originals, 16-bit PCM
  --peak <dB> | keep      peak level to set (default -3)
  --fade-out <ms>         length of a fade-out (default 130)
  --highpass <hz>         also filter out what is below
  --length <ms>           also cut what is longer, and fade it out
all of preset, wav, kit and mix:
  --json <file>           write the report, curves included
  --svg <folder>          write one picture per sound
";
/// A command that measures or repairs, by the options it takes (`compare` takes none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Task {
    Preset,
    Wav,
    Kit,
    Mix,
    Fix,
    Choke,
    Tables,
}

impl Task {
    /// Its name on the command line.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Preset => "preset",
            Self::Wav => "wav",
            Self::Kit => "kit",
            Self::Mix => "mix",
            Self::Fix => "fix",
            Self::Choke => "choke",
            Self::Tables => "tables",
        }
    }

    /// The options it reads: any other is refused, as it would do nothing.
    const fn options(self) -> &'static [&'static str] {
        match self {
            Self::Preset => &[
                "--all",
                "--presets",
                "--note",
                "--velocity",
                "--pan",
                "--bpm",
                "--steps-per-beat",
                "--gate",
                "--rate",
                "--wav",
                "--json",
                "--svg",
            ],
            Self::Wav => &["--json", "--svg"],
            Self::Kit => &["--kits", "--kits-file", "--json", "--svg"],
            Self::Mix => &["--bpm", "--steps-per-beat", "--json", "--svg"],
            Self::Fix => &["--write", "--peak", "--fade-out", "--highpass", "--length"],
            Self::Choke => &["--kits", "--kits-file", "--presets", "--wav"],
            Self::Tables => &["--kits", "--write"],
        }
    }
}

const PRESETS_FILE: &str = "assets/data/synth_presets.json";
const KITS_FOLDER: &str = "assets/kits";
const KITS_FILE: &str = "assets/data/kits.json";

/// The options after a command's positional arguments.
#[derive(Debug, Default)]
pub(crate) struct Options {
    pub(crate) positional: Vec<String>,
    /// Given with `--all`: every preset rather than those named.
    pub(crate) wants_all: bool,
    pub(crate) presets: Option<PathBuf>,
    pub(crate) kits: Option<PathBuf>,
    pub(crate) kits_file: Option<PathBuf>,
    /// The tempo given with `--bpm`: a mix is checked on a grid only when asked.
    pub(crate) grid_bpm: Option<f64>,
    pub(crate) json: Option<PathBuf>,
    pub(crate) svg: Option<PathBuf>,
    /// Given with `--wav`: where `preset` writes its notes.
    pub(crate) wav: Option<PathBuf>,
    pub(crate) note_text: Option<String>,
    pub(crate) settings: NoteSettings,
    /// Given with `--write`: `fix` only lists its repairs unless asked.
    pub(crate) wants_write: bool,
    pub(crate) fix: FixSettings,
}

impl Options {
    /// `--presets`, else this checkout's presets.
    pub(crate) fn presets_file(&self) -> Result<PathBuf, String> {
        self.presets.clone().map_or_else(|| in_checkout(PRESETS_FILE, "--presets"), Ok)
    }

    /// `--kits`, else this checkout's kits.
    pub(crate) fn kits_folder(&self) -> Result<PathBuf, String> {
        self.kits.clone().map_or_else(|| in_checkout(KITS_FOLDER, "--kits"), Ok)
    }

    /// The `kits.json` that describes [`Self::kits_folder`]: `--kits-file`,
    /// else this checkout's, which describes only this checkout's kits.
    pub(crate) fn kits_file(&self) -> Result<PathBuf, String> {
        match (&self.kits_file, &self.kits) {
            (Some(file), _) => Ok(file.clone()),
            (None, None) => in_checkout(KITS_FILE, "--kits-file"),
            (None, Some(folder)) => Err(format!("give --kits-file, the kits.json that describes {}", folder.display())),
        }
    }
}

/// Parse `text` as `key`'s number, within `range`.
fn number_in(key: &str, text: &str, range: std::ops::RangeInclusive<f64>) -> Result<f64, String> {
    let value: f64 = text.parse().map_err(|_| format!("{key}: {text} is not a number"))?;
    if !range.contains(&value) {
        return Err(format!("{key}: {text} is out of {} to {}", range.start(), range.end()));
    }
    Ok(value)
}

/// A whole number within `range`, else why not.
fn whole_in(key: &str, text: &str, range: std::ops::RangeInclusive<f64>) -> Result<f64, String> {
    let value = number_in(key, text, range)?;
    if value.fract() != 0.0 {
        return Err(format!("{key}: {text} is not a whole number"));
    }
    Ok(value)
}

/// Pitch ratio of a note name such as `C3` or `F#2`.
fn note_ratio(text: &str) -> Result<f64, String> {
    let midi = parse_key_name(text).map_err(|e| format!("--note: {e}"))?;
    if !MIDI_KEYS.contains(&midi) {
        return Err(format!("--note: {text} is not a MIDI key (C-1 to G9)"));
    }
    Ok(semitone_ratio(f64::from(midi) - C3_KEY))
}

/// The options of `arguments`, given to `task`, or what is wrong with them (with the usage).
pub(crate) fn parse_options(task: Task, arguments: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut iter = arguments.iter();
    while let Some(argument) = iter.next() {
        if argument.starts_with("--") && !task.options().contains(&argument.as_str()) {
            return Err(format!("{} has no option {argument}\n\n{USAGE}", task.name()));
        }
        if argument == "--all" {
            options.wants_all = true;
            continue;
        }
        if argument == "--write" {
            options.wants_write = true;
            continue;
        }
        if !argument.starts_with("--") {
            options.positional.push(argument.clone());
            continue;
        }
        let value = iter.next().ok_or_else(|| format!("{argument} needs a value"))?;
        let settings = &mut options.settings;
        match argument.as_str() {
            "--presets" => options.presets = Some(value.into()),
            "--kits" => options.kits = Some(value.into()),
            "--kits-file" => options.kits_file = Some(value.into()),
            "--json" => options.json = Some(value.into()),
            "--svg" => options.svg = Some(value.into()),
            "--wav" => options.wav = Some(value.into()),
            "--note" => {
                settings.ratio = note_ratio(value)?;
                options.note_text = Some(value.clone());
            }
            "--velocity" => settings.velocity = number_in(argument, value, 0.0..=1.0)?,
            "--pan" => settings.pan = number_in(argument, value, -1.0..=1.0)?,
            "--bpm" => {
                settings.bpm = number_in(argument, value, 1.0..=999.0)?;
                options.grid_bpm = Some(settings.bpm);
            }
            // Whole and within 1–64: the cast is exact.
            "--steps-per-beat" => settings.steps_per_beat = whole_in(argument, value, 1.0..=64.0)? as i32,
            "--gate" => settings.gate_seconds = Some(number_in(argument, value, 0.0..=60.0)?),
            // Whole and within 8000–192000: the cast is exact.
            "--rate" => settings.sample_rate = whole_in(argument, value, 8000.0..=192_000.0)? as u32,
            "--peak" if value == "keep" => options.fix.peak_db = None,
            "--peak" => options.fix.peak_db = Some(number_in(argument, value, -60.0..=0.0)?),
            "--fade-out" => options.fix.fade_out_ms = number_in(argument, value, 1.0..=10_000.0)?,
            "--highpass" => options.fix.highpass_hz = Some(number_in(argument, value, 1.0..=2000.0)?),
            "--length" => options.fix.length_ms = Some(number_in(argument, value, 1.0..=60_000.0)?),
            _ => return Err(format!("unknown option {argument}\n\n{USAGE}")),
        }
    }
    Ok(options)
}

/// `relative` in the checkout around the current folder.
pub(crate) fn in_checkout(relative: &str, option: &str) -> Result<PathBuf, String> {
    let current = std::env::current_dir().map_err(|e| format!("current folder: {e}"))?;
    current
        .ancestors()
        .map(|folder| folder.join(relative))
        .find(|path| path.exists())
        .ok_or_else(|| format!("no {relative} above {}: give {option}", current.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_give_their_ratio() {
        assert_eq!(note_ratio("C3").unwrap(), 1.0);
        assert_eq!(note_ratio("c4").unwrap(), 2.0);
        assert!((note_ratio("F#2").unwrap() - 2f64.powf(-6.0 / 12.0)).abs() < 1e-12);
        assert!(note_ratio("H3").is_err() && note_ratio("C").is_err());
        assert!(note_ratio("C10").is_err() && note_ratio("C999999999").is_err());
    }

    #[test]
    fn options_refuse_what_they_cannot_use() {
        let parse_for =
            |task, list: &[&str]| parse_options(task, &list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        let parse = |list: &[&str]| parse_for(Task::Preset, list);
        let options = parse(&["BASS0", "--velocity", "0.5", "--gate", "1"]).unwrap();
        assert_eq!(options.positional, ["BASS0"]);
        assert_eq!((options.settings.velocity, options.settings.gate_seconds), (0.5, Some(1.0)));
        assert!(parse(&["--velocity", "2"]).is_err());
        assert!(parse(&["--bpm"]).is_err());
        assert!(parse(&["--nope", "1"]).is_err());
        let parse = |list: &[&str]| parse_for(Task::Fix, list);
        let fix = parse(&["kits", "--write", "--peak", "keep", "--highpass", "80"]).unwrap();
        assert!(fix.wants_write);
        assert_eq!((fix.fix.peak_db, fix.fix.highpass_hz), (None, Some(80.0)));
        assert_eq!(parse(&["--peak", "-6"]).unwrap().fix.peak_db, Some(-6.0));
        assert!(parse(&["--peak", "3"]).is_err());
        // An option of another command would do nothing.
        assert!(parse(&["kits", "--json", "r.json"]).unwrap_err().starts_with("fix has no option --json"));
        assert!(parse_for(Task::Wav, &["a.wav", "--write"]).is_err());
    }

    #[test]
    fn every_option_a_command_takes_is_known_and_in_the_usage() {
        let tasks = [Task::Preset, Task::Wav, Task::Kit, Task::Mix, Task::Fix, Task::Choke, Task::Tables];
        for (task, option) in tasks.iter().flat_map(|task| task.options().iter().map(move |option| (task, option))) {
            assert!(USAGE.contains(option), "{task:?} {option}");
            let error = parse_options(*task, &[(*option).to_owned(), "nonsense".to_owned()]).err().unwrap_or_default();
            assert!(!error.contains("unknown option"), "{task:?}: {error}");
        }
    }

    #[test]
    fn given_files_are_used_and_other_kits_need_their_description() {
        let parse = |list: &[&str]| {
            parse_options(Task::Choke, &list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()).unwrap()
        };
        let given = parse(&["--presets", "p.json", "--kits", "k", "--kits-file", "k.json"]);
        assert_eq!(given.presets_file().unwrap(), PathBuf::from("p.json"));
        assert_eq!(given.kits_folder().unwrap(), PathBuf::from("k"));
        assert_eq!(given.kits_file().unwrap(), PathBuf::from("k.json"));
        // Other kits than this checkout's are not described by its kits.json.
        assert!(parse(&["--kits", "k"]).kits_file().unwrap_err().contains("--kits-file"));
    }
}

//! What a control of the track editor, the note editor, the kit editor or the
//! header is, for its tooltip: its whole name, then what it does. The panels
//! label their controls with a word or two; the tooltip says what they do.
// audit: allow(function size): tables of tooltip texts, one line a control.

use crate::command::Command;
use crate::editors;
use crate::menu;
use crate::panel::{
    BreedControl, ChordControl, EditorTab, GenerationTab, Id, JamControl, LfoControl, LfoParam, MapControl,
    OrbitControl, StageFace, Step, SynthButton, ViewButton,
};
use crate::play_mode::PlayMode;
use crate::song_button::SongButton;
use ordrumbox_core::Switch;
use ordrumbox_core::{Macro, Stutter, Trigger};
use ordrumbox_engine::kit::edit::KitText;
use ordrumbox_engine::kit::edit::SampleField;
use std::borrow::Cow;

/// A control's tooltip: its whole name and what it does.
pub type Help = [&'static str; 2];

/// The tooltip of control `id` as the window shows it: its title followed by
/// its key from the table of shortcuts, Cmd for Ctrl on macOS.
pub fn tip(id: Id) -> Option<[Cow<'static, str>; 2]> {
    let [title, text] = help(id)?;
    let title = match key(id).filter(|key| !key.is_empty()) {
        Some(key) => format!("{title} ({})", menu::shown(key)).into(),
        None => title.into(),
    };
    Some([title, menu::shown(text)])
}

/// The key of control `id`: that of the command it runs, or of its stutter.
fn key(id: Id) -> Option<Cow<'static, str>> {
    let command = match id {
        Id::Command(command) => command,
        Id::Transport => Command::PlayPattern,
        Id::GeneratePattern => Command::GeneratePattern,
        Id::View(view) => view.command(),
        Id::SongButton(SongButton::Loop) => Command::ToggleLoop,
        Id::SongButton(SongButton::Rewind) => Command::Rewind,
        Id::MixerToggle(_, Switch::Mute) => Command::Mute,
        Id::MixerToggle(_, Switch::Solo) => Command::Solo,
        Id::Stutter(stutter) => return Some(menu::stutter_written(stutter)),
        _ => return None,
    };
    Some(menu::written(command))
}

/// The tooltip of control `id` (or of the row label of a setting), if it
/// has one, without its key.
pub fn help(id: Id) -> Option<Help> {
    Some(match id {
        Id::Tab(tab) => tab_help(tab),
        Id::FxPower(fx) | Id::MixerFx(_, fx) | Id::TrackFx(_, fx) => {
            editors::fx_def(fx).map(|fx| [fx.label, fx.help])?
        }
        Id::GenerationTab(tab) => match tab {
            GenerationTab::Groovy => ["Groovy (Manual out of Evolve)", "how the hits vary from loop to loop"],
            GenerationTab::Engine => ["Engine", "what Evolve adds to the notes"],
            GenerationTab::Compose => ["Compose", "how a drum line is written: hits, complexity, style"],
        },
        Id::GenerationAdvanced => ["Advanced settings", "the manual, Groovy, Engine and Compose settings"],
        Id::Regenerate => ["New line", "write this track's line again, in its style"],
        Id::LaneList => ["Lane list", "which note setting the bars under the grid or the piano roll show"],
        Id::LfoPower(_) => ["LFO on / off", "lit: this setting moves with its LFO"],
        Id::LfoAdd => ["Add an LFO", "choose the setting it moves; a right click on its knob does the same"],
        Id::LfoEdit(_) => ["Edit this LFO", "its wave, its rate and its range"],
        Id::LfoWave(..) => ["LFO wave", "the shape the setting follows"],
        Id::LfoRate(..) => ["LFO rate", "the length of its wave, at the tempo: in measures, or 1/4 for a beat"],
        Id::LfoPopup(control) => match control {
            LfoControl::Ground => return None,
            LfoControl::Close => ["Close", "Escape does the same"],
            LfoControl::Value => ["Value", "type a number, then Enter"],
            LfoControl::Default => ["Default value", "the setting as on a new track"],
            LfoControl::Copy => ["Copy the value", "to paste it on another control"],
            LfoControl::Paste => ["Paste the value", "the one copied from another control"],
        },
        Id::Lfo(_, param) => match param {
            LfoParam::Min => ["LFO minimum", "the lowest value the setting reaches"],
            LfoParam::Max => ["LFO maximum", "the highest value the setting reaches"],
            LfoParam::Phase => ["LFO phase", "where in its wave the LFO starts"],
        },
        Id::AutoAssign => ["Auto sample", "the kit picks the sample from the track's name"],
        Id::Instrument => ["Instrument", "the kind of sound the track asks the kit for (a click: by category)"],
        Id::TrackList => {
            ["Track", "the track edited, and what it plays: the pattern's tracks, or the whole song's in song mode"]
        }
        Id::RollTrack => ["Track", "the track whose notes the piano roll shows, the track editor's too"],
        Id::Sample => ["Sample", "the audio file the track plays"],
        Id::Synth => ["Synth preset", "the soft-synth sound the track plays instead of a sample"],
        Id::SynthCards => ["Cards", "fold a card down to its head (►), or unfold it (▼); kept for next time"],
        Id::SynthButton(SynthButton::Breed) => ["Breed a sound", "eight children of this preset: listen, pick, go on"],
        Id::Orbit(OrbitControl::Play) => ["The DJ", "a click plays the pattern or the song, or stops it"],
        Id::Orbit(OrbitControl::Turn(Step::Previous)) => ["Beats before", "the turn before the one shown"],
        Id::Orbit(OrbitControl::Turn(Step::Next)) => ["Beats after", "the turn after the one shown"],
        Id::Jam(control) => jam_help(control),
        Id::OrbitLoop(_) => setting_help("loopLength")?,
        Id::Chord(control) => chord_help(control)?,
        Id::SoundMap(MapControl::Toggle) => ["Try others", "the sounds of every kit for the track: listen, then pick"],
        Id::SoundMap(MapControl::PreviousTrack) => ["Track before", "the sounds for the track before this one"],
        Id::SoundMap(MapControl::NextTrack) => ["Track after", "the sounds for the track after this one"],
        Id::SoundMap(MapControl::More) => ["More sounds", "those that did not fit, then the first ones again"],
        Id::Breed(BreedControl::Strangeness) => ["Strangeness", "how far the children go from their parent"],
        Id::Breed(BreedControl::Other) => ["Mix with", "a second parent: each child has parts of both"],
        Id::Breed(BreedControl::NoOther) => ["One parent", "no second parent"],
        Id::Breed(BreedControl::Again) => ["Eight new ones", "eight other children of the same parent"],
        Id::Breed(BreedControl::Save) => {
            ["Save this sound", "as a preset of its own; the one you started from is as it was again"]
        }
        Id::SynthOn => ["Synth", "on: the track plays its synth preset instead of its sample"],
        Id::SynthStep(Step::Previous) => ["Previous synth preset", "the preset before the one shown"],
        Id::SynthStep(Step::Next) => ["Next synth preset", "the preset after the one shown"],
        Id::FrontWave => ["Wave", "the wave of the preset's first oscillator"],
        Id::FrontKnob(path) => editors::front_control(path).map(|control| [control.label, control.help])?,
        Id::TrackSelectStep(_, Step::Previous) => ["Previous type", "the effect's type before the one shown"],
        Id::TrackSelectStep(_, Step::Next) => ["Next type", "the effect's type after the one shown"],
        Id::LoadSample => ["Load sample", "replace the track's sample with a file"],
        Id::KitKnob(field) | Id::SampleKnob(field) | Id::KitToggle(field) | Id::SampleToggle(field) => match field {
            SampleField::Gain => ["Gain", "the sample's level, in dB"],
            SampleField::Transpose => ["Tune", "the sample's pitch, in semitones"],
            SampleField::Decay => ["Decay", "how long the sample rings, in ms"],
            SampleField::Start => ["Start", "where playback starts in the sample, in ms"],
            SampleField::End => ["End", "where playback ends in the sample, in ms"],
            SampleField::LoopStart => {
                ["Loop in", "where the loop starts, in ms: the sound plays its way in, then loops"]
            }
            SampleField::LoopEnd => ["Loop out", "where the loop ends, in ms"],
            SampleField::Attack => ["Attack", "the time the sound takes to reach its level, in ms"],
            SampleField::Hold => ["Hold", "the time the sound stays at its level before it decays, in ms"],
            SampleField::Reverse => ["Reverse", "play the sample backwards, from its end to its start"],
            SampleField::Gate => [
                "Gate",
                concat!(
                    "hold the sound for the note's length, then let it decay: ",
                    "with a loop, a note lasts as long as it is written",
                ),
            ],
            SampleField::Loop => ["Loop", "play between loop in and loop out over and over, until the decay ends it"],
        },
        Id::KitKit => ["Move to kit", "the selected sample, moved into another kit"],
        Id::KitSampleInstrument(_) => {
            ["Instrument", "the kind of sound this sample is (a click: by category); tracks of it play it"]
        }
        Id::KitAutoInstrument(_) => [
            "From name",
            "the instrument guessed from the sample's file name (kick_01.wav: KICK); lit where it is another one",
        ],
        Id::KitPlayedBy => [
            "Played by track",
            "the tracks (rows) of the pattern shown that play this sample; another pattern may use other ones",
        ],
        Id::KitText(KitText::Title) => ["Kit title", "a click edits it; saved with the kits"],
        Id::KitText(KitText::Description) => ["Kit notes", "what the kit is, where it comes from; a click edits them"],
        Id::SongList => ["Song", "the song shown and played in song mode"],
        Id::SongButton(button) => song_button_help(button),
        Id::SongDescription => ["Song description", "what the song is; a click edits it"],
        Id::RecordAutomation => {
            ["Record automation", "while the song plays, the mixer's faders, M and S write its automation lanes"]
        }
        Id::Transport => ["Play / Stop", "the pattern in a loop, or the song in song mode"],
        Id::Master(key) => match crate::output::stage(key) {
            Some(stage) => stage.help,
            None => crate::output::find(key)?.help,
        },
        Id::Returns(key) => crate::output::find_return(key)?.help,
        Id::Panic => ["Panic", "every sound cut at once, the echoes and reverbs too"],
        Id::PatternList => ["Pattern", "the pattern shown, by style; typing searches every pattern by name"],
        Id::Bpm => ["Tempo", "beats per minute: every pattern's; the song's in song mode or while it plays"],
        Id::Beats => ["Beats", "the pattern's length, in beats"],
        Id::StyleList => ["Style", "the style ♫ makes the pattern in; picking one changes no note"],
        Id::GeneratePattern => ["Make the pattern again", "in its style: new tracks and lines"],
        Id::Try(_) => ["Try", "the pattern as it was: a click goes back to it"],
        Id::KeepTry => ["Keep", "the pattern as it is kept among its tries, or let go when it is lit"],
        Id::AutoAll => ["Evolve", "every unlocked track in Evolve, or out of it: a new line as they play"],
        Id::Macro(m) => macro_help(m),
        Id::Command(command) => command_help(command)?,
        Id::Stutter(stutter) => stutter_help(stutter),
        Id::PatternScale => ["Scale", "the scale the next bass and chord lines are generated in"],
        Id::PatternKey => ["Key", "semitones the next generated lines move up"],
        Id::PatternGroove => {
            ["Groove", "which steps of the beat play late or hard, on every track without a groove of its own"]
        }
        Id::PatternGrooveAmount => ["Groove amount", "how much of the pattern's groove plays: its delays, in beats"],
        Id::View(view) => view_help(view),
        Id::Mode(PlayMode::Pattern) => ["Pattern", "Space plays one pattern, over and over, whatever the view"],
        Id::Mode(PlayMode::Song) => {
            ["Song", "Space plays the song, whatever the view: the grid shows the pattern playing"]
        }
        Id::TrackVolume(_) => ["Volume", "the track's level: the track editor's Volume knob too"],
        Id::MixerKnob(_, key) => setting_help(key)?,
        Id::MixerName(_) => {
            ["Track", "click: edit it   double-click: piano roll   right-click: menu   Left, Right: the other tracks"]
        }
        Id::MixerToggle(_, Switch::Mute) => ["Mute", "the track plays nothing"],
        Id::MixerToggle(_, Switch::Solo) => ["Solo", "only the soloed tracks play"],
        Id::Decay => setting_help("decay")?,
        Id::KnobBar(key)
        | Id::Fx(key)
        | Id::Generation(key)
        | Id::Compose(key)
        | Id::Loop(key)
        | Id::TrackSelect(key)
        | Id::Toggle(key)
        | Id::Row(key)
        | Id::NoteKnob(key)
        | Id::NoteFader(key)
        | Id::NoteSpin(key)
        | Id::NoteSelect(key) => setting_help(key)?,
        _ => return None,
    })
}

/// A button of the song's cards.
const fn song_button_help(button: SongButton) -> Help {
    match button {
        SongButton::New => ["New song", "an empty song, its name typed"],
        SongButton::Duplicate => ["Duplicate song", "a copy of the song, added and selected"],
        SongButton::Rename => ["Rename song", "the song's name, typed"],
        SongButton::Delete => ["Delete song", "the song deleted (undo brings it back)"],
        SongButton::Loop => ["Loop", "the song's loop on or off; without one, over the clips selected"],
        SongButton::ClearLoop => ["Clear the loop", "no loop: the song plays to its end"],
        SongButton::Rewind => ["Rewind", "back to the start of the song or of its loop"],
        SongButton::Follow => ["Follow", "the view turns its pages with the playhead; scrolling turns it off"],
        SongButton::ZoomOut => ["Zoom out", "more measures across (Ctrl+wheel)"],
        SongButton::ZoomIn => ["Zoom in", "fewer measures across (Ctrl+wheel)"],
        SongButton::Fit => ["Fit", "the whole song across the panel"],
        SongButton::ResumeAutomation => ["Resume automation", "every lane a control took back, played again"],
        SongButton::ExportWav => ["Export WAV", "the song to a WAV file"],
        SongButton::ExportStems => ["Export stems", "one WAV per track of the song"],
        SongButton::ExportMidi => ["Export MIDI", "the song to a MIDI file, a track per instrument"],
        SongButton::InsertMeasure => ["Insert a measure", "at the playhead; clips and automation move on"],
        SongButton::DeleteMeasure => ["Delete the measure", "at the playhead, with its clips and automation"],
        SongButton::SwapParts => ["Swap two parts", "two different parts, picked at random, trade places"],
        SongButton::Break => ["Surprise break", "a part, picked at random, falls calm just before the next one"],
        SongButton::Finish => ["Build a bigger finish", "the last measures climb to the wildest energy"],
    }
}

const fn jam_help(control: JamControl) -> Help {
    match control {
        JamControl::Face(StageFace::Tracks) => ["Stage", "the tracks where they are heard, over the pads to play live"],
        JamControl::Face(StageFace::Pedals) => {
            ["Pedals", "the effects of the track as pedals, in the place of the stage"]
        }
        JamControl::Track(_) => ["The track", "click: mute it (it sleeps), or wake it up"],
        JamControl::Learn => ["MIDI learn", "lit: click a control, then hit a pad or turn a knob of your controller"],
        JamControl::Filter => ["Filter", "the filter of the whole mix: drag across the surface"],
        JamControl::Echo => ["Echo", "the whole mix thrown into the echo: drag up the surface"],
    }
}

const fn chord_help(control: ChordControl) -> Option<Help> {
    Some(match control {
        // The help line says it, and a tooltip would hide the wheel.
        ChordControl::Wheel => return None,
        ChordControl::NoteCount(3) => ["Three notes", "the plain chord: C, Am"],
        ChordControl::NoteCount(4) => ["Four notes", "with the seventh: Cmaj7, Am7"],
        ChordControl::NoteCount(_) => ["Five notes", "with the seventh and the ninth: Cmaj9, Am9"],
        ChordControl::Length => ["Length", "how long the notes are held"],
        ChordControl::Octave => ["Octave", "the chords higher or lower (on the piano roll, a drag chooses it)"],
        ChordControl::Add => ["Add the chord", "at the cursor, which goes on to where the chord ends"],
    })
}

const fn tab_help(tab: EditorTab) -> Help {
    match tab {
        EditorTab::Fx => ["Effects", "reverb, delay, saturation, compressor, sidechain, filter and EQ"],
        EditorTab::Sound => ["Sound", "the sample or synth the track plays"],
        EditorTab::Lfo => ["LFO", "a setting moved up and down as it plays"],
        EditorTab::Loop => ["Loop", "steps per beat, loop length, groove"],
        EditorTab::Chords => ["Chords", "the chords that fit the pattern's key: hear them, put them down"],
        EditorTab::Generate => ["Generation", "Evolve or Lock, and how the line is written"],
    }
}

/// A header button that runs a command of the menus.
const fn command_help(command: Command) -> Option<Help> {
    Some(match command {
        Command::PreviousPattern => {
            ["Previous pattern", "the pattern before it shown, played once the loop playing ends"]
        }
        Command::NextPattern => ["Next pattern", "the pattern after it shown, played once the loop playing ends"],
        Command::Record => ["Record", "the notes played, written into the pattern as it plays"],
        Command::Binaural => [
            "Binaural",
            "for headphones: each track is heard from its place on the stage, round you and near or far; exports too",
        ],
        Command::LowCpu => [
            "Low CPU",
            "for a slow computer: the synth's drive is played more cheaply, a little rougher in the highs; exports are not",
        ],
        Command::Metronome => ["Click", "the metronome: a click on every beat while playing"],
        Command::TapTempo => ["Tap tempo", "a click on each beat sets the tempo"],
        Command::NewPattern => ["New pattern", "an empty pattern after the last one"],
        Command::DuplicatePattern => ["Duplicate", "a copy of the pattern after it"],
        Command::RenamePattern => ["Name", "the pattern's name, typed"],
        Command::PatternDescription => ["Description", "what the pattern is, typed"],
        Command::PatternTags => ["Tags", "the pattern's style then its features, typed"],
        Command::PatternInfo => ["Info", "the pattern's name, description and tags, typed in one form"],
        Command::Quantize => ["Quantize", "notes moved onto the grid: the zone, the cursor's track, else the pattern"],
        Command::Humanize => {
            ["Humanize", "notes played a little off, as by hand: the zone, the cursor's track, else the pattern"]
        }
        Command::ClearPattern => ["Clear", "every note of the pattern removed, its tracks kept"],
        Command::CompactTracks => ["Compact", "each track's loop cut to the part it repeats"],
        Command::GenerateDrums => ["Drums", "new drum lines in the style, once"],
        Command::GenerateBass => ["Bass", "a new bass line in the style, once"],
        Command::PerformAuto => {
            ["Perform", "fills, drops, sweeps and mutes drawn loop after loop, as much as VARIATION says"]
        }
        Command::Perform(Trigger::Fill) => {
            ["Fill", "a roll of the snare (else a clap or a percussion) on the loop's last beat, the other drums out"]
        }
        Command::Perform(Trigger::Drop) => ["Drop", "from the next beat: the kick and the bass out"],
        Command::Perform(Trigger::Sweep) => ["Sweep", "from the next beat: a low-pass filter opening"],
        Command::Perform(Trigger::Echo) => ["Echo", "the loop's last beat thrown into the echo"],
        Command::Perform(Trigger::Swap) => {
            ["Swap", "next beats: 2 to 6 notes of the bass or the lead traded, the last of their beats"]
        }
        Command::Perform(Trigger::Octave) => {
            ["Octave", "from the next beat: every other note of the bass or the lead an octave up"]
        }
        Command::Perform(Trigger::Double) => {
            ["Double", "from the next beat: the notes of a drum doubled half a step later"]
        }
        Command::Perform(Trigger::Shuffle) => {
            ["Shuffle", "from the next beat: the steps of a hat or a percussion shuffled"]
        }
        Command::Perform(Trigger::Percs) => {
            ["Percs", "from the next beat: ghost notes on the empty steps of the percussions"]
        }
        Command::Perform(Trigger::Repeat) => ["Repeat", "the loop's first beat played again on its last"],
        Command::Perform(Trigger::Half) => ["Half", "from the next beat: the drums at half time"],
        Command::Perform(Trigger::Reverse) => {
            ["Reverse", "from the next beat: the steps of a drum played back to front"]
        }
        Command::Perform(Trigger::Gate) => {
            ["Gate", "from the next beat: the hats and the melodic tracks cut every other sixteenth"]
        }
        Command::GenerateChords => ["Chords", "new chords in the style, once"],
        Command::SelectRandomKit => ["Random kit", "a kit picked at random"],
        Command::ConvertToSynth => {
            ["Synths on every track", "each on the preset of its name (in the song view: of every pattern of the song)"]
        }
        Command::AutoAssignAll => {
            ["Auto samples on every track", "each back on its instrument's kit sample (song view: in all its patterns)"]
        }
        Command::RandomSamples => {
            ["Random samples on every track", "each on one of any kit (song view: of all its patterns)"]
        }
        Command::TrackEditor => ["Track editor", "the focused track's settings, shown or folded away"],
        Command::NoteEditor => ["Note editor", "the selected note's settings, shown or folded away"],
        _ => return None,
    })
}

const fn macro_help(m: Macro) -> Help {
    match m {
        Macro::Energy => ["Energy", "hits and densities of every track, 50: as written"],
        Macro::Complexity => ["Complexity", "complexity and syncopation of the drums, 50: as written"],
        Macro::Variation => ["Variation", "how much Evolve and Perform change from loop to loop, 50: as written"],
    }
}

const fn view_help(view: ViewButton) -> Help {
    match view {
        ViewButton::Grid => ["Grid", "the step grid"],
        ViewButton::Orbit => ["Orbit", "the pattern on a record: a ring a track, played round and round"],
        ViewButton::Stage => ["Stage", "the tracks placed by ear: left or right, quiet or loud, their reverb and echo"],
        ViewButton::PianoRoll => ["Piano roll", "the focused track's notes by pitch"],
        ViewButton::Song => ["Song", "patterns arranged into a song"],
        ViewButton::Synth => ["Synth", "the soft-synth presets"],
        ViewButton::Mixer => {
            ["Mixer", "every track's level, pan and sends, the shared echo and reverb, the master bus"]
        }
        ViewButton::Kit => ["Kit editor", "the kit's samples and their settings"],
    }
}

/// A track or note setting, by its key in the library file.
fn setting_help(key: &str) -> Option<Help> {
    Some(match key {
        // Knob bar.
        "volume" => ["Volume", "the track's level: the slider by its name in the grid too"],
        "pan" => ["Pan", "left (-100) to right (100)"],
        "transpose" => ["Transpose", "the track's pitch, in semitones"],
        "decay" => ["Decay", "how long the sample rings, in ms (the sample's, every track)"],
        // Effects.
        "reverbMix" | "delayMix" | "saturationBlend" => ["Mix", "how much of the effect is heard"],
        "reverbType" => ["Room type", "the kind of room"],
        "delayBeats" => ["Delay time", "the time between echoes, in beats"],
        "delayFeedback" => ["Feedback", "how much of each echo comes back"],
        "echoSend" => ["Echo send", "how much goes to the shared echo, which plays on when the send closes"],
        "reverbSend" => ["Reverb send", "how much goes to the shared spring reverb"],
        "delayType" => ["Delay type", "slap: one echo; tape; pingpong: left and right"],
        "saturationType" => ["Saturation type", "soft, hard, tape, tube, or fold: peaks turned back down"],
        "saturationMix" => ["Drive", "how hard the sound is pushed into the saturation, 0 off"],
        "saturationBias" => ["Bias", "drives one side more: warmer, with even harmonics"],
        "saturationTone" => ["Tone", "tilts the driven sound: darker under 0, brighter over"],
        "saturationSplitHz" => ["Split", "the sound under it stays clean, in Hz: a solid low end; 20 drives it all"],
        "saturationOutputDb" => ["Output", "the level after the saturation, up or down to 12 dB"],
        "bitcrush" => ["Bitcrush", "fewer bits and a lower sample rate: lo-fi grit"],
        "hardClip" => ["Hard clip", "up to +18 dB into a -3 dB ceiling: denser, same peaks"],
        "compMix" => ["Compressor mix", "100 %: plain compression; less blends the dry signal back in (parallel)"],
        "compThresholdDb" => ["Threshold", "the level, in dBFS, above which the compressor turns the track down"],
        "compRatio" => ["Ratio", "dB in for one dB out above the threshold: 4 turns 8 dB over into 2"],
        "compAttackMs" => ["Attack", "how fast it turns down, in ms: slower lets the hit's front through"],
        "compReleaseMs" => ["Release", "how fast it lets go, in ms"],
        "duckAmount" => {
            ["Duck", "how far the key track turns this one down: its volume (and its tails) follow the key"]
        }
        "duckReleaseMs" => ["Release", "how fast the volume comes back after the key, in ms"],
        "sidechainSource" => {
            ["Key", "the track this one listens to: its sound ducks the volume and keys the compressor"]
        }
        "filterType" => ["Filter type", "lowpass, highpass, bandpass, notch"],
        "filterSlope" => ["Filter slope", "how steeply it cuts, dB per octave"],
        "filterCutoff" => ["Cutoff", "where the filter cuts, in Hz"],
        "filterQ" => ["Resonance (Q)", "how much the cutoff rings"],
        "eqLowDb" => ["EQ low", "the lows, around 100 Hz and under, up or down to 12 dB"],
        "eqMidDb" => ["EQ mid", "the mids, around Mid Freq, up or down to 12 dB"],
        "eqMidHz" => ["EQ mid frequency", "the middle of the mid band, in Hz"],
        "eqHighDb" => ["EQ high", "the highs, around 8 kHz and over, up or down to 12 dB"],
        // Sound.
        "mono" => ["Mono", "one note at a time: a new one cuts the last"],
        "legato" => ["Legato", "each note lasts until the next one starts"],
        "chokeGroup" => ["Choke group", "a note cuts the sound of every track of its group (open hat by closed)"],
        // Loop.
        "stepsPerBeat" => ["Steps per beat", "the grid of the track: 4 is 16ths, 3 triplets"],
        "loopLength" => ["Loop length", "the track loops after this many steps"],
        "grooveAmount" => ["Groove amount", "how much of the groove plays: its delays, in beats, and its accents"],
        "groove" => ["Groove", "which steps of the beat play late or hard (Straight: none)"],
        // Generation, simple view and manual.
        "autoMode" => ["Evolve", "the track gets a new line, varied, as it plays"],
        "composeLock" => ["Lock", "nothing changes this track: no generation, Evolve or Perform"],
        "hitVariation" | "autoHitVariation" => ["Hit variation", "how much the hits change from loop to loop"],
        "noteVariation" | "autoNoteVariation" => ["Note variation", "how much the notes change from loop to loop"],
        "probability" => ["Probability", "the chance a note plays, in %"],
        // Groovy.
        "autoPitchChance" => ["Pitch chance", "a hit changes pitch"],
        "autoVelocityChance" => ["Velocity chance", "a hit gets louder or softer"],
        "autoSilenceChance" => ["Silence chance", "a hit is left out"],
        "autoFillChance" => ["Fill chance", "a hit is added between the others"],
        "autoGhostChance" => ["Ghost chance", "a soft ghost note is added"],
        "pitchRange" => ["Pitch range", "how far a pitch change goes, in semitones"],
        "pitchScaleLock" => ["Scale lock", "pitch changes stay in the scale"],
        // Engine.
        "autoRetriggerChance" => ["Retrigger chance", "a note gets repeats"],
        "autoEuclideanChance" => ["Euclidean chance", "a note gets evenly spread hits"],
        "autoNoteProbabilityChance" => ["Note probability chance", "a note gets a chance to play"],
        "autoNoteProbabilityRange" => ["Probability depth", "how low that chance can go"],
        "autoArpChance" => ["Arpeggio chance", "a note becomes an arpeggio"],
        "autoVariant" => ["Variant", "the kind of bass, chord or melody line"],
        "autoDensity" => ["Density", "how full the line plays; under 0, Form: the section of the song form decides"],
        // Compose.
        "composeHitsPerMeasure" => ["Measure hits", "how many hits a measure gets"],
        "composeComplexity" => ["Complexity", "hits moved toward the weak steps"],
        "composeSyncopation" => ["Syncopation", "hits off the beat"],
        "composeCoupling" => ["Coupling", "avoids (-) or follows (+) the style's partner part"],
        "composeVariation" => ["Drift", "hits moved from loop to loop in Evolve"],
        "composeStyleWeight" => ["Style weight", "the style's typical steps against the plain meter"],
        "composeSeed" => ["Seed", "the same seed writes the same line; 0: new each time"],
        // Note.
        "velocity" => ["Velocity", "how loud the note is; from 90 %: an accent"],
        "pitch" => ["Pitch", "the note's transposition, in semitones"],
        "cycle" => ["Cycle", "the note plays once every N loops"],
        "cycleOffset" => ["Offset", "on which loop of its cycle the note plays"],
        "retriggerCount" => ["Retriggers", "the note and its repeats, in hits"],
        "retriggerRate" => ["Rate", "the gap between repeats: 1-7 eighths of a step, 8 and up: steps"],
        "retriggerProbability" => ["Probability", "the chance of each repeat or arpeggio note"],
        "retriggerFade" => ["Fade", "how much quieter each repeat gets: 0 none, 100 % down towards silence"],
        "euclideanPulses" => ["Pulses", "hits spread evenly up to the next note (0: off)"],
        "euclideanRotation" => ["Rotation", "the spread hits shifted, in steps"],
        "arpScale" => ["Arpeggio scale", "the scale its notes come from"],
        "arpDirection" => ["Direction", "up, down, up and down, or random"],
        "arpOctaves" => ["Octaves", "how many octaves the arpeggio climbs through (1: its own range)"],
        "arpRange" => ["Range", "how many scale notes the arpeggio plays (0: off)"],
        "lengthSteps" => ["Length", "how long the note is held, in steps: a synth note, a MIDI note sent or exported"],
        "shiftSteps" => ["Shift", "the note off the grid, in % of a step: below 0 early, above late"],
        "filterLock" => [
            "Filter lock",
            concat!(
                "the filter cutoff while the note plays: 0 % is 20 Hz, 100 % is 20 kHz, by octaves; ",
                "its own bar, none clears it",
            ),
        ],
        "reverbLock" => ["Room lock", "the track's room mix while the note plays: a room if the track has none"],
        "delayLock" => ["Delay lock", "the track's delay mix while the note plays"],
        _ => return None,
    })
}

/// The tooltip of a stutter's button.
const fn stutter_help(stutter: Stutter) -> Help {
    match stutter {
        Stutter::Beat => ["Stutter 1", "held: the last beat again and again; a click: to the loop's start"],
        Stutter::Half => ["Stutter 1/2", "held: the last half beat again and again; a click: to the loop's start"],
        Stutter::Quarter => {
            ["Stutter 1/4", "held: the last quarter beat again and again; a click: to the loop's start"]
        }
        Stutter::Eighth => {
            ["Stutter 1/8", "held: the last eighth of a beat again and again; a click: to the loop's start"]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editors::{
        FX_DEFS, FX_KNOBS, GENERATION_COMPOSE, GENERATION_DENSITY, GENERATION_ENGINE, GENERATION_GROOVY,
        GENERATION_MANUAL, GenerationRow, KNOB_BAR, LOOP_PROPS, NOTE_GROUPS,
    };

    #[test]
    fn every_setting_of_the_editors_and_every_tab_has_a_tooltip() {
        let mut keys: Vec<&str> = KNOB_BAR.iter().map(|(p, _)| p.key).collect();
        keys.extend(
            FX_KNOBS.iter().chain(&GENERATION_MANUAL).chain(&GENERATION_COMPOSE).chain(&LOOP_PROPS).map(|p| p.key),
        );
        for row in &GENERATION_GROOVY {
            keys.push(match row {
                GenerationRow::Slider(p) => p.key,
                GenerationRow::Toggle(key, _) => key,
            });
        }
        keys.extend(GENERATION_ENGINE.iter().chain([&GENERATION_DENSITY]).map(|p| p.key));
        keys.extend(NOTE_GROUPS.iter().flat_map(|g| g.iter()).map(|row| row.key()));
        keys.extend([
            "mono",
            "legato",
            "autoMode",
            "autoVariant",
            "composeLock",
            "delayBeats",
            "filterSlope",
            "reverbType",
            "delayType",
            "sidechainSource",
            "chokeGroup",
        ]);
        for key in keys {
            assert!(help(Id::Fx(key)).is_some(), "{key}");
            assert!(help(Id::Row(key)).is_some(), "the label of {key}");
        }
        for fx in 0..FX_DEFS.len() as u8 {
            assert!(help(Id::FxPower(fx)).is_some(), "effect {fx}");
        }
        for command in [
            Command::PreviousPattern,
            Command::NextPattern,
            Command::NewPattern,
            Command::Quantize,
            Command::GenerateChords,
            Command::RandomSamples,
            Command::TrackEditor,
            Command::NoteEditor,
        ] {
            assert!(help(Id::Command(command)).is_some(), "{command:?}");
        }
        for (m, _) in crate::view::MACROS {
            assert!(help(Id::Macro(m)).is_some(), "{m:?}");
        }
        assert_eq!(help(Id::Fx("transpose")).map(|h| h[0]), Some("Transpose"));
    }

    #[test]
    fn a_tooltip_shows_the_key_of_the_menus_as_the_platform_writes_it() {
        let title = |id| tip(id).map(|[title, _]| title.into_owned());
        let record = menu::shown(menu::written(Command::Record)).into_owned();
        assert_eq!(title(Id::Command(Command::Record)), Some(format!("Record ({record})")));
        assert_eq!(title(Id::Command(Command::Perform(Trigger::Fill))).as_deref(), Some("Fill (Shift+F5)"));
        assert_eq!(title(Id::Stutter(Stutter::Half)).as_deref(), Some("Stutter 1/2 (Shift+F2)"));
        assert_eq!(title(Id::Command(Command::Perform(Trigger::Octave))).as_deref(), Some("Octave"));
        let kit = menu::shown("Ctrl+K, Ctrl+7").into_owned();
        assert_eq!(title(Id::View(ViewButton::Kit)), Some(format!("Kit editor ({kit})")));
        // No title writes a key of its own: the table gives them all.
        let views = [ViewButton::Grid, ViewButton::PianoRoll, ViewButton::Song, ViewButton::Synth, ViewButton::Mixer];
        let commands = [Command::Record, Command::NewPattern, Command::GenerateDrums, Command::TrackEditor];
        let ids = views.map(Id::View).into_iter().chain(commands.map(Id::Command)).chain([Id::Transport]);
        for id in ids {
            let [own, _] = help(id).unwrap();
            assert!(!own.contains('('), "{own}");
        }
    }

    /// One word per concept: Evolve (a track's new line every loop), Auto
    /// sample (its sound found by name), From name (a kit sample's instrument
    /// from its file name), Form (the density the section decides), Resume
    /// (the automation lanes played again). "Auto" alone names none of them.
    #[test]
    fn no_label_says_auto_for_two_things() {
        use crate::control::Format;
        use crate::track_state::TrackState;
        let title = |id| help(id).map(|[title, _]| title);
        assert_eq!(title(Id::Toggle("autoMode")), Some("Evolve"));
        assert_eq!(title(Id::AutoAll), Some("Evolve"));
        assert_eq!(TrackState::Auto.label(), "Evolve");
        assert_eq!(title(Id::AutoAssign), Some("Auto sample"));
        assert_eq!(title(Id::KitAutoInstrument(0)), Some("From name"));
        assert_eq!(Format::Density.text(-1.0), "Form");
        assert_eq!(SongButton::ResumeAutomation.label(), "RESUME");
        let mut labels: Vec<&str> = vec![TrackState::Manual.label(), TrackState::Locked.label()];
        labels.extend(SongButton::SONG.into_iter().chain(SongButton::arrange()).map(SongButton::label));
        labels.extend(SongButton::SONG.into_iter().chain(SongButton::arrange()).map(|b| song_button_help(b)[0]));
        for tab in [GenerationTab::Groovy, GenerationTab::Engine, GenerationTab::Compose] {
            labels.extend(title(Id::GenerationTab(tab)));
        }
        labels.extend(
            [Id::Toggle("autoMode"), Id::AutoAll, Id::AutoAssign, Id::KitAutoInstrument(0)]
                .map(title)
                .into_iter()
                .flatten(),
        );
        for label in labels {
            let words = label.to_lowercase().replace("auto sample", "");
            assert!(!words.split(|c: char| !c.is_alphanumeric()).any(|w| w == "auto"), "{label}");
        }
    }
}

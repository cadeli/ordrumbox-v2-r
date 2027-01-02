//! The tool catalog of `tools/list`: each tool's name, description and
//! input schema, the track, note, synth, master and returns settings filled in
//! from their tables, and the generation tools marked as such.

// audit: allow(duplicates): the tool schemas repeat their parameter shapes.

use ordrumbox_core::json::{self, Object, Value};
use ordrumbox_core::{Groove, Note, Track};
use ordrumbox_dsp::ReturnSettings;
use ordrumbox_engine::synth_model;
use ordrumbox_engine::synth_preset::tags::Facet;
use ordrumbox_logic::tools::object;
use ordrumbox_system::mcp::Offer;

use crate::editors::track_select_options;

/// What the MCP server offers its clients.
pub const OFFER: Offer = Offer { instructions: INSTRUCTIONS, tools };

/// What the client is told about the server at `initialize`.
const INSTRUCTIONS: &str = "Controls the orDrumbox window running on this computer: every edit is \
shown at once and saved. An edit of the library (patterns, songs, synth presets) is one step of \
Edit > Undo; so is a change of the master or the returns; the kit tools are not undone, and normalizeKit and \
replaceKitSample write audio files: ask the user first. Patterns are named by \
their name (any case) and hold tracks named by their instrument (KICK, SNARE, CHH...: \
listAllInstrumentsNames); a note's place is an absolute step, beat * stepsPerBeat + step. \
Write patterns yourself, note by note (addNotesToPattern, updateTrack). orDrumbox's automatic \
generation (generatePattern, regeneratePattern, regenerateTrack, randomizeTrack, toggleGeneration, \
togglePatternAuto, togglePatternPerform, setPatternMacro, and a track's autoMode) is only for when the user explicitly \
asks for it, in words such as \"generate\", \"auto mode\" or \"random\": a request for a style, a \
groove or a song is not such a request.";

/// The tools of orDrumbox's automatic generation, which a client calls
/// only when the user asks for generation ([`GENERATION_RULE`]).
const GENERATION_TOOLS: [&str; 8] = [
    "generatePattern",
    "regeneratePattern",
    "regenerateTrack",
    "randomizeTrack",
    "toggleGeneration",
    "togglePatternAuto",
    "togglePatternPerform",
    "setPatternMacro",
];
/// The description of a track's LFO, an object.
const LFO_SHAPE: &str = "An LFO: {\"type\": sine, triangle, sawtooth, square or random, \"sync\": the length of one \
    cycle, 16/1, 8/1, 4/1, 2/1 or 1/1 (measures), 1/2, 1/4, 1/8 or 1/16 (note values), \"min\", \"max\": the ends of \
    its swing, \"phase\": 0-1}; null turns it off.";
/// What the description of each generation tool, and of a track's
/// `autoMode`, starts with.
pub const GENERATION_RULE: &str = "Automatic generation: call only when the user explicitly asks for generation, \
auto mode or random notes, never to fulfil a request for a style, a groove or a song (write the notes instead).";

/// Track settings a tool may not set: the track is named by `trackName`.
const NOT_EDITED: [&str; 1] = ["name"];
/// Note fields that are not settings: `step` gives the place.
const NOTE_PLACE: [&str; 2] = ["beat", "step"];

/// The tools, without the track and note settings (filled in by [`tools`]).
const TOOLS: &str = r#"[
  {"name": "listPatterns", "description": "The session tempo, the patterns of the library, in order, and the one shown.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "loadPattern", "description": "A pattern with its tracks (every setting) and notes (fields away from their default, and their absolute step).",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string", "minLength": 1}}, "required": ["patternName"]}},
  {"name": "createNewPattern", "description": "Adds an empty pattern (4 beats, no track) at the end of the library; addNotesToPattern or updateTrack add its tracks.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string", "minLength": 1}}, "required": ["patternName"]}},
  {"name": "selectPattern", "description": "Shows a pattern in the window (by name or index). While a pattern plays, the one shown plays next, once the loop playing ends: the answer then names in \"after\" the pattern still heard. With neither, tells which one is shown.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "index": {"type": "integer", "minimum": 0}}}},
  {"name": "addNotesToPattern", "description": "Adds notes, or changes the note already at their step. A track missing from the pattern is added; a pattern too short grows to the next multiple of 4 beats (64 at most), and a track that looped over its whole length keeps doing so.",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string"},
     "notes": {"type": "array", "items": {"type": "object", "properties": {
       "trackName": {"type": "string", "description": "Instrument name (KICK, SNARE...)"},
       "step": {"type": "integer", "minimum": 0, "description": "Absolute step, 0-based: beat * stepsPerBeat + step in the beat"}},
       "required": ["trackName", "step"]}}},
     "required": ["patternName", "notes"]}},
  {"name": "deleteNotes", "description": "Deletes every note at the given steps of the given tracks.",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string"},
     "notes": {"type": "array", "items": {"type": "object", "properties": {
       "trackName": {"type": "string", "description": "Instrument name (KICK, SNARE...)"},
       "step": {"type": "integer", "minimum": 0, "description": "Absolute step, 0-based: beat * stepsPerBeat + step in the beat"}},
       "required": ["trackName", "step"]}}},
     "required": ["patternName", "notes"]}},
  {"name": "removeTrack", "description": "Removes a track and its notes from a pattern; the last track stays.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "trackName": {"type": "string"}}, "required": ["patternName", "trackName"]}},
  {"name": "copyTrack", "description": "Copies a track (settings and notes) to the end of a pattern, the same one or another.",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string"},
     "trackName": {"type": "string"},
     "toPatternName": {"type": "string", "description": "Destination pattern (default: patternName)"},
     "newName": {"type": "string", "description": "Name of the copy (default: the track's; required when the destination has a track of that name)"}},
     "required": ["patternName", "trackName"]}},
  {"name": "updateTrack", "description": "Changes the settings of a track (added when the pattern has none of that name) and, with noteUpdates, of all its notes. Numbers outside a setting's range are brought inside it. An effect that is off goes on with its type (delayMix, reverbMix or saturationMix at 0.5, a filter's cutoff at 1000 Hz), and a groove gets an amount, unless updates gives that amount too. The answer gives the values used, those settings included.",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string"},
     "trackName": {"type": "string"},
     "updates": {"type": "object", "properties": {}, "additionalProperties": false},
     "noteUpdates": {"type": "object", "properties": {}, "additionalProperties": false}},
     "required": ["patternName", "trackName", "updates"]}},
  {"name": "setBpm", "description": "The session tempo every pattern plays at, whole, 20 to 300 (a song plays at its own: updateSong).",
   "inputSchema": {"type": "object", "properties": {"bpm": {"type": "number", "minimum": 20, "maximum": 300}}, "required": ["bpm"]}},
  {"name": "setPatternBeatCount", "description": "The length of a pattern in beats; every track follows.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "beatCount": {"type": "integer", "minimum": 1, "maximum": 64}}, "required": ["patternName", "beatCount"]}},
  {"name": "setPatternTags", "description": "The tags of a pattern, kept in lower case without repeats: its style first (it groups the pattern in the PATTERN list and teaches the styles), then features (bass, chords, lead, pad, synth, organ, strings, brass, piano, clavinet, arpeggio, polyrhythm, polymeter), which teach no style.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "tags": {"type": "array", "items": {"type": "string"}}}, "required": ["patternName", "tags"]}},
  {"name": "setPatternDescription", "description": "The description of a pattern.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "description": {"type": "string"}}, "required": ["patternName", "description"]}},
  {"name": "setPatternGroove", "description": "The groove of a pattern (which steps of each beat play late or hard) and its amount, either or both: every track without a groove of its own plays it (updateTrack {groove: null} puts a track back on it). A groove picked where none played is heard at once (amount 0.5).",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "groove": {"type": "string"}, "amount": {"type": "number", "minimum": 0, "maximum": 1, "description": "The delay, in beats, of the groove's latest step"}}, "required": ["patternName"]}},
  {"name": "renamePattern", "description": "Renames a pattern; its id, which songs refer to, stays.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "newName": {"type": "string", "minLength": 1}}, "required": ["patternName", "newName"]}},
  {"name": "duplicatePattern", "description": "Adds a copy of a pattern at the end of the library, named newName (default: \"<name> copy\").",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "newName": {"type": "string"}}, "required": ["patternName"]}},
  {"name": "removePattern", "description": "Removes a pattern and its clips in every song; the last pattern stays.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}}, "required": ["patternName"]}},
  {"name": "savePatternToJson", "description": "Exports a pattern as JSON to the exports folder of the user data folder (as File > Export pattern). Refused when that file exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {"overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"}, "patternName": {"type": "string"}}, "required": ["patternName"]}},
  {"name": "exportPatternWav", "description": "Renders a pattern, loopCount times (default 1), to a WAV file in the exports folder of the user data folder (as File > Export pattern as WAV). Refused when that file exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {"overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"}, "patternName": {"type": "string"}, "loopCount": {"type": "integer", "minimum": 1, "maximum": 64, "description": "How many loops of the pattern the file holds"}}, "required": ["patternName"]}},
  {"name": "exportPatternStems", "description": "Renders each track of a pattern to a WAV file of its own, in a folder of the exports folder of the user data folder (as File > Export pattern stems). Tracks are taken before the master bus; silent ones are left out. Refused when that folder exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {"overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"}, "patternName": {"type": "string"}}, "required": ["patternName"]}},
  {"name": "exportPatternMidi", "description": "Exports a pattern, loopCount times (default 1), as a MIDI file to the exports folder of the user data folder (as File > Export pattern as MIDI). Refused when that file exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {"overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"}, "patternName": {"type": "string"}, "loopCount": {"type": "integer", "minimum": 1, "maximum": 64, "description": "How many loops of the pattern the file holds"}}, "required": ["patternName"]}},
  {"name": "importMidi", "description": "New patterns from a MIDI file (as File > Import MIDI file); the last one is shown.",
   "inputSchema": {"type": "object", "properties": {"filePath": {"type": "string", "minLength": 1, "description": "Absolute path of a .mid file"}}, "required": ["filePath"]}},
  {"name": "listStyles", "description": "The styles of styles.json and those learned from the library's tags: meter, tempo range, swing, tracks.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "listScales", "description": "The scales: name and degrees (semitones from the root), as a note's arp or pitch can use them.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "listSynthPresets", "description": "The synth presets a track plays with updateTrack {useSynth: true, synthPreset: <key>}, each with its instrument (an instrument name: BASS, SYNTHLEAD, KICK...) and its style (dub, chiptune...), empty when it has none.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "listAllInstrumentsNames", "description": "The instruments a track can be named after, with whether each is a drum and the pan (-1 to 1) a new track of that name starts at.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "listKitSamples", "description": "The kits and their samples (instrument key and path), and the kit in use.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "selectKit", "description": "Plays the library with a kit (by name, any case), kept with the library and its projects: every track's sound is assigned again. One undo step.",
   "inputSchema": {"type": "object", "properties": {"kit": {"type": "string", "minLength": 1}}, "required": ["kit"]}},
  {"name": "getSynthPreset", "description": "Every setting of a synth preset, by group (vco1, filter, envelope...).",
   "inputSchema": {"type": "object", "properties": {"preset": {"type": "string", "minLength": 1}}, "required": ["preset"]}},
  {"name": "createSynthPreset", "description": "A new synth preset: the default one (a sine) or a copy of another, then settings by path (\"filter.freq\"), and its tags \"instrument\" (an instrument name) and \"style\", which group it in the preset menus. One undo step.",
   "inputSchema": {"type": "object", "properties": {
     "preset": {"type": "string", "minLength": 1, "description": "Key of the new preset"},
     "from": {"type": "string", "description": "Preset to copy (default: the default preset)"},
     "settings": {"type": "object", "properties": {}, "additionalProperties": false}},
     "required": ["preset"]}},
  {"name": "updateSynthPreset", "description": "Changes settings of a synth preset by path (\"filter.freq\", \"vco2.wave\"); every track playing it hears it. A group off is switched on when one of its controls is set, as in the synth editor. The modulation matrix is eleven lines, \"matrix.source1\" (off, lfo1, lfo2, env, modEnv, velocity, key, random), \"matrix.target1\" (a synth setting, or filter.open, pitch, fm.boost, shape) and \"matrix.amount1\" (-1 to 1); it is where an LFO or the modulation envelope is aimed (their groups set only their shape and rate). The filter envelope has its own ADSR (\"filterEnv.attack\" ... \"filterEnv.release\"; unset, it follows the envelope's attack and decay) and \"filterEnv.invert\" closes the filter instead; \"filterEnv.curve\" (linear, octaves) moves the cutoff in hertz or in octaves; an oscillator's \"vco1.wave\" is sine, triangle, sawtooth, square, random, fold, warp, skew or a wavetable (vowel, organ, resonant, metal, digital, hardsync, and crash, cowbell, tom, hitom, ride, made from recorded kit samples) (an LFO's, the first five), and its \"vco1.width\" (0.02 to 0.98) is a square's pulse, how far fold folds, how far warp bends the sine, the share of its cycle skew rises, where a wavetable reads (0.02 its first cycle, 0.98 its last), and nothing for sine, triangle, sawtooth and random; \"phase.vco1\" (0 to 1, also vco2 and vco3) is where an oscillator's cycle starts: a sawtooth and a square at one pitch and one phase cancel out, half a cycle apart they add up; \"vco1.subWave\" (sine, triangle, square) is the sub-oscillator's wave, \"sub.octave\" (-2, -1, 0) its octave from oscillator 1, and \"sub.direct\" (true) sends it past the filters and the drive, for a low end they leave whole; \"noise.direct\" (true) sends the noise past them too, for an attack that stays bright over a closed filter; \"filter.warm\" (true) saturates the resonance of the first filter, which then rings on soft sounds, is held on loud ones and sounds by itself from a Q of about 20, for acid and analog basses and leads; \"envelope.hold\" (seconds, 0 to 0.1) keeps the note at its peak before the decay, for more punch; \"filter2\" is a second filter, after the first or (\"filter2.routing\": serial, parallel) beside it, the two mixed by \"filter2.balance\" (0 the first alone, 0.5 both, 1 the second alone); \"lfo.delay\" fades an LFO in and \"lfo.retrigger\" restarts it with each note; \"voice.mode\" (poly, mono, legato) with \"voice.glide\" (seconds) slides from one note to the next, \"voice.accent\" makes the velocity open the filter envelope and raise the level, and \"phase.restart\" (true) starts the oscillators' cycles again with each mono note, so that every note sounds the same. Its tags are \"instrument\" (an instrument name: BASS, SYNTHLEAD...) and \"style\" (dub, chiptune...). One undo step.",
   "inputSchema": {"type": "object", "properties": {
     "preset": {"type": "string", "minLength": 1},
     "settings": {"type": "object", "properties": {}, "additionalProperties": false}},
     "required": ["preset", "settings"]}},
  {"name": "removeSynthPreset", "description": "Removes a synth preset; the last one stays. One undo step.",
   "inputSchema": {"type": "object", "properties": {"preset": {"type": "string", "minLength": 1}}, "required": ["preset"]}},
  {"name": "analyzeSamples", "description": "Length, peak and RMS levels and pitch of samples, by their path in listKitSamples.",
   "inputSchema": {"type": "object", "properties": {"samples": {"type": "array", "items": {"type": "string"}}}, "required": ["samples"]}},
  {"name": "listSongs", "description": "The songs with their clips, and the one selected. Measures are 0-based.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "createSong", "description": "Adds a song, selects it and fills it with clips. A clip lasts as long as its pattern unless measureCount says otherwise.",
   "inputSchema": {"type": "object", "properties": {
     "name": {"type": "string", "minLength": 1},
     "description": {"type": "string"},
     "bpm": {"type": "number", "minimum": 20, "maximum": 300, "description": "Tempo of the whole song"},
     "loopMeasures": {"type": "number", "minimum": 0, "maximum": 10000, "description": "Loop length in measures (0: up to the end of the last clip)"},
     "clips": {"type": "array", "items": {"type": "object", "properties": {
       "patternName": {"type": "string", "description": "Pattern name or id"},
       "startMeasure": {"type": "integer", "minimum": 0, "maximum": 9999},
       "measureCount": {"type": "number", "exclusiveMinimum": 0, "maximum": 10000}},
       "required": ["patternName"]}}},
     "required": ["name"]}},
  {"name": "addPatternToSong", "description": "Places a pattern in a song at a measure. Clips may overlap; a pattern may be placed several times.",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string", "description": "Pattern name or id"},
     "startMeasure": {"type": "integer", "minimum": 0, "maximum": 9999, "description": "0-based measure (default 0)"},
     "measureCount": {"type": "number", "exclusiveMinimum": 0, "maximum": 10000, "description": "Clip length (default: the pattern's)"},
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}},
     "required": ["patternName"]}},
  {"name": "removePatternFromSong", "description": "Removes from a song every clip starting at startMeasure, every clip of patternName, or both.",
   "inputSchema": {"type": "object", "properties": {
     "startMeasure": {"type": "integer", "minimum": 0, "maximum": 9999},
     "patternName": {"type": "string", "description": "Pattern name or id"},
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}}}},
  {"name": "updateSong", "description": "Changes the tempo, description or loop length of a song; what is not given stays.",
   "inputSchema": {"type": "object", "properties": {
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"},
     "description": {"type": "string"},
     "bpm": {"type": "number", "minimum": 20, "maximum": 300, "description": "Tempo of the whole song"},
     "loopMeasures": {"type": "number", "minimum": 0, "maximum": 10000, "description": "Loop length in measures (0: up to the end of the last clip)"}}}},
  {"name": "removeSong", "description": "Removes a song and its clips (its patterns stay).",
   "inputSchema": {"type": "object", "properties": {
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}}}},
  {"name": "renameSong", "description": "Renames a song; its id stays.",
   "inputSchema": {"type": "object", "properties": {
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"},
     "newName": {"type": "string", "minLength": 1}},
     "required": ["newName"]}},
  {"name": "moveClip", "description": "Moves the clip starting at startMeasure to start at toMeasure.",
   "inputSchema": {"type": "object", "properties": {
     "startMeasure": {"type": "integer", "minimum": 0, "maximum": 9999},
     "toMeasure": {"type": "integer", "minimum": 0, "maximum": 9999},
     "patternName": {"type": "string", "description": "Pattern name or id, when several clips start at startMeasure"},
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}},
     "required": ["startMeasure", "toMeasure"]}},
  {"name": "exportSongWav", "description": "Renders a song whole to a WAV file in the exports folder of the user data folder (as File > Export song as WAV). Refused when that file exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {
     "overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"},
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}}}},
  {"name": "exportSongMidi", "description": "Exports a song whole, once from its start to its end, as a MIDI file to the exports folder of the user data folder (as File > Export song as MIDI): a track per instrument name, the clips' energy and the mute, solo, transpose and probability lanes followed; the lanes of the sound are not. Refused when that file exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {
     "overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"},
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}}}},
  {"name": "exportSongStems", "description": "Renders each track of a song whole to a WAV file of its own, in a folder of the exports folder of the user data folder (as File > Export song stems). Tracks are taken before the master bus; silent ones are left out. Refused when that folder exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {
     "overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"},
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}}}},
  {"name": "getMaster", "description": "The master bus settings: volume, pre-gain and compressor (multiband from 0, one gain for the whole mix, to 1, lows, mids and highs each on their own), low cut, presence (a lift of the mids and highs), tape saturation, the limiter's ceiling, and a switch for each stage (compBypass true leaves the compressor out; the others, lowcutOn to limiterOn, are true when the stage plays).",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "setMaster", "description": "Changes master bus settings; what is not given stays. Saved with the settings; one undo step.",
   "inputSchema": {"type": "object", "properties": {
     "settings": {"type": "object", "properties": {}, "additionalProperties": false}},
     "required": ["settings"]}},
  {"name": "getReturns", "description": "The shared returns every track sends to (a track's echoSend and reverbSend, after its volume and pan): the tape echo (time in beats, feedback, tone, wow, share sent on to the reverb, level) and the spring reverb (room, damping, spring, level). A send closed lets the echo play on: a dub throw.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "setReturns", "description": "Changes settings of the shared echo and reverb returns; what is not given stays. Saved with the settings; one undo step.",
   "inputSchema": {"type": "object", "properties": {
     "settings": {"type": "object", "properties": {}, "additionalProperties": false}},
     "required": ["settings"]}},
  {"name": "play", "description": "Plays the pattern shown, or with song true the selected song from its start.",
   "inputSchema": {"type": "object", "properties": {"song": {"type": "boolean"}}}},
  {"name": "stop", "description": "Stops playing.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "undo", "description": "Undoes the last edit, made in the window or by a tool.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "redo", "description": "Redoes the last edit undone.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "renameTrack", "description": "Renames a track (an instrument name: KICK, SNARE...); its sound follows the name when it is auto-assigned.",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string"}, "trackName": {"type": "string"}, "newName": {"type": "string", "minLength": 1}},
     "required": ["patternName", "trackName", "newName"]}},
  {"name": "compactPattern", "description": "Shortens every track of a pattern to its shortest loop, when its notes repeat one (as Pattern > Compact tracks).",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}}, "required": ["patternName"]}},
  {"name": "generatePattern", "description": "Adds a pattern made in a style (listStyles; default: a drawn one): its tracks, meter and lines, the session tempo drawn in the style's range (as Pattern > New pattern in the style).",
   "inputSchema": {"type": "object", "properties": {"style": {"type": "string"}}}},
  {"name": "regeneratePattern", "description": "Makes a pattern again in a style (default: its own, else a drawn one); locked tracks (composeLock) stay as they are.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "style": {"type": "string"}}, "required": ["patternName"]}},
  {"name": "toggleGeneration", "description": "Drums, bass or chords of a pattern generated, their tracks in auto mode (a new line every loop), or that auto mode off (in the song mode, on or off for the same tracks of the song's other patterns too); the answer tells which. A locked track (composeLock) stays as it is; refused when the whole part is locked.",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string"},
     "part": {"type": "string", "enum": ["drums", "bass", "chords"]},
     "style": {"type": "string", "description": "For drums: the style (default: the pattern's)"}},
     "required": ["patternName", "part"]}},
  {"name": "togglePatternAuto", "description": "Every unlocked track of a pattern in auto mode (a new line every loop: Evolve, the EVOLVE LED in the window), or all out of it, with the same tracks of the song's other patterns in the song mode; the answer tells which.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}}, "required": ["patternName"]}},
  {"name": "togglePatternPerform", "description": "A pattern in Perform mode (as it plays, fills, drops, filter sweeps, echoes, mutes and notes reworked for a loop (swapped, an octave up, doubled, shuffled, ghost notes, half time, reversed, a beat repeated) drawn loop after loop through the song form, its notes left as written; its variation macro sets how often), or out of it; the answer tells which.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}}, "required": ["patternName"]}},
  {"name": "setPatternMacro", "description": "A generation macro of a pattern (0 to 100, 50 changes nothing); its lines are made again from its seed.",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string"},
     "macro": {"type": "string", "enum": ["energy", "complexity", "variation"]},
     "value": {"type": "number", "minimum": 0, "maximum": 100}},
     "required": ["patternName", "macro", "value"]}},
  {"name": "regenerateTrack", "description": "A new line on a track, in the pattern's style; a locked track (composeLock) is refused, and so is a drum track the style has no part for.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "trackName": {"type": "string"}}, "required": ["patternName", "trackName"]}},
  {"name": "randomizeTrack", "description": "Random notes on a track, in place of its notes.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "trackName": {"type": "string"}}, "required": ["patternName", "trackName"]}},
  {"name": "assignSounds", "description": "The sound of every track of a pattern: kit (the kit's sample for its name), synth (the synth preset matching its name, else a random one) or random (a random sample of any kit).",
   "inputSchema": {"type": "object", "properties": {
     "patternName": {"type": "string"}, "sounds": {"type": "string", "enum": ["kit", "synth", "random"]}},
     "required": ["patternName", "sounds"]}},
  {"name": "auditionTrack", "description": "Plays a track's sound once, as Q-P in the window.",
   "inputSchema": {"type": "object", "properties": {"patternName": {"type": "string"}, "trackName": {"type": "string"}}, "required": ["patternName", "trackName"]}},
  {"name": "getPlaybackState", "description": "Whether the app plays, what (a pattern or a song) and where: the loop of a pattern and its beat (and in \"next\" the pattern that plays once this loop ends, when another was selected), the measure of a song.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "selectSong", "description": "Selects a song (by name or index): the one play song plays and the song tools edit by default. A song playing switches to it.",
   "inputSchema": {"type": "object", "properties": {
     "song": {"type": ["string", "integer"], "description": "Song name or index"}},
     "required": ["song"]}},
  {"name": "repeatClip", "description": "Repeats the clip starting at startMeasure right after itself, as long, at the first whole measure after its end.",
   "inputSchema": {"type": "object", "properties": {
     "startMeasure": {"type": "integer", "minimum": 0, "maximum": 9999},
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}},
     "required": ["startMeasure"]}},
  {"name": "setProjectInfo", "description": "The name and description of the project: the library as saveProject writes it. One undo step.",
   "inputSchema": {"type": "object", "properties": {"name": {"type": "string", "minLength": 1}, "description": {"type": "string"}}}},
  {"name": "saveProject", "description": "Saves the project (patterns, songs) to the songs folder of the user data folder as <name>.odbox (as File > Save project). Refused when that file exists and the project was neither opened from it nor saved to it since orDrumbox started.",
   "inputSchema": {"type": "object", "properties": {
     "overwrite": {"type": "boolean", "description": "Replace that file all the same: only when the user agrees (default: false)"}}}},
  {"name": "exportSong", "description": "Exports one song alone, with the patterns it plays and the synth presets they play, as <song name>.odbox to the exports folder of the user data folder (as File > Export selected song). openProject opens it as a project of that song. Refused when that file exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {
     "overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"},
     "song": {"type": ["string", "integer"], "description": "Song name or index (default: the selected one)"}}}},
  {"name": "importSong", "description": "Adds the song of a song file (exportSong, File > Export selected song) to the project, with the patterns it plays and its synth presets, and selects it: one undo step. The project keeps all it has; a pattern or song whose name is taken gets a numbered one. openProject instead opens the file in the place of the project.",
   "inputSchema": {"type": "object", "properties": {"filePath": {"type": "string"}}, "required": ["filePath"]}},
  {"name": "listSavedProjects", "description": "The projects saved in the songs folder, by name.",
   "inputSchema": {"type": "object", "properties": {}}},
  {"name": "openProject", "description": "Puts a project file in the place of the library, one undo step: a saved project by name (listSavedProjects), or an .odbox file by path.",
   "inputSchema": {"type": "object", "properties": {"name": {"type": "string"}, "filePath": {"type": "string"}}}},
  {"name": "normalizeKit", "description": "Brings every sample of a kit to a -3 dB peak, the level of the kits, on disk. Not an undo step.",
   "inputSchema": {"type": "object", "properties": {"kit": {"type": "string", "description": "Kit name (default: the kit in use)"}}}},
  {"name": "addSampleToKit", "description": "Adds a WAV file to a kit, its instrument guessed from its file name. Not an undo step.",
   "inputSchema": {"type": "object", "properties": {
     "filePath": {"type": "string"}, "kit": {"type": "string", "description": "Kit name (default: the kit in use)"}},
     "required": ["filePath"]}},
  {"name": "replaceKitSample", "description": "New audio, from a WAV file, for a sample of a kit (by its path in listKitSamples). Not an undo step.",
   "inputSchema": {"type": "object", "properties": {
     "samplePath": {"type": "string"}, "filePath": {"type": "string"},
     "kit": {"type": "string", "description": "Kit name (default: the kit in use)"}},
     "required": ["samplePath", "filePath"]}},
  {"name": "importKitFolder", "description": "The WAV files of a folder as a kit named after it, replacing a kit of that name. Not an undo step.",
   "inputSchema": {"type": "object", "properties": {"folderPath": {"type": "string"}}, "required": ["folderPath"]}},
  {"name": "loadKitMapping", "description": "A kit mapping file (JSON, as exportKitMapping writes), replacing the kit of its name. Not an undo step.",
   "inputSchema": {"type": "object", "properties": {"filePath": {"type": "string"}}, "required": ["filePath"]}},
  {"name": "exportKitMapping", "description": "Exports a kit's mapping (no audio) as JSON to the exports folder of the user data folder. Refused when that file exists, unless overwrite is true.",
   "inputSchema": {"type": "object", "properties": {"overwrite": {"type": "boolean", "description": "Replace what a former export left there: only when the user agrees (default: false)"}, "kit": {"type": "string", "description": "Kit name (default: the kit in use)"}}}}
]"#;

/// The schema of a setting whose default is `default`: its type, its range,
/// its choices.
fn setting_schema(key: &str, default: &Value, range: Option<(f64, f64)>) -> Value {
    let types = |names: &[&str]| Value::Array(names.iter().map(|n| Value::from(*n)).collect());
    let mut schema = Object::new();
    match default {
        Value::Bool(_) => _ = schema.insert("type", Value::from("boolean")),
        Value::Number(_) => {
            schema.insert("type", Value::from("number"));
            if let Some((min, max)) = range {
                schema.insert("minimum", Value::from(min));
                schema.insert("maximum", Value::from(max));
            }
        }
        Value::String(_) => {
            schema.insert("type", Value::from("string"));
            let (choices, _) = track_select_options(key);
            if !choices.is_empty() {
                schema.insert("enum", Value::Array(choices.into_iter().map(Value::from).collect()));
            }
        }
        // Unset by default, a number when set: the compose settings, the variation amounts.
        _ if range.is_some() => {
            schema.insert("type", types(&["number", "null"]));
            if let Some((min, max)) = range {
                schema.insert("minimum", Value::from(min));
                schema.insert("maximum", Value::from(max));
            }
        }
        // Unset by default: an LFO (`{type, sync, min, max, phase}`), a synth
        // preset key, an arpeggio (intervals, "0,4,7", a direction, octaves 1-4); null unsets.
        _ if key.ends_with("Lfo") => {
            schema.insert("type", types(&["object", "null"]));
            schema.insert("description", Value::from(LFO_SHAPE));
        }
        _ if key == "arp" => _ = schema.insert("type", types(&["string", "array", "object", "null"])),
        _ => _ = schema.insert("type", types(&["string", "null"])),
    }
    Value::Object(schema)
}

/// The track settings a tool may set, as schema properties.
fn track_properties() -> Value {
    let defaults = Track::default();
    let keys = Track::KEYS.iter().filter(|k| Track::is_setting(k) && !NOT_EDITED.contains(k));
    let entries = keys.map(|&key| {
        let default = defaults.field(key).unwrap_or_default();
        let mut schema = setting_schema(key, &default, Track::value_range(key));
        if key == "autoMode"
            && let Some(schema) = schema.as_object_mut()
        {
            schema.insert("description", Value::from(format!("{GENERATION_RULE} A new line every loop.")));
        }
        (key, schema)
    });
    object(entries)
}

/// Start the description of tool `tool` with [`GENERATION_RULE`].
fn mark_generation(tool: &mut Value) {
    let Some(tool) = tool.as_object_mut() else { return };
    let description = tool.get("description").and_then(Value::as_str).unwrap_or_default();
    let marked = format!("{GENERATION_RULE} {description}");
    tool.insert("description", Value::from(marked));
}

/// The note fields a tool may set, as schema properties.
fn note_properties() -> Value {
    let defaults = Note::default();
    let keys = Note::KEYS.iter().filter(|k| !NOTE_PLACE.contains(k));
    object(keys.map(|&key| {
        let default = defaults.field(key).unwrap_or_default();
        (key, setting_schema(key, &default, Note::value_range(key)))
    }))
}

/// The master bus settings a tool may set, with the ranges of their knobs,
/// and the switches of its stages.
fn master_properties() -> Value {
    let numbers = crate::output::params().map(|param| {
        let schema = object([
            ("type", Value::from("number")),
            ("minimum", Value::from(param.spec.min)),
            ("maximum", Value::from(param.spec.max)),
        ]);
        (param.key, schema)
    });
    let switches = crate::output::STAGES.iter().map(|stage| {
        let [name, what] = stage.help;
        let plays = if stage.switch == crate::master::COMP_BYPASS { "true leaves it out" } else { "true plays it" };
        let description = format!("{name} ({plays}): {what}");
        (stage.switch, object([("type", Value::from("boolean")), ("description", Value::from(description))]))
    });
    object(numbers.chain(switches))
}

/// The returns' settings, with their ranges.
fn returns_properties() -> Value {
    let section = &crate::returns::SECTION;
    object(crate::returns::KEYS.iter().map(|&key| {
        let schema = object([
            ("type", Value::from("number")),
            ("minimum", Value::from(section.get(&ReturnSettings::MIN, key))),
            ("maximum", Value::from(section.get(&ReturnSettings::MAX, key))),
        ]);
        (key, schema)
    }))
}

/// The synth preset settings a tool may set, by path: the knobs with their
/// ranges, the lists with their values, the bypass
/// flags, the switches and the tags.
fn synth_properties() -> Value {
    let knobs = synth_model::metas().map(|meta| {
        let kind = if meta.step >= 1.0 { "integer" } else { "number" };
        let schema = object([
            ("type", Value::from(kind)),
            ("minimum", Value::from(meta.min)),
            ("maximum", Value::from(meta.max)),
        ]);
        (meta.path, schema)
    });
    let lists = synth_model::CHOICE_PATHS.iter().map(|&path| {
        let values = synth_model::choices(path).into_iter().flatten();
        let values = values.map(|value| synth_model::choice_value(path, value)).collect();
        (path, object([("enum", Value::Array(values))]))
    });
    let flags = ordrumbox_engine::synth_preset::BYPASS_FLAGS.iter().map(|(_, flag)| *flag).chain(synth_model::SWITCHES);
    let flags = flags.map(|flag| (flag, object([("type", Value::from("boolean"))])));
    let tags = Facet::ALL.map(|facet| (facet.key(), object([("type", Value::from("string"))])));
    object(knobs.chain(lists).chain(flags).chain(tags))
}

/// The pattern groove a tool sets: one of the presets, by name.
fn groove_properties() -> Value {
    let names = Groove::preset_names().map(Value::from).collect();
    object([("groove", object([("type", Value::from("string")), ("enum", Value::Array(names))]))])
}

/// Merge `properties` into the object at `path` of `value`.
#[expect(clippy::expect_used, reason = "paths of the tool list of this file, which a test builds")]
fn add_properties(value: &mut Value, path: &[&str], properties: &Value) {
    let mut at = value;
    for key in path {
        at = at.as_object_mut().and_then(|o| o.get_mut(key)).expect("the tool list has the path of its settings");
    }
    let target = at.as_object_mut().expect("the settings of a tool are an object");
    let source = properties.as_object().expect("the settings added are an object");
    for (key, value) in source.iter() {
        target.insert(key, value.clone());
    }
}

/// The tool list of `tools/list`.
#[expect(clippy::expect_used, reason = "a constant of this file, parsed by a test")]
pub fn tools() -> Value {
    let mut tools = json::parse(TOOLS).expect("the tool list parses");
    let (track, note) = (track_properties(), note_properties());
    for tool in tools.as_array_mut().into_iter().flatten() {
        let name = tool.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
        let schema = ["inputSchema", "properties"];
        match name.as_str() {
            "updateTrack" => {
                add_properties(tool, &[schema[0], schema[1], "updates", "properties"], &track);
                add_properties(tool, &[schema[0], schema[1], "noteUpdates", "properties"], &note);
            }
            "addNotesToPattern" => add_properties(tool, &[schema[0], schema[1], "notes", "items", "properties"], &note),
            "createSynthPreset" | "updateSynthPreset" => {
                add_properties(tool, &[schema[0], schema[1], "settings", "properties"], &synth_properties());
            }
            "setMaster" => {
                add_properties(tool, &[schema[0], schema[1], "settings", "properties"], &master_properties())
            }
            "setReturns" => {
                add_properties(tool, &[schema[0], schema[1], "settings", "properties"], &returns_properties())
            }
            "setPatternGroove" => add_properties(tool, &[schema[0], schema[1]], &groove_properties()),
            name if GENERATION_TOOLS.contains(&name) => mark_generation(tool),
            _ => {}
        }
    }
    tools
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::lfo::SYNC_RATES;
    use ordrumbox_system::mcp::RENAMED_TOOLS;

    #[test]
    fn a_renamed_tool_answers_to_its_old_name() {
        let tools = tools();
        let tools = tools.as_array().unwrap();
        let named = |name: &str| tools.iter().any(|t| t.get("name").and_then(Value::as_str) == Some(name));
        for (old, new) in RENAMED_TOOLS {
            assert!(named(new) && !named(old), "{old} listed as {new} only");
        }
    }

    #[test]
    fn the_tool_list_parses_with_the_settings() {
        let tools = tools();
        let tools = tools.as_array().unwrap();
        assert_eq!(tools.len(), 79);
        let groove = tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("setPatternGroove")).unwrap();
        let names = groove.get("inputSchema").unwrap().get("properties").unwrap().get("groove").unwrap();
        assert_eq!(
            names.get("enum").and_then(Value::as_array).map(<[Value]>::len),
            Some(Groove::preset_names().count())
        );
        let update = tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("updateTrack")).unwrap();
        let updates = &update.get("inputSchema").unwrap().get("properties").unwrap().get("updates").unwrap();
        let properties = updates.get("properties").unwrap();
        let volume = properties.get("volume").unwrap();
        assert_eq!(volume.to_json(), r#"{"type":"number","minimum":0,"maximum":1}"#);
        assert_eq!(properties.get("echoSend").unwrap().to_json(), r#"{"type":"number","minimum":0,"maximum":1}"#);
        let returns = tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("setReturns")).unwrap();
        let settings = returns.get("inputSchema").unwrap().get("properties").unwrap().get("settings").unwrap();
        let beats = settings.get("properties").unwrap().get("echoBeats").unwrap();
        assert_eq!(beats.to_json(), r#"{"type":"number","minimum":0.25,"maximum":4}"#);
        assert_eq!(properties.get("mute").unwrap().to_json(), r#"{"type":"boolean"}"#);
        let lfo = properties.get("volumeLfo").unwrap();
        assert_eq!(lfo.get("type").unwrap().to_json(), r#"["object","null"]"#);
        let told = lfo.get("description").and_then(Value::as_str).unwrap();
        assert!(SYNC_RATES.iter().all(|(rate, _)| told.contains(rate)), "{told}");
        assert!(properties.get("delayType").unwrap().get("enum").is_some());
        assert!(properties.get("name").is_none());
        assert!(properties.get("velocity").is_none(), "web-version keys are not offered");
        let notes = update.get("inputSchema").unwrap().get("properties").unwrap().get("noteUpdates").unwrap();
        let cycle = notes.get("properties").unwrap().get("cycle").unwrap();
        assert_eq!(cycle.to_json(), r#"{"type":"number","minimum":1,"maximum":16}"#);
        assert!(notes.get("properties").unwrap().get("beat").is_none());
        // The length the knob sets is the one the tools take, what the model plays.
        let length = notes.get("properties").unwrap().get("lengthSteps").unwrap();
        let (min, max) = (ordrumbox_core::note::MIN_EDIT_LENGTH_STEPS, ordrumbox_core::note::MAX_LENGTH_STEPS);
        assert_eq!(length.to_json(), format!(r#"{{"type":"number","minimum":{min},"maximum":{max}}}"#));
    }

    #[test]
    fn the_length_limits_are_the_program_s() {
        let tools = tools();
        let tools = tools.as_array().unwrap();
        let tool = |name: &str| tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some(name)).unwrap();
        let maximum = |name: &str, key: &str| {
            let properties = tool(name).get("inputSchema").unwrap().get("properties").unwrap();
            properties.get(key).unwrap().get("maximum").and_then(Value::as_f64).unwrap()
        };
        let max_beats = f64::from(ordrumbox_core::steps::MAX_BEAT_COUNT);
        assert_eq!(maximum("setPatternBeatCount", "beatCount"), max_beats);
        let grows = tool("addNotesToPattern").get("description").and_then(Value::as_str).unwrap();
        assert!(grows.contains(&format!("({max_beats} at most)")), "{grows}");
        let max_loops = f64::from(ordrumbox_core::steps::MAX_LOOP_COUNT);
        assert_eq!(maximum("exportPatternWav", "loopCount"), max_loops);
        assert_eq!(maximum("exportPatternMidi", "loopCount"), max_loops);
    }

    #[test]
    fn the_tempo_limits_and_the_matrix_size_are_the_program_s() {
        use ordrumbox_core::song::{MAX_BPM, MIN_BPM};
        let tools = tools();
        let tools = tools.as_array().unwrap();
        let tool = |name: &str| tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some(name)).unwrap();
        let description = |name: &str| tool(name).get("description").and_then(Value::as_str).unwrap().to_owned();
        for name in ["setBpm", "createSong", "updateSong"] {
            let bpm = tool(name).get("inputSchema").unwrap().get("properties").unwrap().get("bpm").unwrap();
            let bound = |key: &str| bpm.get(key).and_then(Value::as_f64).unwrap();
            assert_eq!((bound("minimum"), bound("maximum")), (MIN_BPM, MAX_BPM), "{name}");
        }
        assert!(description("setBpm").contains(&format!("whole, {MIN_BPM} to {MAX_BPM}")));
        // The text spells the size out: a new size rewrites it.
        assert_eq!(ordrumbox_dsp::synth::patch::MATRIX_SIZE, 11);
        assert!(description("updateSynthPreset").contains("matrix is eleven lines"));
    }

    #[test]
    fn generation_is_only_for_when_the_user_asks_for_it() {
        let tools = tools();
        let tools = tools.as_array().unwrap();
        let description = |tool: &Value| tool.get("description").and_then(Value::as_str).unwrap().to_owned();
        for tool in tools {
            let name = tool.get("name").and_then(Value::as_str).unwrap();
            let marked = description(tool).starts_with(GENERATION_RULE);
            assert_eq!(marked, GENERATION_TOOLS.contains(&name), "{name}");
        }
        let named = |name: &str| tools.iter().any(|t| t.get("name").and_then(Value::as_str) == Some(name));
        assert!(GENERATION_TOOLS.iter().all(|name| named(name)), "a generation tool is gone");
        assert!(GENERATION_TOOLS.iter().all(|name| INSTRUCTIONS.contains(name)));
        let update = tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("updateTrack")).unwrap();
        let updates = update.get("inputSchema").unwrap().get("properties").unwrap().get("updates").unwrap();
        let auto_mode = updates.get("properties").unwrap().get("autoMode").unwrap();
        assert!(description(auto_mode).starts_with(GENERATION_RULE));
    }
}

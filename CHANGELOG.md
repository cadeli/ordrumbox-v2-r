# Changelog

## Unreleased

### New
- **File > Demos...**: the demos by style, as tiles; a song or a pattern is copied into your library and plays.
- Demo songs: Minimal House, Industrial Techno, Psytrance, Dubstep, Detroit Deep House, Amapiano, UK Garage,
  Lo-fi Hip-Hop, Blues Shuffle, Afrobeat, Electroclash, Electro-Punk.

### Changed
- The track editor's **Swing** is now a **Groove**: a list (Straight, Swing 16th, Swing 8th, Shuffle, Laid back,
  Accent) and an **Amount**. A groove is a table of delays and accents for the steps of a beat; the swing is one of
  them. The Swing lane of a song is the Groove lane. Files with `swingAmount` and `swingResolution` still load
  and are saved as a groove.
- A new library starts with the **starter library** (a funk song and a few beats), not every demo;
  File > Load the demo library... is now File > Load the starter library...
- The demo arrangement is named **Funk Song**.
- The CLAP and VST3 plugins are discontinued: they are no longer built or released. The Windows
  setup installs the app only.

### Fixed
- The MIDI export of a pattern in auto mode holds its changing lines, as the WAV export does, and writes the
  pattern's own measures (3/4 for 3 beats) instead of always 4/4.
- The MIDI import keeps the notes on the first track of a multitrack file, and drum notes of a key no
  instrument is known for (they get a track of their own) instead of dropping them unsaid.
- Choosing another MIDI output, or quitting, no longer leaves notes held on the external instrument.
- Without a sound output, the notes of a MIDI keyboard no longer pile up and all play at once when one starts.
- A save that fails as the app quits, or closes on an error, is told (in `startup-error.txt` and, on Windows,
  a message box) instead of lost; the app now saves before closing on an error.
- Saved files are flushed to the disk before they replace the old ones, and no `.tmp` file is left behind.
- Adding a second `kick.wav` to a kit, or importing kits "My Kit" and "My_Kit", no longer overwrites the first
  sample. A folder with no readable WAV file no longer empties the kit of its name.
- Duplicating a synth preset twice keeps both copies (`bass_copy`, `bass_copy_1`).
- Two patterns of one id in a file get two ids (the second renamed, and said).
- A damaged `demos` setting no longer brings back the demos you deleted.
- A WAV export too long for the format (over 4 GiB) is refused with a message instead of written broken.
- A synth preset with a non-ASCII section name no longer crashes the synth editor.
- An MCP call whose answer is late (a long export) is no longer run a second time; the client is told it may
  still be running. A batch of MCP requests (a JSON array) is answered instead of left waiting.
- The update check opens only a release page of the orDrumbox repository.
- Renaming a track to a name another track of the pattern has, or a pattern to another pattern's name, is
  refused with a message, as through MCP; a track name is kept in capitals. A track added with a name the
  pattern has already gets a number (`KICK 2`), as a new pattern (`NewPat_3`) or a pattern copied twice
  (`rock copy 2`) does, so that MCP clients reach each of them by its name.
- MCP calls no longer add a track with an empty name.
- A pattern without a name shows its id everywhere (undo, lists, song), not "Pattern 3" in some places.
- A track named in lower case, or with spaces around, gets the pan of its instrument (`snare` as `SNARE`).
- Moving the user files aside (reset, restore) puts them back if it stops half way, or says where they are.
- A song that ends on a short clip (3 beats, say) plays it, in the app and in the WAV export, and the playhead
  loops with the sound.
- Two clips of one pattern side by side each draw their own notes (probabilities, generation).
- A track delay set to 0 no longer gives a 2-second echo.
- A note's lock on the filter or the reverb ends with the note; an LFO or a song lane no longer cancels it.
- A synth filter envelope with no decay no longer clicks; a synth note cut at the very start of an export stops.
- The synth's filter resonance (Q) sounds up to 24, the end of its knob.
- WAV and stem exports keep the mixer's echo and reverb after a kit change.
- An edit made right as playback starts is heard from the first measure.
- Normalize kit brings the samples to −3 dB, the level of the other kits, not 0 dB.
- A track of more than 8 steps per beat (from a file) is drawn on its own grid, as it plays.
- Opening or importing a project (and MCP `openProject`) says what it had to repair: values that took their
  default, song clips dropped.
- A file's values that were taken as something else without a word are now reported at load: an unknown
  arpeggio or arpeggio direction, an LFO setting or waveform it cannot read, a reverb or saturation type it
  does not know (`"Hall"` in capitals), a generation macro or a chance outside 0–100, a groove past a measure,
  a `scales.json` that is not an object, kit mapping entries without a key or a path.
- A note repeat rate of 0 or less in a file is refused (its default kept) instead of stacking the repeats on
  the note or playing them before it.
- A `settings.json` that cannot be read is said once at start; the colour scheme, the zoom, the MIDI knobs and
  the place you were in keep their defaults and the file is not written over. A MIDI port setting of the
  wrong type is said instead of ignored.
- A pattern with `"autoScale": ""` plays its generated lines in the section's scale, as its header shows.
- A pattern length outside 1–64 beats is refused with a message.
- The startup status says one line per asset file (synth presets, scales, styles), not one per wrong value.
- Importing synth presets says the entries left out, and says so when nothing changed.
- The file picker says the entries of a folder it could not list. An unreadable projects folder is said when
  a menu opens, instead of greying out *Open project* without a word; the folder is no longer read at every frame.
- A STRINGS, BRASS, GUITAR or SAX track (any instrument the catalog says plays notes) gets a chords line from the
  generation, not a drum line.
- *Randomize track* (and MCP `randomizeTrack`) leaves a locked track alone, as the other generation does.
- The variation of a loop no longer stacks two or three added notes on one step, and with Scale Lock its pitches stay
  within the track's Pitch Range (in the scale below the root too).
- A step the tagged patterns always play is no longer kept forbidden by the style they teach; a laid-back groove no
  longer teaches a swing.
- *Add random note* keeps to the track's pitch range (0: the track's own pitch), in whole semitones.
- A sample file named `BA.wav` or `LD.wav` is no longer taken for a bass or a lead: the extension is not a word.
- A pattern moved in the library keeps playing, with its loop; before, the pattern that took its place played
  from the next loop on.
- The play cursor set on a pattern's ruler stays on that pattern: another pattern plays from its start.
- F (random pattern) plays the pattern it shows when a pattern plays, and no longer marks the library as changed.
- Removing a song placed before the one selected or playing keeps that song selected and playing.
- The header counts the measure a song plays in its loop over a region (it counted on past the region), and the last
  measure of a song that ends inside a measure.
- Repeating a clip (its menu, Ctrl+D, MCP `repeatClip`) places the copy at the first whole measure after its end: a
  clip shorter than a measure was copied onto itself, a clip of a measure and a half over its own second half.
- A chord, a sequence (piano roll menus) and Pattern > Compact tracks are each undone by one Ctrl+Z; so is a control
  recording automation on a track with no lane, the lane it made included.
- Deleting a note in the piano roll deletes that note, not another one alike on the same step.

## 0.1.3

### New
- **Mixer** (F12): a strip per track with echo and reverb sends, a tape echo, a spring reverb and the master bus.
- **Song automation**: lanes for mute, solo, volume, pan, filter, sends, effects and more, drawn or recorded.
- **Song loop** on the song panel's ruler (Ctrl+L), and a timeline that zooms.
- **New kits** rendered by the synth: 808, 909, 606, CR-78, Simmons, latin, trap, minimal, vintage 60s, punch.
- **Sample editing** on the waveform: start, end, decay and an inner loop.
- **Choke groups**: a closed hi-hat cuts an open one.
- **Piano roll zones** (copy, cut, paste, move) and **Edit > Humanize...**.
- **Simple view**, and the app starts where you left off.

### Changed
- A song file is now a **project** (File > Open project...); the `.odbox` files stay the same.
- Scroll bars with zoom replace the pages of the grid and the piano roll.
- Patterns are listed by genre; tags are edited on the song screen.
- Synth: the **rnd** wave of the oscillators reads the track's sample instead of random values.
- New pattern (Ctrl+N) has a track for each instrument of the kit; the kit chosen is kept.
- Kits `real`, `open`, `ropen`, `punchy` and `vintage` removed.
- A seventh colour scheme, **High contrast** (Shift C).

## 0.1.2

### New
- **Synth**: unison, modulation matrix, chip controls (pulse width, noise modes) and new factory presets.
- **Samples**: start, end, attack, hold, reverse, loop and gate.
- **Per-track sidechain**, and **parameter locks** (filter, reverb, delay) per note.
- **Quantize** (Edit > Quantize...) and **zone selection** in the grid.
- **MIDI**: input and output, MIDI learn, clock in and out, pattern choice by program change or note.
- **Stems export** of a pattern or a song (File menu, MCP).
- **Preferences** window (Ctrl ,), metronome, tap tempo.
- About twenty new demo patterns and a full demo song.
- Windows setup, CLAP plugin in the release, Linux build.
- VST3 plugin in the release, a separate GPLv3 zip for Windows, Linux and macOS.

### Changed
- New keyboard shortcuts (F1 lists them); PATTERN / SONG mode switch.
- MIDI import and export keep note lengths.
- The filter's highpass is now textbook: a little thinner and quieter.

## 0.1.1

### New
- **CLAP / VST3 plugin**: orDrumbox runs as an instrument in a DAW and follows the
  host's transport and tempo, with automatable parameters. It has 17 stereo outputs:
  the mix, plus one per track when its Output is set to *Own*.
- **Per-track compressor** (normal or parallel) in each track's effects.
- **Kit editor** (Ctrl+K): kit title and notes, sample table, gain, transpose and decay,
  analysis and envelope.
- **Chords**: add minor, major, 7th, suspended… chords from a cell.
- **Retrigger fade**: repeats step down in velocity (Fade slider, 0.6 by default).
- **Zoom and resizable window**; compact view.
- **Save status** in the menu bar (saved, modified, save failed…); Help > About shows
  the library's path.
- Instrument picker, toast messages, F1 lists every shortcut.

### Changed
- Auto-assign: a track missing from the kit now plays the synth preset of its name
  (e.g. `CLAP_SYNTH`) instead of borrowing another kit's sample.
- New colour scheme; track and note editors separated; reworked LFO and steppers.
- Shortcuts work on any keyboard layout (AZERTY included).

### Fixed
- MIDI import: sysex events no longer shift the notes after them; program changes in
  format 0 files are read; a second track of the same instrument is kept (`PERC 2`).
- The triangle LFO stays within its min–max range.
- Some bug fixes.

## 0.1.0

First release.

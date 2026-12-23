# orDrumbox — development

Building, testing and changing orDrumbox. The user documentation is
[`README.md`](README.md) and [`docs/`](docs/); the rules for code changes are in
[`AGENTS.md`](AGENTS.md).

## Crates

| Crate | Role | Dependencies |
|---|---|---|
| `ordrumbox-core` | data model, `library.json` codec, pattern engine, song clips, instrument catalog, JSON, RNG, decimal rounding | none |
| `ordrumbox-logic` | library being edited: commands with undo/redo; pattern generators; Standard MIDI Files | core |
| `ordrumbox-dsp` | sample voice, synth voice, channel strip, shared returns, master bus | none |
| `ordrumbox-engine` | WAV, kits, sample analysis, synth presets, passes, engine, UI link, offline renders | core, dsp |
| `ordrumbox-probe` | sound measurements, command-line only | core, dsp, engine |
| `ordrumbox-ui` | session, views, input, MCP link, update check | core, logic, engine, fontdue |
| `ordrumbox-app` | window, input translation, audio output, MIDI ports, file dialogs (`ordrumbox(.exe)`) | core, engine, ui, winit, softbuffer, cpal, midir, rfd |
| `xtask` | `audit`, the checks of `AGENTS.md` | none |

The domain crates take no third-party dependency. `ordrumbox-app` has one for its tests only,
`assert_no_alloc`: `tests/audio_allocations.rs` plays every library shipped and fails when a block
of the audio callback allocates or frees.

## Commands

```sh
cargo run -p ordrumbox-app             # the app
cargo test --workspace                 # all tests
cargo clippy --workspace --all-targets # must be clean (CI: RUSTFLAGS=-D warnings)
cargo fmt --all                        # rustfmt (max_width 120)
cargo xtask audit                      # AGENTS.md's rules that a tool can check
cargo xtask release 0.2.0 [--dry-run] # write a new version (see below)
cargo build --release -p ordrumbox-app # target/release/ordrumbox(.exe)
```

`cargo xtask audit` checks, over every crate: the dependencies against the
table above, the banned names (`nb_`, `num_`, `_idx`, `get_`, `ctx`, `bar` for
a measure…), in identifiers and in file names (`helpers.rs`), a
comment citing the web version's JS (`.js` files, "the JS"), `#[allow]`, `static mut`, `thread_local` and a `static` that can change (a lock, a cell, an atomic), a `pub use` outside `lib.rs` of
something that is not one of the file's own submodules, the size of files
(about 500 lines of code, 800 at most), the nesting of `if`/`match`/loops
(read from the indentation), duplicated blocks, and, through clippy, functions
over 60 lines (`clippy.toml`) or too complex, a value taken by value and not
used, a useless clone. Errors fail it (CI runs it with `--no-clippy`);
warnings are measures with known exceptions, and fail it with `--strict`.
`--all` lists every finding. A file exempt from a rule says why in a line
`// audit: allow(<rule>): <why>`, the rule named as the report names it.

What the audit cannot judge (a file holding two ideas, one concept under two
names, a function given all of `Session` for two fields) is the job of a
structure review: in Claude Code, `/structure-review`
(`.claude/skills/structure-review/SKILL.md`) writes it up as
`docs/revue-<year>-<month>.md`, then fixes it lot by lot on request.

The app reads its `assets/` folder (`data/*.json` and `kits/**.wav`) and looks
for it in `$ORDRUMBOX_ASSETS`, next to the program, in the working folder, then
in this repository's `assets/`. `$ORDRUMBOX_LIBRARY` names a library file to use
instead of the one in the user data folder.

A release is a `v<version>` tag matching `Cargo.toml`: CI then builds the release
program of each system with `assets/` next to it. Its files are named after the tag
(`ordrumbox-v0.1.5-windows-x64.zip`, `<tag>` below). The release holds the Windows zip
(`ordrumbox.exe`, `assets/`, `LICENSE`, `THIRD-PARTY-LICENSES.txt`), the Windows setup
made from the same files, the Linux zip (the same files, the binary linked at run time
against the system's ALSA and X11 libraries, plus the `.desktop` file and icon), and the
macOS `orDrumbox.app` (`installer/Info.plist` and `ordrumbox.icns`; the binary and
`assets/` in `Contents/MacOS`). The icon of the window comes from
`installer/ordrumbox-setup.png`, decoded by `crates/ordrumbox-app/build.rs`; the `.exe`
carries `ordrumbox.ico`.

To prepare one, `cargo xtask release <version>` checks that the tree is clean, on `main`, that the
version is above `Cargo.toml`'s and not tagged yet, and that `CHANGELOG.md` has a `## Unreleased` section with
something in it (its whole section becomes the GitHub release's notes); then it writes the version into
`Cargo.toml`, `Cargo.lock` and the subtitles of `docs/*.html`, names the section `## <version>`, lists the lines of
the docs that still name the old version (to read: a "New in" block is rewritten by hand) and prints the commands
left: checks, commit, tag, push. It pushes nothing; `--dry-run` writes nothing. In Claude Code, `/release`
(`.claude/skills/release/SKILL.md`) runs the whole release step by step: simplified changelog, docs, this command,
checks, a CI dry run (Actions > CI > Run workflow) and a manual test, the tag, then the update of the web site
(`../www-ordrumbox`).

The setup is `installer/ordrumbox.iss`, built by Inno Setup 6 (Windows only), with
the version of `Cargo.toml`:

```sh
ISCC.exe /DAppVersion=0.1.5 installer\ordrumbox.iss   # dist\ → setup\ordrumbox-v0.1.5-windows-x64-setup.exe
```

It reads `dist\` as CI makes it. Its `AppId` never changes: a new setup updates the
installed version through it. To try it without a release, run the workflow by
hand (Actions > CI > Run workflow): the setup is the `ordrumbox-windows-setup`
artifact.

Offline render:

```sh
cargo run --release -p ordrumbox-engine --example render -- assets house 2 house.wav
cargo run --release -p ordrumbox-engine --example render -- assets song:demo demo.wav
```

## Licenses

`THIRD-PARTY-LICENSES.txt` lists the licenses of every dependency of the program, for every
target and feature of the releases (`about.toml`, `about.hbs`). It is generated, committed, and shipped
in each zip, the setup and the macOS app; CI fails when it is out of date. Its last section, written in `about.hbs`,
lists what the program holds that is not a crate (the text fonts of `assets/fonts/`). After a change to
`Cargo.lock` or `about.hbs`:

```sh
cargo install --locked cargo-about --features cli   # once
cargo about generate --all-features --manifest-path crates/ordrumbox-app/Cargo.toml about.hbs -o THIRD-PARTY-LICENSES.txt
```

A new license must be added to `accepted` in `about.toml` on purpose.

## Instrument catalog

`ordrumbox-core/data/instruments.json`, built into the program, holds what the app knows of instruments: canonical ids
(`KICK`, `OHH`, `CONGAS`…), their name patterns, words, substitutes and GM MIDI keys (a
track's default pan is `drum_taxonomy.rs`'s). It is edited by hand; `ordrumbox-core/src/instruments.rs` only reads it.

## Kits

- **A kit is a folder** of `assets/kits/`, each WAV file in it a sample (`ordrumbox-engine/src/kit_folders.rs`).
  `assets/data/kits.json` only describes them (instrument, root note, decay, loop points, texts) and orders them; a
  folder or a file it does not list comes after the others, its instrument guessed from its file name. The user's
  `kits.json` overrides a shipped kit of the same name, but files added to the shipped folder since still appear (a
  sample the user removed stays in the kit's `removed` list).
- **Synth presets and kit samples play at one level**, measured as the energy of a note (`ordrumbox-probe`,
  `balance.rs`): a melodic preset or sample (a bass, a lead, a pad) gives at most −24 dB, through its `masterVolume`
  or its `gainDb`; the presets of a drum instrument stay within 4.5 dB of its samples. A new preset or sample follows
  it (`shipped.rs`: `the_synth_presets_play_as_loud_as_the_kit_samples`).
- **The table** `ordrumbox-ui/src/assign_tests/data.rs` says which sample each track plays in each kit, borrowed
  ones included. Adding, removing or renaming a sample changes it: rewrite it, as a meant change, and say so in one
  line of "Changes of behaviour".
- **Checking and repairing** a kit: `ordrumbox-probe kit <kit>`, then `ordrumbox-probe fix assets/kits/<kit> --write`
  (`AGENTS.md`, "Kits and samples"; `--help` lists the options).
- **Kits rendered by the synth.** Most shipped kits are rendered from factory presets of
  `assets/data/synth_presets.json`, which stay in the synth editor. A preset's prefix names no instrument, so the
  auto-assign (which matches a preset by its name) never plays it in place of a sample:

  | Kit | Presets |
  |---|---|
  | `808_like`, `909_like`, `606_like` | `TR808_*`, `TR909_*`, `TR606_*` |
  | `cr78_like`, `simmons_like`, `latin_perc` | `CR78_*`, `SDS_*`, `LAT_*` |
  | `trap_808`, `minimal` | `TRAP_*`, `MIN_*` |
  | `vintage60` | `SR601_*` (`SR601_BRUSH`, a second snare, is a preset only) |
  | `punch_synth` | `PUNCH_*` (tuned with `ordrumbox-probe wav` against the former `punchy` samples) |
  | `8bits` | `CHIP_*` |
  | `electro` | `ELEC_*`, each played at the sample's `rootMidi` |
  | `metallic`, `formant`, `industrial`, `glitch` | `MTL_*`, `VOX_*`, `IND_*`, `GLT_*` |
  | `modal`, `fm`, `zap`, `ghost`, `drone` | `MOD_*`, `FM_*`, `ZAP_*`, `GHO_*`, `DRN_*` |

  The recipe:

  ```sh
  cargo run -p ordrumbox-probe -- preset <names> --gate 1 --rate 44100 --velocity 1 --wav <folder>
  # rename the files after their instrument (kick.wav, chh.wav, bass-c3.wav…)
  cargo run -p ordrumbox-probe -- fix <folder> --write                       # peak at −3 dB
  cargo run -p ordrumbox-probe -- fix <file> --length <ms> --fade-out 20 --write   # end at −60 dB + 30 ms
  ```

  Then cut each file 30 ms after its end at −60 dB (`ordrumbox-probe wav` gives `endMs`), with a 20 ms fade-out.
  Drums at C3 with `--gate 1` (a whistle `0.35`); melodic sounds are named after their note: a bass
  at C3 with `--gate 0.5`, a lead at C4 with `--gate 0.6`, a pad at C4 with `--gate 1.2`. Pulse waves carry DC:
  add `--highpass 30` to `fix`. `ordrumbox-probe/tests/synth_audio.rs` checks every factory preset.

  Every kit of the table is rendered from the presets as they are now. Two files take another gate: the Rhodes of
  `electro` (`rhodes-c4.wav`) `--gate 1.5`, the brass of `8bits` (`brass-c4.wav`) `--gate 0.8`. `8bits` adds
  `--highpass 30` to the pulse waves (snare, cowbell, bass and the melodic sounds).
- **Wavetables made from samples.** The synth's `crash`, `cowbell`, `tom`, `hitom` and `ride` waves are spectra
  measured on recorded kit samples (`SOURCES` of `ordrumbox-probe/src/sample_tables.rs`), never on kits rendered by
  the synth, which would only freeze sounds it already makes: eight frames from the attack to where the sound falls
  40 dB under its peak, each the energy around every harmonic of C3, in half-dB steps. They are written to
  `ordrumbox-dsp/src/synth/wavetable/recipes/data.rs`, never edited by hand:

  ```sh
  cargo run -p ordrumbox-probe -- tables           # is data.rs up to date with the samples
  cargo run -p ordrumbox-probe -- tables --write   # write it again
  ```

  Replacing one of these samples changes its wave: write the tables again, and say so in "Changes of behaviour".

## Demos

- **`assets/data/library.json` is the starter library**: what a new user's library starts as (the Funk Song and a
  few beats), what File > Load the starter library... and Help > Factory reset... bring back, and what an upgrade
  offers once (`ordrumbox-logic/src/new_demos.rs`): a pattern or a song added to it reaches every user's library.
- **`assets/data/demos/<nn>-<style>.json` hold the demos**, a style per file, in the library format; its `info`
  gives the tile's name and description, `<nn>` its place. File > Demos... browses them
  (`ordrumbox-ui/src/demo_browser.rs`) and copies a song with its patterns, or a pattern, into the user's library
  (`ordrumbox-logic/src/demo_catalog.rs`). A new demo goes in the file of its style; a song and the patterns it
  plays stay in one file.
- **Each demo is in one file of `demos/`**, ids unique across those files. The patterns and songs of the starter
  library are copies of demos, with the same ids, so that File > Demos... has them too (`ordrumbox-ui/src/assets.rs`
  tests: `no_two_demos_share_an_id`, `the_starter_library_is_among_the_demos`). `json_idempotence.rs` saves every file as it was read, and
  `ordrumbox-probe/tests/shipped.rs` renders every demo pattern with every kit and every demo song.
- **A demo's drum tracks follow the kit**: auto-assigned, no `samplePath`, no `useSynth`, so that changing the kit
  while a demo plays changes its drums. Only a melodic track (a bass, a pad, a piano) and a sound no kit holds (a
  dub siren, a `SYNTHEFFECT`) keep a forced sound (`shipped.rs`: `every_drum_track_of_the_demos_follows_the_kit`).

## Snapshots

Tests need nothing outside the repository. Expected outputs are Rust snapshots in each
crate's `tests/fixtures/`, each written by an `--ignored` test of the file that checks
it; see `AGENTS.md` for the rules (never edit a snapshot by hand, rewrite one only for
a meant change of behaviour, and note that change below).

| Crate | Snapshots | Inputs |
|---|---|---|
| core | `flat_notes_rust.txt`, `library_rust.json`, `edge_library_rust.json`, `sub_positions_rust.txt` | `edge_library.json`, `engine_cases.json`, `song.json` |
| dsp | `effect_renders.bin`, `synth_renders.bin` | |
| engine | `analysis_rust.txt`, `mapping_rust.txt`, `pattern_renders.bin`, `synth_editor_rust.txt` | `generated_sounds.json`, `kick.wav` |
| logic | `compose_rust.txt`, `composition_rust.txt`, `generators_rust.txt`, `midi_rust.txt` | `generator_cases.json`, `midi/`, `midi_exports.json` |
| probe | | `synth_presets_0_1_4.json` |

What the tests of several crates share is `ordrumbox-test-support`, a dev-dependency only (nothing that ships
depends on it): a crate's fixtures (`fixture_text`, `fixture_bytes`), the files of `assets/data/`
(`asset_text`), the text snapshots (`TextSnapshot`: the lines are compared before their count, so a failure shows
the first line that differs) and the render snapshots (`RenderSnapshot`, `thin`, within `AUDIO_TOLERANCE`), a
scratch folder of its own for each test (`scratch_dir`, removed at its end) and `rms`. A test adds no copy of these.

### The synth, measured

A snapshot says the sound did not change, not that it is right. `ordrumbox-probe/tests/synth_audio.rs`
renders notes with the real voice (and, for the last test, a whole pattern through the engine, a
WAV file and back), measures them and compares the measures with what the settings say: pitch,
the harmonics of each wave, aliasing against a naive saw, the slope, notch, bandpass and resonance
of the filter against the filter's own formula, the envelope's times and levels, an LFO's rate and
depth, unison lines and stereo spread, and each source and target of the modulation matrix. Every
factory preset also plays a finite, silent-ended note at three pitches, the same one every time,
whatever the size of the blocks it is rendered in; so do the factory presets of release 0.1.4
(`tests/fixtures/synth_presets_0_1_4.json`, older keys), which also load without an issue. That file is an input,
never rewritten: nothing to rewrite, a failure is a wrong sound or a wrong threshold.

### Automation, measured

`ordrumbox-engine/tests/automation_renders.rs` renders songs whose lanes are read from their JSON as the WAV
export does (`offline::render_song`), through a 16-bit WAV file and back, and measures the measure where each
lane starts against the one before it: a mute and a probability of 0 silence, a solo silences the others,
a volume of 0.5 is −15 dB, a pan of 0 leaves the right side silent, a cutoff takes the highs off a noise, a
transpose of 0.75 plays a 440 Hz sine at 880 Hz, a swing of 0.25 beat moves an off-beat 0.125 s late, an echo
send feeds the echo, a saturation adds a third harmonic; lanes of an instrument the song lacks leave the file
the same, sample for sample. The sources are synthetic; the measures (`tests/signals/`) are shared with
`track_effects.rs`. Idempotence: `ordrumbox-core/tests/json_idempotence.rs` saves a song with a lane of every
control twice (the same text, the same lanes); `automation.rs` paints the same stroke twice (the same lane)
and repaints a lane's own values (no change); `ordrumbox-logic/src/song/automation.rs` undoes and redoes
every kind of lane edit, twice over (the same library each time). No fixture, nothing to rewrite.

### Changes of behaviour

Each change of behaviour, with the snapshots it rewrote, or "No snapshot changed" when it rewrote none. An entry
says what was true when it was written; when a later change undoes part of it, that part is taken out of it, so that
no two entries contradict each other.

Four colour schemes are removed: Amber, Deep sea, Crimson and Toxic (`theme::SCHEMES`). Shift + C cycles Indigo,
Graphite, High contrast and Cartoon; each keeps its number in `settings.json` (`colorScheme` 1, 6, 7, 8, now a field
of `Scheme`), so a saved choice stays, and a removed number (2 to 5) is reported at start, Indigo used. No snapshot
changed.

The `generated` kit gains a bass and a guitar, copies of `ghost/crash.wav`: `bass.wav` (`BASS`, root C2) and
`guitar.wav` (`GUITAR`, root C3). Its `BASS`, `GUITAR`, `e guitar` and `SUB BASS` tracks play them, and the kits
that still lack a guitar draw at random between `matt`'s guitar and the new one. `assign_tests/data.rs` rewritten, as
a meant change (50 rows). No other snapshot changed.

A compose line without a seed of its own draws its random source from the generator's whole next number
(`compose::line_rng`, `Rng::next_u64`), instead of its 53 upper bits, a number kept from JavaScript: the lines
composed with no seed differ. Rewrote `ordrumbox-logic/tests/fixtures/compose_rust.txt` and `generators_rust.txt`.

The synth's drive (`filter.drive`, `ordrumbox-dsp/src/synth/drive.rs`) has two stages. Before the filter, a soft
clipper (a rational `tanh`) driven by `16^drive`, up to +24 dB; after it, a lighter and lopsided one (`4^drive`, even
harmonics) and a DC blocker at 10 Hz. Each stage holds a signal at 0.5 where it is, and is mixed with the dry signal
under a drive of 0.2. It replaces one soft knee before the filter (up to ×4.5), which added almost nothing to a saw or a
square, made the voice louder as it rose, and took about 3 dB off as soon as the drive left 0. The presets with a small
drive play at their level without that step: `BASS_ANALOG` (`masterVolume` 0.46 → 0.41), `BASS_SQUARE` (0.44 →
0.35), `BASS_PLUCK` (0.78 → 0.7), `BASS_FM` (0.39 → 0.31), `SYNTHLEAD_SAW` (0.5 → 0.46), `ORGAN_DRAWBAR` (0.53 →
0.47), `SR601_BASS` (0.55 → 0.41) and `SR601_LEAD` (0.32 → 0.26) are back under the ceiling of
`ordrumbox-probe/tests/shipped.rs` (−24 dB). The kits rendered from presets are unchanged. Rewrote
`ordrumbox-dsp/tests/fixtures/synth_renders.bin` and `ordrumbox-engine/tests/fixtures/pattern_renders.bin`.

A Perform ghost note takes the pitch of the span it falls in: a transposition whose span holds its tick moves it, as
it moves the notes there (`Pass::rework_notes`); it played at the pitch of the note it copies. No snapshot changed.

The metronome counts a pattern's beats from the pattern's start each time round (`Pass::offset_ticks`), a song's
from the song's start, as before: a pattern of 3 beats has its accent on its first beat every round (it moved by a
beat each round), and a loop cut between beats clicks on the pattern's beats. No snapshot changed.

The synth mixes its oscillators and its noise by one mix (`SynthVoice::noise_mix`): 0 when the Noise card is off,
else the preset's mix with what the matrix adds, kept in 0–1. A preset with its noise off and a mix above 0 no longer
plays its oscillators softer, and a matrix route to the noise mix now lowers the oscillators as it raises the noise.
Of the factory presets, the 18 with such a route (congas, bongos, `MTL_RIMSHOT`, `MOD_*`…) play up to 1 dB softer
(RMS, `ordrumbox-probe preset --all`); the kits rendered from them are unchanged. Rewrote
`ordrumbox-dsp/tests/fixtures/synth_renders.bin` (PIANO, PIANO_variant, busy_17, bypassed).

`CHIP_BRASS` (`masterVolume` 0.31 → 0.25), `ELEC_BASS` and `ELEC_LEAD` (0.6 → 0.55) play about 2 dB and 0.8 dB
softer, and the bass of `8bits` (`bass-c3.wav`, `gainDb` −5.4 → −7.6) 2.2 dB softer: every melodic preset and kit
sample is again under the ceiling of `ordrumbox-probe/tests/shipped.rs` (−24 dB). No sample added or removed,
`assign_tests/data.rs` unchanged. No snapshot changed.

A session that holds its library in memory (`LibrarySource::Text`) reads and writes no file of the user data folder:
no settings, kits, samples or synth presets read, no project or export written. The settings are read and written
through the session's own settings file only (`Saving::settings_file`), the MIDI and audio device choices included
(`MidiSettings::load`, `chosen_device` take it). No snapshot changed.

`electro` and `8bits` are rendered from factory presets, by the recipe of "Kits", instead of presets that were
not kept. `electro` has thirteen new presets, `ELEC_*` (808-style drums, rototoms, an acid bass and synth, a
Rhodes), tuned with `ordrumbox-probe wav` against its former samples; `8bits` keeps `CHIP_KICK`, `CHIP_SNARE`,
`CHIP_TOM`, `CHIP_HAT`, `CHIP_BASS`, `CHIP_LEAD` and `CHIP_PULSE`, and has seven new ones for the rest
(`CHIP_OHH`, `CHIP_CLAP`, `CHIP_COWBELL`, `CHIP_CRASH`, `CHIP_KEYS`, `CHIP_BRASS`, `CHIP_PAD`). The 27 files keep
their names and `kits.json` is unchanged, so `assign_tests/data.rs` is too; each is cut 30 ms after its end at
−60 dB, so most are shorter than before. No snapshot changed.

In the song mode, a track's edit goes to the tracks of its instrument in every pattern of the selected song
(`ordrumbox-logic/src/editor/song_link.rs`, `AGENTS.md` "Song mode"); no snapshot changed.

The hardware look (`panel/hardware.rs`: header, live bar, synth editor, mixer, track and note editors) is drawn
flat; no snapshot changed:

- The metal is the window's ground a step darker (`Cards::metal`) under a line, not a brushed grey gradient; its
  labels are muted text, not dark grey.
- A card is the scheme's panel colour in a hairline frame, a line under its title instead of a darker band. Buttons,
  screens, knobs, faders and LEDs take every colour from the scheme (`Cards`) or the accents: no gradient, no glint,
  no green-on-teal screen (`LCD_TEXT` is light grey on the scheme's `screen`).
- A knob is a ring lit up to its value (`theme::Scheme::control`) round a flat body; a fader or a slider is a thin
  rail with a flat cap. An active view, mode or tab button is underlined in `ACCENT` on the highlight colour (was
  framed); the others show their label muted.

The header fills the window's width, with the track editor or without; no snapshot changed. `header_controls` takes
the window's width and gives what the other cards leave to the spectrum's, `SPECTRUM_MIN_W` (was `SPECTRUM_W`) at
least, so the VIEW card ends at the right margin and no control moves when the track editor is shown or folded.
The logo is 29 px high at scale 1 (was 20) and the PLAY card starts at the left edge of the grid's steps
(`layout::grid_columns`).

The header's spectrum is a compact meter; no snapshot changed:

- `SPECTRUM_W` is 96 at scale 1 (was 512, a shim that kept the header 1 280 px wide), three pixels a band
  (`spectrum_bars::BAR_GAP` 1, was 2). The smallest window keeps its 1 280 px through `layout::EDITORS_WIDTH`, the
  width the synth editor's cards and the track editor's tabs are laid out for.
- The logo leaves the live bar for the header: `HeaderControls::logo`, on the metal before the PLAY card, 20 px high
  at scale 1 (was 44) and drawn at `LOGO_OPACITY` (`Canvas::draw_image_scaled` takes an opacity); the header's cards
  start after it. `LiveBar::logo` is gone.

Four more experimental kits join the shipped ones, after `modal`; no snapshot changed but the table of
assignments:

- `fm` (`FM_*`): oscillator 1 heard, 2 and 3 silent and modulating it, the FM amount falling with the mod
  envelope; inharmonic ratios and algorithm 3 for the hats and crash. `zap` (`ZAP_*`): pitch envelopes of two to
  four octaves, up or down, the `short` and `long` noise modes, the `digital` wavetable swept by the mod envelope.
  `ghost` (`GHO_*`): the `tom`, `hitom`, `crash`, `ride` and `cowbell` wavetables swept from their attack frame to
  their tail, an inverted filter envelope, a slow LFO on the width. `drone` (`DRN_*`): unison, slow LFOs on the
  pitch, the filter and the second filter beside it, tails of one to four seconds.
- Ten samples each, rendered by the recipe of "Kits"; each preset plays as loud as the median of the presets of
  its instrument, within 0.8 dB but `ghost`, up to 3.2 dB under it (its kick, snare and low tom, at full volume).
- A track whose kit lacks a sound may now borrow it from them: `assign_tests/data.rs` rewritten, as a meant
  change (the four kits' rows, and 153 rows of earlier kits whose last candidate is now one of their samples).

The `modal` kit joins the shipped ones, after `glitch`; no snapshot changed but the table of assignments:

- Ten samples (kick, snare, clap, rimshot, hats, crash, two toms, cowbell), rendered by the recipe of "Kits" from
  ten new presets, `MOD_*`. A membrane (kick, snare, toms), a free bar (rimshot) and a bell (cowbell) are their
  first modes as sines, the upper ones' gains following the amplitude envelope so they fade faster; the strike is
  a few milliseconds of noise (the mod envelope on `noise.mix`) into a resonant filter. The plates (hats, crash)
  and the clap are noise rung through three resonances at once: the noise filter, the filter, and the second
  filter beside it. Each plays as loud as the presets of its instrument.
- A track whose kit lacks a sound may now borrow it from `modal`: `assign_tests/data.rs` rewritten, as a meant
  change (`modal`'s rows, and 50 rows of other kits whose last candidate is now one of its samples).

The drum presets answer the velocity; no snapshot changed:

- The 70 drum presets of `assets/data/synth_presets.json` that only got louder with the velocity also get shorter
  (`envelope.decay`), and move their filter, their noise filter and their pitch drop: a lowpass or bandpass closes,
  a highpass rises, a pitch envelope swings less, on a softer note. Each base value is lowered by what the route
  adds at velocity 1, so a note at full velocity, and the kits rendered from these presets, sound as before.
- `TOM_SYNTH`, `COWBELL_SYNTH` and `CRASH_SYNTH` add a third oscillator of the `tom`, `cowbell` and `crash`
  wavetables, swept from the attack frame to the tail by the mod envelope; their `masterVolume` keeps them as loud
  as before.
- `LAT_HI_TIMBAL`, `LAT_LO_TIMBAL` and `PUNCH_TOM` drop in pitch as they are struck (`pitchEnv`, 3 to 7
  semitones), less on a softer note. `latin_perc/hi_timbal.wav`, `latin_perc/lo_timbal.wav` and `punch_synth/tom.wav`
  were rendered again from them.

The grid's lane hangs under the rows, no taller than 128 px by itself; no snapshot changed:

- `MAX_LANE`, the tallest the lane's bars get without a drag, is 128 at scale 1 (was 480). The lane hangs just
  under the add-track button (`Layout::lane_bottom`, its foot, `bottom` at the lowest) instead of keeping the grid's
  bottom; the room left stays empty under it. Its name and list sit at its foot and move with it, as the rows
  grow or shrink. The strip that sets its height is under the bars (`lane_edge_rect`), and a drag down makes them
  taller (`LaneEdge::Bottom`); the piano roll's lane keeps its top edge (`LaneEdge::Top`). A height set by a drag
  still goes up to `MAX_LANE_SET` (960).

The text size (UI-15); no snapshot changed:

- `Zoom` has a `TextSize` (`text_size.rs`, `textSize` in `settings.json`): `Zoom::base` is the display's scale plus
  its quarters (0, 1, 2); `uiZoom` now counts from that base, and Ctrl+0 comes back to it. Preferences has a Text
  size row before OK.

Synth cards folded by the user (UI-13); no snapshot changed:

- `synth_view::build` takes the keys of the cards folded (`(matrix_first, folded)`); a folded block is its head
  alone (`synth_fold::fold`), `Built::folds` lists every card's key. The preset bar has a Cards button
  (`SynthButton::Cards`, `Id::SynthCards`); `resume.synthFolded` keeps the keys.

GENERATE in the live bar, in every view (UI-16); no snapshot changed:

- The header's GENERATE card is gone: `HeaderCard::Spectrum` takes its place, a fixed card shown in every view
  (`SPECTRUM_W`), the spectrum updated and drawn in every view.
  `LIVE_BAR_HEIGHT` is `HEADER_CONTROLS_HEIGHT` (80, was 28): every view is 52 px shorter and the smallest window
  1 280 × 852 (was 800). The live bar lays out two cards with the header's `Cards`: GENERATE
  (`GenerateControls`, the same controls, `session_generate_card.rs`), then LIVE on two rows (Perform's LED and
  the title, Evolve's LED at the band's right end; triggers 8 + 4, VAR after the last four) or ARRANGE (8 + 4).
  In the song view the generation acts on the pattern selected. `test_support::SIZE` is 1100 × 732 (was 680).

The live bar at the window's foot (UI-14, first step); no snapshot changed:

- The header's LIVE card is gone (`HeaderCard` has five cards): the header is 1 236 px wide at scale 1 (was 1 504),
  and `min_window_size` takes the wider of the header and the live bar. The live bar (`view/live_bar.rs`,
  `session_live_bar.rs`) is a metal strip `LIVE_BAR_HEIGHT` (28) high at scale 1, at `frame::live_bar_top`, right
  above the info line, under the footer's problem bands; `footer_top` is that much higher, so every view is 28 px
  shorter and the smallest window 28 px taller. Its card holds one row: Perform's LED before LIVE, the twelve
  triggers in three groups of four (`TRIGGER_GROUPS`, was `TRIGGER_ROWS`), the VAR macro as a slider (was a knob)
  and Evolve's LED at the right end; in the song view, the SONG badge, ARRANGE and its twelve buttons in one row.
  Ids, commands and keys are unchanged. Toasts stand above the live bar (`toast_bottom`).

One logo (UI-12); no snapshot changed:

- The menu bar draws no logo (`menu::logo_rect` and `menu::draw_logo` are gone). `Canvas::draw_image_scaled`
  shrinks it by averaging the source pixels each drawn pixel covers, weighted by opacity, without allocating.

- The grid's lane draws no logo: `Layout::lane_logo_rect`, `LANE_LOGO_HEIGHT`, `LANE_LOGO_GAP` and
  `Canvas::draw_image_fit` (nearest sampling) are gone. `lane_height()` became the constant `MIN_LANE` (62 at scale 1, unchanged): the
  bars keep their smallest height, and the track's name and the list sit left of them. The piano roll's lane and
  `min_window_size` are unchanged.
- The synth editor draws no logo right of its preset bar (`logo_place`, `SynthLayout::head`, `Bar::right` are gone)
  and has no emblem card (`EMBLEM_GROUP`, `image::EMBLEM`; `build.rs` no longer decodes `assets/images/logo.png`):
  the master is the last card and its row fills to the right edge. Controls, ids and sound are unchanged.

List filter and pattern selector (UI-09); no snapshot changed:

- A letter typed in an open list filters it (`Dropdown::type_char`, `panel/dropdown/filter.rs`) instead of jumping
  to the next line starting with it; Backspace and Escape take the filter off before they go back or close. A list
  keeps its rows while filtered. A menu given search lines (`with_search`: the PATTERN list, the instrument and
  synth preset menus) swaps them in while a filter is typed.
- The pattern card's second row is `[20, 20, 36, 36, 48]`: ◄ and ► (`PreviousPattern`, `NextPattern`) before NEW,
  DUP and INFO, same width as before. The PATTERN menus mark the pattern playing (`with_marked`).

One channel per message (UI-08); no snapshot changed:

- A message is shown in a toast only, for `FLASH` (2 s, was 1 s); the footer's line shows the help, never the
  message, while toasts are on.
  With toasts off (View > Toasts), the footer shows the message for `MESSAGE_SHOWN` (4 s), as before.

Pattern groove (UI-05); no snapshot changed:

- A pattern has a groove and an amount (`groove`, `grooveAmount` in its JSON, written only when set), which the
  header's GENERATE card sets (groove list, GRV knob). A track plays it unless it has a groove of its own: a
  track's `groove` is now optional, absent meaning the pattern's. A file's track with a groove written keeps it as
  its own; one with none, or an old straight `swingResolution`, plays the pattern's, straight in those files.
- The track's groove list starts with *Pattern*. Its Amount shows the amount the track plays; moved on a track
  that plays the pattern's groove, it makes that groove the track's own (`Editor::update_track`).
- The generators set a swing as the track's own only when the style swings; otherwise the track plays the
  pattern's groove (it was straight of its own). Style learning reads the groove each drum track plays.
- New groove presets: Pushed, Ghost notes, Funk 16th, House 16th, Samba, Loose, Drunk.
- MCP: `setPatternGroove`; `loadPattern` answers the pattern's `groove` and `grooveAmount`.

Grid (clicks as in the piano roll); no snapshot changed:

- A click on an empty step adds a note and selects it; on a note it selects it, a double-click deletes it, a drag
  moves it in time or across tracks. A drag from an empty step draws a zone. A click no longer removes a step's notes.
- Enter at the cursor adds or selects, and deletes the note already selected; Delete removes the zone's notes, else
  the selected note, else the step's.
- Notes stacked on a step are drawn side by side. Rows that do not fit at their smallest height scroll. The lane
  names its track and is 12 px (per scale unit) taller. A step's menu adds chords.
- A zone, in the grid and the piano roll, moves its notes by its corner icon and is resized by its edges.
- The notes of a zone dragged, and a note dragged on the grid, are drawn where they would go while the drag is held.
- REC is in the header in pattern mode too (record notes).

Song panel:

- A song keeps the order of its rows (`rowOrder`, written only once a row is moved); moving a row no longer
  reorders the library's patterns; the sound assignments (KIT card, Shift+H, J, K) change every pattern of the
  song. No snapshot changed.
- Opening the song panel (F3, the header's SONG view) only shows it: it no longer chooses the song mode, so a
  pattern playing plays on and Space still plays the pattern; the PATT/SONG switch alone chooses the mode. The
  VIEW card has a SONG button of its own. No snapshot changed.
- Ctrl+L and Play > Loop / Clear the loop act on the loop of what the mode plays: the pattern's in pattern mode,
  even with the song panel open (they acted on the song's there), the song's in song mode. The song panel's LOOP
  and CLEAR buttons and its ruler's menu act on the song's loop, the grid's and the roll's ruler menu on the
  pattern's, whatever the mode. Play > Loop the song is now Play > Loop, enabled without a song. No snapshot
  changed.

Sound fixes of the review:

- A song loops on its loop length as it is, fractional (`Song::length_measures` no longer floors it), for the sound,
  the screen and the exports alike, and a fractional `loopMeasures` loads as it was saved: a song ending on a clip of
  3 beats plays it. This rewrote `edge_library_rust.json`, by its `--ignored` test (`loopMeasures` 7.9 where it
  said 7).
- Two clips of one pattern draw their notes apart: the song's cache of drawn hits is keyed by clip, not by pattern.
  No snapshot changed.
- A track delay of less than a frame reads the last frame written, not the oldest of the line (an echo of 2 s).
  No snapshot changed.
- A note without lock puts back the filter and the reverb the lock of the note before switched on, and a note's lock
  holds over the track's LFOs and the song's lanes until the next note. No snapshot changed.
- The synth's filter envelope starts its decay in the step that ends its attack: no one-sample peak with a decay
  of 0. This rewrote `synth_renders.bin`, by its `--ignored` test (`CHH_SYNTH` within 6e-5, `busy_18` and
  `busy_25` more).
- A synth note released at time 0 is released (`release_time` is an `Option`).
- A synth note's velocity is clamped to 0–1 for its level as it was for its filter.
- The synth's filter Q goes to 24 in the sound as on its knobs (`SYNTH_MAX_Q`); it stopped at 20. No snapshot
  changed.
- The Groove lane's value is a groove amount on every track, shown as the track's Amount knob shows it ("0.33",
  not "0.33 beat"); on a straight track it plays the swing of `Groove::swing(2)`, as before.
- The exports keep the returns set in the mixer after a kit changes.
- An edit made before the engine takes a Play is heard in the first pass: the waiting Play is built again.
- `normalizeKit` (and Normalize kit) brings the samples to −3 dB, the kits' peak (`KIT_PEAK_DB`), not 0 dB.

Types for choices (review):

- The legacy `_toolbarAuto` flag of a track is read as `autoMode` and never written again. This rewrote
  `generators_rust.txt`, by its `--ignored` test (`_toolbarAuto` dropped, or `_toolbarAuto:true` made
  `autoMode:true`).
- A track's or a synth preset's `filterSlope` is read as the nearer of 12 and 24 dB/oct (18 and up is 24), and
  written as 12 or 24. A track's `autoDensity` below 0 is "auto" (written -1); its `composeSeed` is 0 (none) to
  9999. A pattern's macros (`energy`, `complexity`, `variation`) are written only when they are not neutral.
- A note's `arpDirection` that is none of up, down, updown, random is reported as an issue and left out, no longer
  kept as text.
- The pattern setters of the `Editor` (`set_pattern_beat_count`, `set_pattern_tags`,
  `set_pattern_description`) say whether the pattern changed, not whether it exists; the length of a pattern
  that does not exist is refused.
- Lock track (Generate menu) locks the focused track only, as its menu entry says, no longer track 0 when none is
  focused.
- No snapshot changed but `generators_rust.txt`; the audio snapshots match.

Synth editor and presets (review); no snapshot changed:

- A control that switches a route on (an LFO, the mod envelope touched with nowhere to go) takes the first line of the
  matrix in use by neither a source nor a target, the free line the editor lists: a target chosen there, its source
  still off, is kept, and a line without keys is free.
- Turning the envelope back on writes no `_resetEnv` (nothing read it); a preset that holds one loses it when opened.
- The filter curve's LFO band is the range the LFOs sweep around the cutoff set: it stays put as they move, and the
  routes of an LFO add up (two at 0.5 sweep a full swing).
- The scope plays as the voice does: its saturation is the voice's first stage (`dsp::synth::saturate`, the drive held to 0–1 and
  moved by the LFOs), its FM the voice's routings, the algorithm rounded (2.6 is 3); a value the preset lacks plays
  as the voice plays it (an oscillator without a gain is silent, the master at 0.8), and a top-level `drive` is not
  read. The filter curve takes the voice's fallbacks too (1000 Hz, Q 0.7, 12 dB/oct).
- A bypassed pitch envelope keeps its amount in the patch; the voice skips it, as before. A note's ratio, velocity or
  pan that is not a number plays as its fallback (1, 0, 0), not as NaN.
- The texts say "synth preset(s)" where they said "synth sound(s)", and "No synth presets loaded" everywhere.

UI interaction (review); no snapshot changed:

- A knob, a slider, a fader and a stepper keep one step grid, from their minimum, whatever the gesture (drag, fine
  drag, key, wheel, typed number, click on a slider): the filter's Q (0.707, step 0.01) goes 0.717, 0.727… where a
  drag or a key gave 0.72. The value is on the grid without float noise (0.141, not 0.14100000000000001), and a
  typed tie rounds up the grid (-0.5 on −24–24 by 1 gives 0, not −1). The tables of `control.rs` were rewritten.
- A value too long for its 8 characters is rounded, not cut: 12345.678 shows "12345.68", "+12345.7 st"; a whole
  number keeps all its digits.
- The pattern ruler's step dots fall on the tick of their notes (rounded) at 5 or 7 steps per beat.
- The touchpad and a fine wheel scroll by what their deltas add up to: a slow swipe scrolls.
- A letter in a menu skips greyed-out commands and matches in any case; one in the file picker jumps to a drive.
- An arpeggio written as a list shows its range and scale in the note editor, as in its tooltip.

The generation (review):

- The variation of a loop adds one note at most on a step: an anticipation, a double and a ghost may aim at the
  same one. A pitch snapped to the scale (Scale Lock) is the nearest pitch of the scale within ±`pitch_range`, below
  the root too (-1 is B in C major), not a degree mirrored above the range. This rewrote 8 lines of
  `flat_notes_rust.txt`, by its `--ignored` test: the budget an add left unused went to a velocity change.
- The generators draw from an `Rng` (`&mut Rng`, no closure): `Rng::pick` draws an item where an index was drawn
  by hand from `next_f64`, and `generators.rs` seeds an `Rng` where it seeded a mulberry32 stream; its lines no longer
  count the draws. This rewrote `generators_rust.txt`, by its `--ignored` test.
- A track name the family rules do not know but the instrument catalog says plays notes (STRINGS, BRASS, GUITAR…)
  is melodic: it plays the chords' line, not a drum line.
- A learned style's swing counts only the drum grooves that are a swing; a laid-back groove counts as none.

Transport and song (review):

- `Editor::repeat_song_clip` (and `repeat_pattern_at_measure`) places the copy at `ceil(start + length)`, not the
  floor: a clip never lands on itself. The tests of the editor and of the song menu that said otherwise were changed.
- `Editor::remove_song` keeps the song selected when another one before it is removed.
- The loop and the play cursor of a pattern (`Transport`) hold its id, not its index; `Controller::move_pattern`
  and `Controller::remove_song` keep what plays the same item (`controller/library_order.rs`).

One command, one undo step (review):

- `Editor::compact_pattern` is one undo step (it was one per track); the property test `compacting_keeps_what_plays`
  checks one step.
- `Editor::delete_note` takes the note's index, not its beat, step and pitch: of two notes alike, the one asked for
  goes.
- `Editor::add_chord` and `Editor::write_progression` write a chord or a progression as one undo step; the chords
  (`composition::Chord`) are in `logic`, and the progressions are made of them.
- A lane made by a control recording on it is part of the gesture's undo step
  (`Editor::add_automation_lane_coalesced`).

The piano roll has a lane under its scroll bar, the same setting and height as the grid's lane (`editors.lane`,
`chrome.lane_height`): a bar per note of its track, side by side when several notes share a step. A press or a drag
sets the note of the bar under the pointer (the grid's lane sets every note of the step), as one undo step, and the
right button opens the lane's menu. A drag of the strip above it sets the lane's height, shared with the grid. The
grid's lane also splits a step's bar per note. No snapshot changed.

A MIDI file's import counts as cut short only the events that start in the file and end past it: the events read
past the end of a track declared longer than the file (no byte of theirs is in it) are no longer counted. The events
read are the same. This rewrote one line of `midi_rust.txt`, by its `--ignored` test: `truncated.mid` says "1
event(s) cut short" where it said 4.

Single sources in `core` (review); no snapshot changed:

- The grid, the piano roll and their lanes count a track's steps per beat as it plays (`Track::steps_per_beat`, at
  least 1): a track of a file at 12 steps per beat is drawn at 12, where the views stopped at 8.
- `step_to_beat` gives a step before the first beat back as beat and step (`-1` at 4 steps a beat is beat −1,
  step 3, tick −24), `rem_euclid` where it was `%`.
- A strip switch (filter, reverb, echo, echo mono in) is on from 0.5, as the UI and the lanes say; it was on above it.
- The MCP answer of a clip (`addPatternToSong`, `repeatClip`) gives `patternName`, as the song's clips do.
- The modals' help ends with "Esc: leave" (Preferences said "leave as it was", the controls "close").

MIDI fixes of the review:

- A pattern's MIDI export writes its time signature from its beats (`beat_count`): a measure of 3/4 for 3 beats,
  5/4 for 5, 4/4 for a multiple of 4; it always wrote 4/4. This rewrote four lines of `midi_rust.txt`, by its
  `--ignored` test: one byte of the signature event of `case-grid3` (3/4) and of `midi-solo` (2/4).
- The MIDI export gives the tracks in auto mode their new lines loop after loop, as the WAV export does
  (`midi::export` takes the same `before_pass` hook), and draws with the seed of the exports. No snapshot changed.
- The MIDI import reads the notes and programs of track 0 of a format 1 file, the tempo track by custom only. No
  snapshot changed.
- The MIDI import gives a drum key no instrument is found for, beside keys that have one, the first catalog
  instrument not used yet, at pitch 0, as it does a whole channel with no instrument; it dropped those notes
  unsaid. No snapshot changed.
- Closing the MIDI output (another port, the app leaving) sends the note-offs still waiting, then "All Notes Off"
  on the 16 channels. Without a sound output running, the MIDI notes received are not queued for it: they no
  longer play all at once when one starts, nor are reported as lost. No snapshot changed.

A track's swing is a groove (`ordrumbox-core/src/groove.rs`): a table, repeated over the steps of each beat, of a delay
in beats and a velocity for each step, scaled by `grooveAmount`; the swing is its table `[0, 1, 0…]`. The track keys
`swingAmount` and `swingResolution` are read (the first as an alias of `grooveAmount`, the second as `Groove::swing`)
and never written; the Swing lane is the Groove lane (`swing` is still read). A style's swing sets a swing groove only
while its amount is above 0, and a track with a groove of its own is left as it is by the generation. The sound of a
swing is the same: no audio snapshot changed. The files that hold a track got `grooveAmount` and `groove` in place of
`swingAmount` and `swingResolution` (a style's track no longer carries `swingResolution` with no swing): this rewrote
`library_rust.json`, `edge_library_rust.json`, `compose_rust.txt` and `generators_rust.txt`, by their `--ignored` tests.

Loading says more of what it cannot read (`Issue`s, `AGENTS.md` "Errors"); a value read from a sound file is
unchanged, but for the scales. Newly reported, the default kept: a library's `info` or `patterns` of the wrong type;
a project's `selectedPattern` or `selectedSong` that is not a whole number from 0 (a fraction used to be cut,
a negative to become 0 unsaid); a song clip's `startMeasure` or `measureCount` that is not a number, a negative
start or a count of 0 or less; a pattern `id` that is not text; arpeggio intervals that are not numbers, or an
`intervals` that is not a list (`arp::problem`: the arpeggio plays as before); a kit with no `samples` list, and
a sample's values of the wrong type (`kits.json` and mapping files: the message of Load and Import says the
first); a synth preset, a group of one or a value of a group no patch can read (`SynthPresets::issues`, at
start). `scales.json` has one reader, `ScaleList::from_json`, and `Scales` is built from its list: a scale whose
`scaleSteps` is not a list of whole numbers is not used (the note editor's arpeggio scales used to read a
non-number as 0), and is said at start. An MCP `createSynthPreset` from a preset that is not an object is refused
(it used to start from nothing). `tests/library.rs` (core) expects one more line, the clip of `edge_library.json`
that starts at −3; `tests/flat_notes.rs` (core) expects the issue of the `"x"` interval of `engine_cases.json`.
No snapshot changed.

A MIDI import says what the file did not hold whole: the message counts the events cut short by the end of the
file and the data bytes with no running status, which are skipped (they used to be read as a note of status 0, which
nothing played). `midi_rust.txt` rewrote one line, the message of `truncated.mid`; its events and patterns are
unchanged.

The synth editor's cards are laid out alike (`synth_cells.rs`): the power LED on the left, then the title, then
the controls in one row, each over its label. A card is as small as what it holds, and the cards follow each other
left to right (an oscillator strip on a row of its own). The filter types (both filters) and the FM algorithm,
which were buttons in a card's title, are spins; a card's spins are four characters wide (the noise modes and
the filter slopes have labels that fit: `Wht`, `Long`, `Shrt`, `12dB`, `24dB`). The matrix keeps its wider lists.
The pitch envelope's card has a power LED: a preset's `bypassPitchEnv` (new, read only when true) plays it with no
swing, its decay kept. A preset without it plays as before. No snapshot changed.

The synth editor shows the master card last, after the matrix, and no longer draws the pills of the modules in
use under the cards (`synth_model::modules` is gone); the cards take the room they left. The master card holds
the volume only: the sub-oscillator is a knob of VCO1's strip, the filter envelope's amount a knob of the filter's
card (the Filter Env card is gone: its times were the envelope's; `BORROWED_FIELDS`, `synth_model.rs`). The
second LFO's card is titled LFO2 (it read `lfo2`). Knobs that only say their value in their tooltip (the
oscillators' strips) are 44 px wide, not 64, and a strip's title 48, not 64, so that the cards fit the smallest
window.

The pitch punch is gone (`SynthPatch::pitch_punch`, `LfoTarget::PitchPunch`): it did what the pitch envelope
does. A preset's `pitchPunch` is read as its pitch envelope, an amount of 24 semitones at 1 (to a hundredth) and a
decay of 0.14 s, when that envelope has no amount; otherwise it is dropped; a matrix line on `pitchPunch` moves
`pitchEnv.amount` at the same amount (`legacy_modulation.rs`). The 29 factory presets that set one sound
different, the 11 with a pitch envelope of their own lose it.

Each oscillator has a power flag, `bypassVco1` to `bypassVco3` (read only when true): switched off, it is not
heard and modulates nothing (FM, VCO2's ring, VCO1's sub-oscillator), whatever the matrix does
(`SynthBypass::osc`). Its power button sets the flag and keeps the gain; before, it set the gain to 0 (keeping it
in `_savedGain`), which left the oscillator modulating in FM. A card shows off when its oscillator is silent and
modulates nothing, or for an LFO at 0 Hz; turning it on gives it a gain (the one kept in `_savedGain`, else 1 for
VCO1 and 0.5 for the others) or a rate of 1 Hz. No factory preset sets a flag: their sound is unchanged by it.

An oscillator has semitones on top of its octave, `vcoN.semitone` (−12 to +12, a spin of its strip, written once
set). The envelopes reach 2 s of attack and 4 s of decay and release (they stopped at 0.5, 1 and 0.5 s, which
cut the pads and pianos of the factory presets that ask for more), on logarithmic knobs from 1 ms; the LFOs reach
100 Hz (5, which the knob could not pass while presets asked for up to 70). A pulse width under another wave than
the square, and the noise's rate in white noise, are greyed out (`synth_model::is_inert`). The FM algorithm's spin
shows its routing (`2→1`…`2↔1`, spelled out in its tooltip), not 1 to 5.

These rewrote `synth_renders.bin` (dsp: its cases lost their punch, two matrix lines on it moved to the pitch
envelope), `mapping_rust.txt`, `pattern_renders.bin` (`synth_and_effects` plays `BASS0`, which had a punch) and
`synth_editor_rust.txt` (engine). The effect renders are unchanged.

A double-click on a track's name in the grid opens the piano roll on that track (`press_track_name`,
`session_grid.rs`); a single press still selects the track and may drag it. No snapshot changed.

Tracks can send to two shared returns, a tape echo and a spring reverb (`ordrumbox-dsp/src/returns.rs`,
`ordrumbox-engine/src/engine/returns.rs`): `echoSend` and `reverbSend`, 0 by default, taken after the strip's volume
and pan; each return is a `Strip` with a `dry` level of 0 (a new strip setting, 1 by default: the strips play as
before). The returns' settings are `settings.returns` (`ReturnSettings`), the echo's time in beats at the tempo of the
pass playing. With every send at 0 the returns stay silent: no snapshot changed. The MIDI controls list has the echo's
feedback after the master volume, then six controls a track (`session_scenarios/midi_in.rs` moved its indices).
The sends, the returns and the master bus are set in a main view of their own, the mixer (F12, View > Mixer, the
**MIX** button: `mixer.rs`, `session_mixer.rs`): a strip a track (sends, pan, mute, solo, a fader and a meter),
the echo's and the reverb's, the master's. It replaces the master strip along the bottom of the window (gone,
with View > Master and its Echo page) and keeps the track editor at 455 (`TRACK_EDITOR_HEIGHT`): at scale 1 the
smallest window is 64 pixels shorter (the strip) and 38 wider (the MIX button). A fader is a new control style
(`Style::Fader`); the master's low and high cut are knobs, no longer sliders. In a plugin the mixer shows the track
strips only: the host mixes and the returns and the master play at their defaults, as before.

Choosing an effect's type (its screen's list or its ◄ ► arrows) switches the effect on, as it already did for
the filter and an LFO's wave: a reverb or a delay without an amount goes on at its `on_value`, one without a
type (`none`) at the type chosen. The type arrows of a reverb or a delay that was off used to leave it off.
Scenario tests only (`session_scenarios/cartridges.rs`); no snapshot changed.

An LFO knob shows what the LFO plays for a setting its object lacks or holds as a numeric string
(`lfo::setting`: `freq` and `max` 1, `min` and `phase` 0), where it showed NaN. The synth cartridge's
screen no longer panics on the wheel or an arrow key with no preset loaded. No snapshot changed.

A synth note is 3 dB quieter: its level (`peak_velocity`, `synth_preset.rs`) is trimmed by `SYNTH_TRIM`,
−3 dB, the peak a kit sample is normalised to, so a synth at full velocity peaks where a sample does instead
of 3 dB above it. Presets and patterns are unchanged. This rewrote `mapping_rust.txt` (engine: the `velocity` of
each `synth` line, ×0.708, nothing else) and `pattern_renders.bin` (engine); `synth_renders.bin` (dsp) renders
patches directly and is unchanged.

The synth has three chip controls, read from a preset when present and written only once set (like
`filter.slope`): `vco1`..`vco3` `width` (the pulse width of a square wave, 0.5 the plain square) and, in
`noise`, `mode` (`white`, `long`, `short`: the 15- and 7-bit shift registers of an 8-bit console) and `rate`
(its clock, Hz). A preset without them plays as before: the audio snapshots are unchanged. The factory presets
`CHIP_*` use them; `vco1`..`vco3` `width` and `noise.rate` are also LFO and matrix targets (`vcoN.width`, `noise.rate`,
after the others in `LfoTarget::ALL`, so no code moved), which rewrote `synth_editor_rust.txt` (engine: more targets
in the LFO lines; the audio renders are unchanged). Their names keep them out of the auto-assign, so no row of `assign_tests/data.rs` changed.

The matrix is the only routing of the synth: an LFO and the modulation envelope have no target of their own
any more. The LFO card keeps wave, rate and sync, the ModEnv card its four times (`SynthLfo` loses `target` and
`depth`; `SynthPatch` loses `mod_env_target`, `mod_env_depth` and `ModEnvTarget`). What the modulation
envelope moved by itself is four targets of the matrix, after the others in `LfoTarget::ALL`: `filter.open`
(towards the top of the filter), `pitch` (the three oscillators, an octave at 1), `fm.boost` (FM × (1 + value))
and `shape` (gains towards 1). They are worked out where they are used, from the sources of that very sample
(`modulation::Late`), so that they read the modulation envelope as it is, as the envelope's target did. The
matrix has eleven lines (`MATRIX_SIZE`): an older preset's eight, its two LFO targets and its envelope's always
fit. `LfoTarget` is one control each: it loses `Filter`, the twin of `FilterFreq`, and `Osc1`..`Osc3` (1000
cents on the slot of `OscNDetune`). An older preset is read as today's (`synth_preset/legacy_modulation.rs`),
with the same sound: `FLT` as `filter.freq`, `VCO1`..`VCO3` as `vcoN.octave` with the depth or amount
×1000/1200; each LFO's target and depth as a line `lfoN` → target at that depth, and `modEnvelope.target` as
a line `modEnv` → its target at 1, on the first free lines. The editor and the MCP tools upgrade a preset as
they open it, so it is saved so; a target with no free line (a hand-made file only) is not played and is
reported at start (`SynthPresets::issues`). The factory presets were rewritten so (19 LFO targets and 2
envelope targets moved to the matrix). An LFO touched with nowhere to go takes a free line onto `filter.freq`
at 0.5, the modulation envelope one onto `filter.open` at 1; the editor's knobs and filter curve follow the
LFO lines of the matrix. The audio snapshots are unchanged; this rewrote `mapping_rust.txt` (engine: the LFO
lines give wave and rate, then the lines of the matrix in use) and `synth_editor_rust.txt` (engine: an LFO's
value without a target, the new targets, and eleven lines in the drafts).

The synth has a pitch envelope and two links from oscillator 1 to oscillator 2
(`ordrumbox-dsp/src/synth/pitch_env.rs`, `cross_mod.rs`). `pitchEnv` (`amount`, −48 to 48 semitones, and
`decay`, 5 ms to 1 s, the time to fall to a hundredth) is a group of the editor's defaults (an ENV-tab card);
`vco2` `ring` (0–1) and `sync` (`off`, `vco1`) are written only once set, like `width`. `pitchEnv.amount`,
`pitchEnv.decay` and `vco2.ring` are LFO and matrix targets, after the others in `LfoTarget::ALL`. A preset
without them plays as before: the audio snapshots are unchanged. This rewrote `synth_editor_rust.txt` (engine: the
`pitchEnv` group in each hydrated preset and its card, the three targets in the LFO lines).

The factory presets whose modulation envelope swept the pitch (attack of 5 ms at most: the kicks, toms and
electronic snares of `TR808_*`, `TR909_*`, `TR606_*`, `SDS_*`, `TRAP_*`, `MIN_*`, `PUNCH_*`, `CHIP_*` and
`KICK_SYNTH`) use the pitch envelope instead: 12 semitones, a decay of 1.37 × the old one (the same time to fall
to half the sweep; the curve is exponential, not cubic), and the modulation envelope's target is `off`.
`LAT_CUICA`, whose sweep rises first, keeps its modulation envelope. The kicks and toms also get a matrix line
velocity → `pitchEnv.amount` (0.1): 10 semitones and the line give 12 at a velocity of 0.8, more on a harder hit.
`LAT_COWBELL` and `COWBELL_SYNTH` have `vco2.ring` at 0.35. On the cymbals, ring modulation changed nothing
the probe measures (their noise and band-pass make the sound), so they are as they were. The kit samples rendered
from these presets (26 files of `808_like`, `909_like`, `606_like`, `simmons_like`, `trap_808`, `minimal`,
`punch_synth`, `8bits`, `latin_perc`) were rendered again with the recipe of "Kits rendered by the synth", cut to
their former length; the same recipe gives the former files back, bit for bit, from the former presets. Their
note stays within a third of a semitone, their decay within 6 ms and their level within 0.7 dB; the measured
sweep differs by its curve (`ordrumbox-probe compare`). No snapshot changed.

The factory preset `SYNTHLEAD_SYNC` is a hard-sync lead: `vco2` a sawtooth an octave up, synced to `vco1`,
swept 7 semitones down at each note by the modulation envelope through the matrix (whose own target is `off`),
brighter with the velocity, drifting with LFO1. Added last, it is the second `SYNTHLEAD` the auto-assign picks
(after `SYNTHLEAD_SAW`, in place of `SYNTHLEAD_SUPERSAW`), so the `SYNTHLEAD` rows of `assign_tests/data.rs`
were rewritten.

The synth editor has a `matrix` group (`source1`..`source8`, `target1`..`target8`,
`amount1`..`amount8`) in its defaults, so a hydrated preset holds it and the editor has a
Matrix card. This rewrote `synth_editor_rust.txt` (engine); the audio renders are unchanged,
a preset whose lines are all `off` adds nothing to any control.

Four factory presets use the matrix (`BASS_TOUCH`, `BASS_WOBBLE`, `SYNTHPAD_DRIFT`, `PIANO_KEYBELL`). They
sort last in their families, so the auto-assign picks them as the last candidate of `BASS`, `SYNTHPAD`
and `PIANO` tracks: those rows of `assign_tests/data.rs` were rewritten.

The synth editor has a `unison` group (`count`, `detune`, `spread`) in its defaults, so a
hydrated preset holds it and the OSC tab has a Unison card. This rewrote
`synth_editor_rust.txt` (engine); the audio renders are unchanged, a preset without the
group has one layer. The factory preset `SYNTHLEAD_SUPERSAW` is the second `SYNTHLEAD` the
auto-assign picks, so the `SYNTHLEAD` rows of `assign_tests/data.rs` were rewritten.

A MIDI file's import now reads note lengths: a note lasts until the note-off
its file pairs it with (first in first out on its key, a velocity-0 note-on
counts as an off), written as `lengthSteps` to 2 decimals; a note with no
note-off plays one step, as before. This rewrote `midi_rust.txt` (logic).

The state-variable filter of the synth voice and of the channel strip is now the
textbook one. Its highpass (and so its notch) used to let some of the bandpass
through, more of it the higher the cutoff: a highpass now sounds a little thinner
and quieter (the synth presets `SN`, `CHH_SYNTH` and `OHH_SYNTH` lose up to 1 dB).
A synth cutoff moved by an LFO or an envelope now stops at 20 kHz like one that is
not; it used to reach 0.45 × the sample rate. This rewrote `synth_renders.bin` and
`effect_renders.bin` (dsp).

The triangle LFO now stays between its min and max, starting at min like the
sine; it used to swing over twice that range. This rewrote `synth_renders.bin`
(dsp), `mapping_rust.txt` and `synth_editor_rust.txt` (engine) and
`midi_rust.txt` (logic).

A track's delay is now set up (time, mode, feedback) even when its amount is 0, and
the strip has a `reverb_on` and a `delay_on` flag (0 for the `none` types), so that a
plugin host can raise an effect the pattern leaves silent. This rewrote
`mapping_rust.txt` (engine); the audio renders are unchanged.

A retrigger now fades: a note's `retriggerFade` (0–1, 0.6 by default, the Fade slider of
the note editor's Retrigger tab) lowers each repeat's velocity by `fade × i / count`, so
at 1 the repeats step down towards silence and at 0 they all play at the note's
velocity. Arpeggio notes and euclidean fills do not fade. Saved notes without the key
take 0.6. This rewrote `flat_notes_rust.txt` (core) and `midi_rust.txt` (logic).

A MIDI file's sysex events (`F0`/`F7`) are now skipped by their length; they used
to be read as two-byte events, which shifted every later event of the track (a GM
reset at the start moved the notes after it, or lost them). The program changes of
a format 0 file, all in its one track, are now read. An instrument that already has
a track gets another, numbered (`PERC 2`, `BASS 2`), where its notes used to be
dropped; a channel left with no instrument is named in the import message. This
rewrote `midi_rust.txt` (logic).

A track with auto-assign on now plays the synth preset of its name (`CLAP_SYNTH`,
`COWBELL_SYNTH`, `BASS_FM`…) when the selected kit has neither its instrument nor a
variant of it, where it used to borrow the sample of another kit; another kit's sample
is taken only when no preset has its name. A variant in the kit (its tom for a `HI_TOM`
track) is kept before both. This rewrote the table of `ordrumbox-ui/src/assign_tests/data.rs`.

The strip's compressor has two cases of its own, `comp` and `comp_parallel`, added
after `delay_pingpong` to `effect_renders.bin` (dsp); the other cases are unchanged.

The per-track sidechain (`Strip::process`'s `key`, `Pass::keys`) changes no snapshot: a
track with no key and no `duckAmount` renders as before.

The whole chain has a snapshot of its own, `pattern_renders.bin` (engine): hand-written
patterns and a song rendered as the WAV export does, from the notes to the master bus.
It is new: no other snapshot changed.

A song's loop of less than one measure in a file (`"loopMeasures": 0.5`) is now no loop;
it used to be read as a loop of 0 measures, which played as none but was saved as `0`
and dropped by the save after. No snapshot changed.

A file's numbers are bounded when it loads. A setting past ±1e9 is reported and takes its
default. So is a length past what a file may hold: 1024 beats for a pattern or a track,
96 steps a beat, 98304 steps for a loop, beat 1024 and step 98304 for a note's place
(either side of 0), 64 hits for a retrigger. A song's clip that ends past measure 10000
is left out and reported, a loop past it is no loop. A synth preset's levels (master
volume, oscillator and sub gains, noise mix) are brought inside 0–1, the range of their
controls. These used to be taken as written: a track of a billion beats ran out of
memory, a level of 1e308 played samples that were not numbers. No snapshot changed.

The keys change: Ctrl+- / Ctrl+= (and the keypad's) zoom, as everywhere else, where
they used to change the pattern's length — the length has no key any more, the Song
panel and the menus change it. The letters that change every track (B, C, D, G, H, J,
K, V, X) now want Shift, as G H J K already did; S alone solos and M alone mutes the
track under the cursor, and Ctrl+1–7 run what F1–F7 do. The arrows that nudge a
selected note are up / down the pitch and left / right one step in time (they used to be
up / down the velocity and left / right the pitch). On macOS the menus show
Cmd+ (the key that runs them), redo is Cmd+Shift+Z, and export MIDI needs Shift
(Cmd+M minimizes the window). No snapshot changed; the unit tests of the keys and
the drags were rewritten with them.

Transport, selection and window keys. Shift+arrows in the grid now grow a zone from the
cursor; nudging the selected note (pitch, one step in time) moved to Alt+arrows, in a plugin
too. Ctrl+A selects the whole pattern, Ctrl+click on a step takes it into the zone, Ctrl+W
quits, F11 is full screen, F8 taps the tempo, F9 is the metronome, Ctrl+R records, Home and the
keypad's Enter rewind (the kit editor keeps its Enter). A song stopped keeps its place: the
cursor goes to the measure it was in, so Space goes on from there where it used to start over
from the cursor set by hand. A song's loop (Shift+click on the ruler) is made in the controller
(`Controller::set_song_loop`): a pass keeps the sequence number the engine counts and holds the
measure of the loop. A pattern's loop and play cursor (the rulers of the grid and of the piano roll) are
made the same way (`Controller::set_pattern_loop`, `Controller::seek_pattern`): a pass is built whole, then cut
to its ticks (`controller/pattern_loop.rs`), and `Pass::offset_ticks` says where in the pattern it starts, which
`Controller::pattern_tick` and the playheads read. The metronome is built into the passes (`ordrumbox-engine/src/metronome.rs`),
a synth click on a strip after the tracks' (none when the pattern has 64 tracks). The output
device is a setting (`audioDevice`) read by `ordrumbox-app` each time it starts the sound; Edit >
Preferences (`session_prefs.rs`) chooses it, and a new one reloads the session. The MIDI input
(`midiInput`, `ordrumbox-app/src/midi.rs`, `midir`) is opened by the program, which feeds the notes to
the audio callback through a lock-free ring (`AudioSide::trigger`, the same path as a plugin host's
MIDI) and to the UI thread through a channel, where `Session::midi_note` writes them when recording.
`Controller::set_live_midi` makes the controller post the pattern's key map without a host. No snapshot changed: the passes of a song without a loop or a
metronome are built as before.

The app's MIDI also goes out, and a clock comes in. Output (`midiOutput`, `midiClockOut`;
`ordrumbox-app/src/midi_out.rs`): after each chunk the callback takes the engine's notes
(`take_notes`, which a plugin already sends) and clock (`Engine::set_clock_out`, `take_clock`,
`engine/clock_out.rs`: 24 pulses a beat at the pass's frames, Start or Position + Continue on
`Engine::play`, Stop on `stop`, none under a plugin) and writes them, with their offset, to a ring;
a thread reads it every half millisecond, holds each message until its time and sends it. The
device's latency is not compensated. Input clock (`midiClockIn`, `midi_sync.rs`): the MIDI thread
feeds `ClockFollower` (`ordrumbox-engine/src/clock_in.rs`, a pure state machine, tested without a
port), the callback asks it for a `HostTransport` and calls `render_synced`, so the transport follows
a MIDI clock exactly as it follows a plugin host: the controller posts a cue while stopped, plays
at the tempo (a tenth of a beat a minute, with hysteresis, so jitter does not rebuild the passes)
and seeks past 32 frames of drift. `Session::set_clock_follow` and `Ui::idle` keep `update` running
while it follows; `Controller::leave_host` gives the library's tempo back when it stops.
The knobs (`ordrumbox-engine/src/controls.rs`, `ordrumbox-ui/src/session_controls.rs`, the
`midiControls` setting) make a `HostMix` the controller posts (`Controller::set_live_mix`): the
engine's host path, so no pass is rebuilt and nothing is an undo step. No snapshot changed: the
engine sends no clock unless asked, and `AudioSide::render` now sets the block it takes MIDI
from, as `render_synced` did.

A note has a length and a shift. `lengthSteps` (1 by default, in steps of its track, may be a
fraction) is how long it is held: a synth note before its release, the MIDI note the plugin
sends, the note a MIDI export writes; a sample plays to its own end. `shiftSteps` (0 by
default, half a step either way) moves the note and its repeats off the grid, in the hits
themselves (`expand_hits`), so every reader of the hits gets it. A MIDI note sent or exported
used to last a 16th whatever the track's grid; it now lasts a step of its track, so the notes
of tracks that are not 4 steps a beat changed length. This rewrote the export lines of
`midi_rust.txt` (logic); the audio renders and `flat_notes_rust.txt` are unchanged. The note
editor has a Timing tab (Length, Shift), the lane two more settings (LENGTH, SHIFT, its tabs
now in two columns), the piano roll draws a note as wide as it is long and its right edge
drags (`session_roll_length.rs`); Play > Record off the grid keeps a recorded note's timing as
its shift (off by default). A MIDI import reads no shift.

A note has parameter locks: `filterLock` (0–1, 20 Hz to 20 kHz by octaves), `reverbLock` and
`delayLock` (0–1, the track's mix), each an `Option`, absent by default. `build_pass` gives the
events of a track that has any lock a `StripLock` (`strip_settings.rs`): all three values, each
the note's lock or the strip's own, so a lock lasts until the track's next note. The engine
applies it at the event's frame to the strip's target and to its current settings at once (a
voice start, not a ramp); a lock switches on the lowpass filter or the room reverb a track has
off, not a delay of type none. A cutoff LFO overrides the lock at the next quantum. The lane has
three more tabs (FILTER, REVERB, DELAY): a note without a lock has no bar, and a bar painted to
the bottom clears it. No snapshot changed.

Quantize (Edit > Quantize, `ordrumbox-logic/src/quantize.rs`, `session_note_tool.rs`) is a pure function of a pattern, a scope (zone, track, pattern), a grid and a strength; a note's place is its step plus `shiftSteps`, and what a strength leaves is kept as the shift. No snapshot changed.

Humanize (Edit > Humanize, `ordrumbox-logic/src/humanize.rs`, the same modal as Quantize in `session_note_tool.rs`) adds to each note of the scope a random shift (±0–30 % of a step, kept within half a step) and a random change of velocity (±0–30 % of it, at most 1), drawn from the session's generator `Rng`; the steps stay. The same seed gives the same notes (unit tests). No snapshot changed.

A song's automation lanes can set a track's pan, filter cutoff and Q (`AutomationTarget::Pan`, `Cutoff`, `Q`,
keys `pan`, `cutoff`, `q`), as its volume: `AutomationTarget::to_control` and `from_control` convert a lane's 0 to 1
to the control's unit (the cutoff logarithmic, 20 Hz to 20 kHz). The engine sets them tick by tick over the track's
LFO where they change in a pass (`song_strips.rs`, `set_per_tick`); a cutoff lane switches on the filter of a track
whose filter is off. The mixer's pan knob and the track editor's pan, cutoff and Q knobs write or take back their
lanes as the fader does; any control held while recording writes on (only the grid's volume slider did). Without
lanes nothing changes: no snapshot changed.

Lanes also set a track's sends and effect amounts (`EchoSend`, `ReverbSend`, `ReverbMix`, `DelayMix`, `DelayFeedback`,
`Saturation`, `Bitcrush`, `HardClip`, `CompMix`), linear over the track field's range (`Track::value_range`). What each
target is moved to `ordrumbox-core/src/automation/target.rs`. The engine carries them tick by tick in
`StripLfo::controls` (`strip_control`, `set_strip_control`), which the strip approaches once a quantum as it does a
host's change: the render path is unchanged. Without lanes nothing changes: no snapshot changed.

Lanes also set a track's transpose (whole semitones), probability and groove amount (`Transpose`, `Probability`,
`Groove`). They act on each note of a song pass as it starts, at the lane's value on its step
(`ordrumbox-core/src/song/note_lanes.rs`): a track with a probability lane is expanded with its probability at 1
(`lane_pattern`) and each hit is then drawn against the lane's (or the track's), from the pass's `Rng`; a groove lane on
a straight track swings pairs of steps. `note_frame` takes the groove's delay in ticks (`groove_ticks`, with the note's own
delay in beats); the hit takes the velocity of its step (`Hit::grooved`). The track editor's Generation and Loop sliders show what a lane sets, as the knob bar does. Without these
lanes nothing is drawn and nothing moves: no snapshot changed.

A level lane glides from a point to the next one on the next step only when they are part of a run of three
points or more on adjacent steps (a drawn line: `AutomationLane::value_at_position`); a level set on one step
alone, which leaves a point on that step and one on the next (where the lane goes back), now holds for its step
instead of gliding into the next value. A file's point with a fractional step is reported (`a.points[i].step`)
as well as rounded down. Painting a lane checks that the lane at its index is still the instrument and control
pressed (`Editor::paint_automation`), and a control held while recording finds its lane by them each time, so an
undo or an MCP edit during a drag no longer paints another lane. The lanes taken back are forgotten when another
song is selected. The automation renders keep their snapshots: no snapshot changed.

A song file (`.odbox`) is now called a project, in the UI, the code (`Library::project_record`, `ProjectRecord`,
`session_project_files.rs`, `Command::SaveProject`…) and the MCP tools (`saveProject`, `openProject`,
`exportProject`, `listSavedProjects`, `setProjectInfo`; `mcp.rs`, `RENAMED_TOOLS`, keeps the earlier names working).
An arrangement is a song, as before (`Song`, `library.songs`). The file format and the `songs/` folder are unchanged.
`listSavedProjects` lists them under `projects` (`songs` before). No snapshot changed.

An arrangement is now called a song everywhere, as a drum machine says it: in the UI (the song panel's labels, the
Song menu), the code (`ordrumbox-logic/src/editor/songs.rs`, `tools/songs.rs`) and the MCP tools (`listSongs`,
`createSong`, `selectSong`, `renameSong`, `updateSong`, `removeSong`, `addPatternToSong`, `removePatternFromSong`,
`exportSongWav`, `exportSongStems`), whose song argument is `song`. `mcp/renamed.rs` keeps the `…Arrangement…`
names and the `arrangement` argument working. The file format is unchanged. No snapshot changed.

A genre is now called a style everywhere, the word the generation already used: a pattern's first tag that is not a
feature is its style tag (`Pattern::style_tag`, `tags::by_style`), the header's PATTERN list opens on the styles, and
the generation's style is `Options::style` and `generate::STYLE_KEY`. The file key stays `autoGenre`. No snapshot
changed.

The generator's per-kind chances are fractions, 0–1, like every probability of the model: the `auto_*_chance` fields
of `Track` are `Chance` (`chance.rs`), which reads and writes the `auto*Chance` keys as percentages, 0–100, and rounds
them to 9 decimals when written. A repeat spacing is `RetriggerSpacing` (`retrigger_spacing.rs`): eighths of a step
or whole steps, read and written as the `retriggerRate` code. Neither changed a file or a snapshot.

No sample and no instrument are `None`, no longer a word. A track's `sample_path` is an `Option`: the web version's
`"NOT_DEFINED"` and an empty `samplePath` are read as none, and not written (an empty one was written back before). A
kit sample's `key` is an `Option`: an empty or `"NOT_FOUND"` key is read as none and written as `"NOT_FOUND"` (an
empty one was written back before). MCP answers give such a key, or a track's missing sample, as `null`; the kit's
instrument menu shows it as `—`, and only an id of the catalog can be chosen. A catalog entry without an id is left
out. No snapshot changed.

A control taken back from its automation lane is marked, and each lane can be re-enabled on its own
(`session_automation_live.rs`): `mark_taken_back` puts a `Kind::Mark` (`theme::TAKEN_BACK`) over the mixer's, the
grid's and the track editor's controls whose lane is taken back, the grid's M S boxes get a corner mark
(`View::switches_taken_back`), and the song panel draws such a lane dim with an **OFF** badge
(`SongView::taken_back`, `SongHit::LaneBadge`) whose click, or the lane menu's **Re-enable lane**, calls
`reenable_lane`. The room for the badge is kept beside every lane's name, so a name stays put. No snapshot changed.

A pattern's tags are genres or features (`ordrumbox-core/src/tags.rs`, `FEATURE_TAGS`): `Pattern::genre` is its first
genre, `tags::by_genre` groups the patterns for the header's PATTERN list, now a menu of genres opening their patterns
(`session_pattern_tags.rs`, `Id::PatternMenu`). `compose::learn` learns a style from genre tags only, so the feature tags
no longer show as learned styles; `Editor::set_pattern_tags` keeps tags normalized (`tags::normalize`: lower case, no
repeats). The demo library's tags are cleaned: `default`, `song` and `sends` removed, `exp` renamed `experimental`, the
two `polyrhythm` patterns given `experimental` as genre. The song screen shows the tags on a line under the description
(`SongLayout::tags_line`, `SongHit::Tags`), always there, so the description keeps its place; its frame shows one line
less. No snapshot changed.

The help line follows the pointer (`session_hints.rs`: `Session::hint_hover`, `View::hint`): a text by `SongHit`, by the
grid's `Hit` and by panel control kind, else the view's keys as before. In the song panel the left button acts and the
right one opens the menus (`song_menu_click`): a click on an empty cell adds the row's pattern there, a click on a
clip selects it (`session_song_clip.rs`, known by its pattern and first measure; Delete removes it, Ctrl+D repeats it,
the menu's Next too), a click on a pattern of the list or a row's name shows that pattern. The song panel's tests were
changed to these clicks. No snapshot changed.

What has a menu shows it under the pointer: `SongPanel::hovered` (`SongView::hovered`) and the grid's hovered name
(`View::hovered_track`) draw the name lighter (`theme::highlight`, as a menu's line) with `panel::MENU_MARK` at its
end, whose room is kept so that a name never shortens under the pointer; a hovered clip is drawn lighter. A context
menu shows the key of its lines (`Dropdown::shortcuts`, `menu::shown_shortcuts`: Cmd on macOS, Alt in a plugin): the
grid's track and step menus, the clip's and the loop's. No snapshot changed.

A seventh colour scheme, High contrast (`theme::SCHEMES`, `colorScheme` 7): its ground and text only, the accents
being shared. `the_high_contrast_scheme_reads_everywhere` checks its WCAG ratios: 7:1 for text and labels on every
ground, 4.5:1 for what is greyed out, for a button's label on the line colour and for each accent on the window,
3:1 for borders. No snapshot changed.

Choke groups (`chokeGroup`, `Track::choke`, 1 to `MAX_CHOKE_GROUPS`): a pass's `Event` carries its track's group,
and `Engine::release_cut` (`engine/render.rs`) releases, as `mono` does for the track's own voices, the voices of
every track whose last note was in the same group (`Engine::choke_groups`, a fixed table: nothing allocated on the
audio thread). A track has no group by default, so no snapshot changed. A hi-hat added or renamed in the editor
(`Editor::add_track`, `change_track_name`) joins `HAT_CHOKE_GROUP`; `Track::new` gives none, so that the styles'
generation and MIDI import (and their snapshots) stay as they were. The engine's tests render the cut
(`a_choked_sample_fades_to_silence_without_a_click`, `a_choked_synth_note_releases_to_silence`): the cut track is
silent within twice the release, with no click, and another group or none changes nothing. To hear it with the kits,
`cargo run -p ordrumbox-probe -- choke [<kit>...] --wav <folder>` renders an open hi-hat on each beat and a closed one
half a beat later, with the hi-hats in a group and in none (`choke-<kit>-on.wav`, `-off.wav`), and prints what is
left of the open one 30 ms after the closed one.

The piano roll's drag moves a note (`note_drag.rs`, `NoteMove`; `session_roll_move.rs`): the steps and rows the pointer
crossed since the press, never onto another note, one undo step (`update_note` coalesced on beat, step and pitch); it
no longer edits the velocity, which the note editor and the grid's lane set. A click on the selected note selects it;
a second click on the same note within `DOUBLE_CLICK` deletes it (`RollState::last_note_click`, cleared by a click
that adds a note). The pointer shows it (`PointerShape::Move` on a note's body, `ResizeHorizontal` on its right
edge, `session_pointer.rs`), and keeps the shape while the note is held. No snapshot changed.

The first start (no `settings.json` in the user data folder: `session_resume::is_first_start`) opens in the simple
view, the grid alone (`Session::start_simple`, `Chrome::fold_editors`, as the plugin's compact view), with a message
saying how to show the rest; `resume` keeps the panels from then on. View > Simple view (`Command::SimpleView`) folds
both editors, or shows both when both are folded. No snapshot changed.

The kit is part of the library (`Library::kit`, the key `kit` of a library and of a project file, written when set):
`Editor::set_kit` is an undo step (`Change::Kit`). A kit chosen by the user (`Session::choose_kit`: the KIT list, the
kit keys, a random kit, `selectKit`, a kit folder imported) is played and kept; after an undo, a library or a project
loaded, `Session::follow_kit` plays the library's kit (once per library revision, as `refresh_synths`). A plugin
plays the kit of its host's parameter (`host_select_kit` keeps nothing). The project's name and description are undo
steps too (`set_library_info`, `Change::Info`; `setProjectInfo` one step for both). Deleting a synth preset, already
an undo step, no longer asks first. A file without `kit` keeps the kit in use: no snapshot changed.

A sample's loop has points of its own (`SampleShape::loop_start`, `loop_end`; `loopStart`, `loopEnd` in `kits.json`,
ms): the voice plays from the region's start (its end, reversed) into the loop, then wraps at the loop's edge ahead
(`SampleVoice`: the stop bounds are the loop's edge ahead and the region's edge behind, so the test per frame is the
same; `LoopSpan` wraps and crossfades). Without them the loop is the region, as before: no snapshot changed, the
voice's output bit-identical and its speed the same in release (5.1 ns a looping frame). The waveform's handles
(`session_wave_drag.rs`, `sample_overlay::Handle`) drag the start, the end, the loop's points and the end of the
decay; the points snap to the nearest zero crossing within 3 ms (`SampleBuffer::nearest_zero_crossing`). The kit
editor lays its nine knobs five a row (the track editor four), so that the waveform keeps its room.

The shipped kits were renewed (see "Kits"): `808_like`, `909_like`, `606_like`, `cr78_like`, `simmons_like`,
`latin_perc`, `trap_808`, `minimal`, `vintage60` and `punch_synth` are new, rendered from synth presets; `8bits` and
`electro` are rendered again (`electro` with two rototoms, `lo_tom.wav` and `hi_tom.wav`); `human` has a new kick and
snare; `matt` has no crash (its `CRASH` tracks play `CRASH_SYNTH`); `real`, `open`, `ropen`, `punchy` and `vintage` are
gone. Each change rewrote `assign_tests/data.rs`, as a meant change. No other snapshot changed.

`matt` has a bass (`bass_c2.wav`, C2) and a guitar (`gtr_c3.wav`, C3), repaired by `ordrumbox-probe fix`: its `BASS`
tracks play the bass instead of a synth preset, and every kit's `GUITAR` tracks borrow the guitar instead of playing
`BASS_ANALOG`. `assign_tests/data.rs` rewritten, as a meant change (34 rows).

The kit list is built from the folders of `assets/kits/` (`kits_from_folders`), `kits.json` only describing them.
Before, the user's `kits.json`, once written, replaced the shipped one whole, so new shipped kits and samples did not
appear; a shipped sample the user removed before this change comes back once. No snapshot changed.

Ctrl+N makes a pattern with a track for each instrument of the kit in use (`Kit::track_names`), the eight usual drum
tracks when it names none. No snapshot changed.

The random wave (`rnd`) of the synth's oscillators no longer draws pseudo-random values: each cycle holds a frame
of the track's sample, reading it from the start at every note and moving on by 0.618 of the sample a cycle
(`GOLDEN_STEP`), looping over it (`held_value`, `ordrumbox-dsp/src/synth/oscillator.rs`; `SynthVoice::render` takes
the frames). The step spreads the frames read over the whole sample; one frame a cycle, tried first, read only the
silence before its sound. The wave sounds as the pseudo-random one does, 10 to 20 dB quieter (the level of the
sample). The track's sample is the one its `samplePath` names, else the first sample of its instrument in the
selected kit (`track_sample`, `ordrumbox-engine/src/assign.rs`); `TrackSound::Synth` and `SynthStart` carry it.
With no sample (`ordrumbox-probe`, the DSP tests), it draws the pseudo-random values as before. The LFOs' random wave
is unchanged. No snapshot changed: none plays an oscillator's random wave through the engine.

The CLAP/VST3 plugin is gone: the crate `ordrumbox-plugin`, and what only it used. The session has no hosted mode any
more (no host transport in the header, no host marks on the tracks, no Alt shortcuts, no menus cut down, no resize
grip); the engine no longer takes a swing on every track (`PassContext::swing`, `Controller::set_host_swing`), a
transpose or an effect amount from a host (`HostTrack` keeps the gain, pan, cutoff and sends the MIDI controls move),
nor a block rendered ahead of real time (`AudioSide::announce`, `receive`). `HostTransport`, `render_synced` and
`HostMix` stay: the MIDI clock, the MIDI controls and the stems use them. A session that never saves, for the MCP
tests, opens a library given as text (`LibrarySource::Text`) on an output with no device (`handed_output`). No
snapshot changed.

A track's `filterType` and `delayType` are types of their own (`FilterType`, `DelayType`,
`ordrumbox-core/src/effect_types.rs`), read and written under the same names. An unknown name is now an `Issue` that
lists the names known, and the default is kept: an unknown `filterType` is `allpass` (the filter is skipped; it used
to play as a lowpass, unsaid, and was saved back as it was), an unknown `delayType` is `tape` (as it played before,
now said, and saved as `tape`). An MCP `updateTrack` with an unknown name is refused as of the wrong type. The strip's
switches and modes stay `f32`, as the doc of `audio_params!` says why. `mapping_rust.txt` (engine) rewrote one line,
edge track `N` (its `weird` filter now skipped: cutoff 20000), and `tests/mapping.rs` expects its two issues.

The synth editor has no tabs: every card is on one screen, what makes the sound (the oscillators, the unison, FM, the
noise, the filter and its envelope, the envelope, the pitch envelope, the master) then what moves it (the two LFOs,
the mod envelope, the matrix), 8 px apart (was 10) so that they fit the smallest window. The line of the track
edited is under the preset bar, where the tabs were. The cards follow that order in `synth_model::GROUP_ORDER`, and the scope sits in VCO1's strip, right of its controls (it
was VCO3's). This rewrote the card lines of `synth_editor_rust.txt` (engine), only their order; no sound changed.

The Matrix card's target list keeps each card's controls together: an oscillator's width (and VCO2's ring) follows its
detune, the noise's clock its filter, where they used to come after the envelopes, out of sight of their oscillator.
This rewrote the `lfo targets` line of `synth_editor_rust.txt` (engine), only its order; no sound changed.

The synth editor shows the cards of a profile (`profile` of a preset: percussion, melodic, bass) and keeps the others
in an advanced view; without a profile, the cards of before, the new ones (Voice, Filter Env, Filter 2) in the
advanced view. The filter envelope's stages, the second filter, the LFOs' delay and retrigger and the voice (mono,
legato, glide, accent) are extra fields, written once set: a preset without them plays as before, and no audio
snapshot changed. This rewrote the card lines of `synth_editor_rust.txt` (engine), which list the three new cards, and
its `lfo targets` line, which gains `filter2.freq`.

The shipped synth presets (`assets/data/synth_presets.json`) each have a profile: percussion for the drums and
percussions, bass for the basses, melodic for the rest. 28 of them use the new controls, which changes how they sound:
the basses play mono (legato with a glide for BASS_ACID, BASS_WOBBLE; a glide for BASS_ANALOG, BASS_SUB, TRAP_BASS;
an accent for BASS_ANALOG, BASS_PLUCK, BASS_ACID), the leads glide in legato and their vibrato comes in after a delay
(SYNTHLEAD_SAW gains one), the pads' filter swells with its own envelope and a second filter clears their lows, and
BRASS_SYNTH, PIANO_EPIANO and PIANO_CLAV hold their filter envelope. The drums and percussions sound as before.
`ordrumbox-probe preset` measures them all without a clip; no snapshot renders them.

The synth editor's cards are in rows filled to the full width, each card as tall as its row and its controls spread
across it (`synth_rows.rs`, `synth_spread.rs`). Every card is shown, those of the preset's profile first
(`synth_model::is_shown_first`); the Advanced button and its view are gone. For them to fit, the smallest window is
89 pixels taller at scale 1: its main editor is `synth_view::MIN_HEIGHT` high when that is more than the track
editor's. No snapshot changed.

The synth editor's profiles (Perc, Melodic, Bass, All) are gone, with the preset's `profile` key: every card is
shown, always in the order of `synth_model::GROUP_ORDER` (the voice after the oscillators, the filter envelope and
the second filter after the filter). The shipped synth presets lose their `profile`; no sound changed. A preset that
still holds one shows it as a card of its own. No snapshot changed.

The synth editor's knobs write their value under them only when they are discrete (`synth_model::Meta::is_discrete`:
whole steps, at most 16, as the unison's layers); the others, as the faders and
the oscillators' knobs already did, say it in their tooltip. Every control of the editor has a tooltip: its card, its
name and its value (`synth_cells::field_tip`). The noise card's mode spin is under its filter type. No snapshot changed.

The LFOs' sync is a spin, no longer a stepped knob: a spin of the synth editor is as wide as its longest option
(`1/16T`) when that is more than four characters. No snapshot changed.

The three envelopes share one band of their card, side by side (`synth_family.rs`), each title over its faders instead
of on its left, and the main envelope's curve sits right of its own faders, before the filter envelope and the mod
envelope, narrower (at least 60 pixels at scale 1, was 90). The envelopes' card is one band high, 66 pixels at scale 1
(was 92). Their controls, ids and sound are unchanged. No snapshot changed.

The Voice and Unison cards are columns (`synth_column.rs`): their controls one under the other, so that they stand
beside the oscillators' card, in its row, which grows by 10 pixels at scale 1 (146, was 136); the rows under it take
the cards that no longer fit in it. The unison's layers are a spin of whole numbers, written as a number
(`synth_model::choice_value`), no longer a knob writing its value: no knob of the editor writes one any more, and
`Meta::is_discrete` is gone. No snapshot changed.

Filter 2 no longer has a card of its own: it sits beside Filter 1 in Filter's card, with its head and power LED, while
Filter 1's curve stays left of its faders (`synth_filters.rs`). The noise card takes two columns of controls, about
227 pixels wide at scale 1, so that both filters fit in one row (`synth_column.rs`). Their controls, ids and sound are
unchanged. No snapshot changed.

The synth editor is drawn as a hardware panel, in every colour scheme (`panel/hardware.rs`, `synth_paint.rs`): brushed
metal, cards with a title band (a family's card has none), black knobs ringed with ticks, faders with a light cap,
round green LEDs, dark buttons (yellow when on) and green-on-black screens. Each `panel::Item` has a `Skin` (`Flat` everywhere else).
Gradients and soft edges are computed as it draws (`Canvas::fill_disc`). Layout, controls, ids and sound are unchanged.
No snapshot changed.

The synth editor's cards take the colour scheme's hue (`hardware::Cards`, from the scheme's line and panel colours);
the metal, the knobs, the buttons and the screens stay the same in every scheme. The preset bar has 8 pixels of room
above it (`HEAD_TOP`). The noise card has two lines of three controls (level, filter frequency, resonance; filter
type, mode, rate), the envelopes' faders are as tall as the filters' (`ENVELOPE_H`), and Voice with Unison, FM and the
master are one width at the right edge (`synth_rows::Size::is_fixed`). Controls, ids and sound are unchanged. No
snapshot changed.

A synth preset's key makes a card of the synth editor only when its value is an object of fields
(`synth_model::groups`): a stray text or number (a `"profile": "bass"` left in a preset) is kept in the file but no
longer shows as an empty card. `synth_editor_rust.txt` changed for it (the `partial` preset's `"zeta": 3` is no longer
a card).

The filters' faders and Filter 1's curve take the height of their card's row when it is taller than they need (beside the
noise card, about twice a knob's height at scale 1): `Block::grows_down`, set by `synth_filters.rs` only. The spins,
ids and sound are unchanged. No snapshot changed.

`TR909_SNARE` uses the filter envelope's own stages and the second filter: its lowpass sits at 6 kHz (was 11) and
its envelope (amount 0.9, decay 90 ms, no sustain) opens it on the hit, and a highpass at 110 Hz clears the lows
under the body. The crack is as bright, the tail darker: the brightness moves 0.92 octave (was 0.13), the centroid
is at 3.6 kHz (was 5.4), and at the same −3 dB peak the RMS is 2.9 dB lower (`ordrumbox-probe compare`).
`909_like/snare.wav` was rendered again with the recipe of "Kits rendered by the synth", cut to its former 232 ms.
The other `TR909_*` presets are unchanged: on the clap and the hi-hats, whose sound is made by the noise's own
filter, the filter envelope moved the brightness by under 0.15 octave. No snapshot changed.

Seven more snares use the filter envelope's own stages, all with amount 0.9, attack 1 ms, decay 120 ms, no sustain
and a release of 50 ms, which open their lowpass on the hit: `TR808_SNARE` (lowpass at 6.3 kHz, was 9), `SR601_SNARE`
(1.75, was 5), `PUNCH_SNARE` (1.4, was 4), `SDS_SNARE` (4, was 8), `CR78_SNARE` (3, was 6), `TR606_SNARE` (6, was 12)
and `TRAP_SNARE` (4.2, was 12). Their brightness now moves 1 to 1.8 octaves (was under 0.3), their centroid stays
within 3 % (`808_like`, `vintage60`, `punch_synth`, `cr78_like`) or drops by 18 to 24 % (`606_like`, `trap_808`,
`simmons_like`), and at the same −3 dB peak their RMS is 0.3 to 1.3 dB lower. Their `snare.wav` were rendered again
with the recipe of "Kits rendered by the synth", cut to their former length. The other drum presets with a lowpass
were tried the same way and left as they are: on the kicks, toms, congas, bongos, claves, cowbells and `MIN_SNARE`,
the filter envelope moved the brightness by under 0.15 octave.

Five basses and leads that had no filter envelope stages of their own now have them, over a lower lowpass:
`BASS_SQUARE` (250 Hz, Q 2, was 650 and 0.9; amount 0.15, decay 180 ms, sustain 0.15), `SYNTHLEAD_SQUARE` (900 Hz,
Q 1.4, was 4000 and 0.8; amount 0.3, decay 350 ms, sustain 0.25), `SYNTHLEAD_SUPERSAW` (1500 Hz, Q 1, was 7000 and
0.8; amount 0.3, attack 30 ms, decay 600 ms, sustain 0.35), `SYNTHLEAD_SYNC` (1800 Hz, Q 1.2, was 5000 and 1; amount
0.35, decay 300 ms, sustain 0.25) and `SR601_LEAD` (900 Hz, Q 1, was 3200 and 0.8; amount 0.25, decay 300 ms,
sustain 0.3). Their brightness now moves 0.5 to 0.8 octave on a note (was 0.01 to 0.43; the supersaw's, already 2,
stays). `vintage60/lead-c4.wav` was rendered again from `SR601_LEAD` with the recipe of "Kits rendered by the synth",
at its former 682 ms; its RMS is 1.1 dB lower at the same −3 dB peak. `BASS_TOUCH` was tried and left: its velocity
already opens its filter. The sine basses (`BASS_SUB`, `BASS_FM`, `SR601_BASS`, `TRAP_BASS`) have nothing for a
filter envelope to open.

The second filter can stand beside the first instead of after it: `filter2.routing` (`serial`, the default, or
`parallel`) and `filter2.balance` (0–1, default 0.5). In parallel, Filter 2 takes Filter 1's input, and the two
outputs are mixed by the balance, each at full level from the middle to its own side, then down to silence at the
other end (`balance_gains`, `ordrumbox-dsp/src/synth/filter2.rs`): two bandpasses make a vowel, a lowpass and a
bandpass keep a bass's body and its bite apart, a lowpass and a highpass leave a notch between them. The balance is
a target of the matrix (`filter2.balance`, a new `LfoTarget` at the end of the list), so the `lfo targets` line of
`synth_editor_rust.txt` gains it. A preset without the keys plays in series as before: no audio snapshot changed. In
the editor, the routing is a spin in Filter 2's head (so that the filter card keeps its width) and the balance a
fader `B`, greyed out in series (`Kind::Disabled` now has the style of the control it stands for). The filter curve
(`synth_model/filter_curve.rs`, moved out of `preview.rs`) now draws both filters, multiplied in series and added in
parallel with their phases, as the synth plays them: a bandpass peaks at its Q (it was drawn normalized to 1), and a
notch is drawn as one (it was drawn as a lowpass). Three presets use it: `SYNTHPAD_CHOIR` (bandpasses at 750 and
1150 Hz, the "a" of a choir, with a delayed vibrato), `SYNTHLEAD_VOX` (bandpasses at 650 and 1500 Hz, the second
swept by LFO 1 at a half note, legato) and `BASS_BITE` (a lowpass at 220 Hz that its envelope opens, a bandpass at
900 Hz and Q 4 beside it at balance 0.3, mono). Being last of their instrument in the file, they are the last pick of
the auto-assignment for BASS, SYNTHPAD and SYNTHLEAD tracks: 71 rows of `assign_tests/data.rs` changed that way.

The text is drawn in Pixel Operator Mono 8 (`assets/fonts/PixelOperatorMono8.ttf`, CC0), built into the program
(`ordrumbox-ui/src/font.rs`), in place of the system's monospace font (Consolas, Menlo, DejaVu or Liberation Mono):
the program no longer stops at start for want of a font, and `$ORDRUMBOX_FONT` still names another one. The font is
sized from its capital measured at 1000 px (it was 100 px), so a pixel font lands on whole pixels. It has no arrows
or symbols: `font/symbols.rs` draws →, ←, ↔, ►, ◄, ▼ and ♫ in pixels when the font lacks them. The regenerate buttons
(the header's and the Generate tab's New line) show ♫ in place of ↻, the arrows of a small screen ◄ and ► in place of
◂ and ▸, and the Generate tab's Advanced ► or ▼ in place of ▸ or ▾. No snapshot changed.

The kit editor is drawn in the synth editor's hardware look (`panel/hardware.rs`, `view/kit.rs`): brushed metal, and
four cards with a title band. The kit's card holds its name and counts in the band; the table of samples and the
selected sample share one row, the table with its column titles in the band and the sample with its number and file
in the band; the waveform has a card of its own below them. The table keeps its old row height, with a floor that
lets the sample's controls fit; the room won at the bottom goes to the waveform. The instrument selects and the kit
select are green-on-black screens, the AUTO buttons and the switches dark buttons (yellow when on), the knobs black
knobs ringed with ticks; they keep their value under their label (a knob of the hardware look writes its value when
it has one; the synth editor's have none). The measurements and the waveform are on screens. The File measurement
shows only the file name; hovering it shows the whole path (`Id::KitSampleFile`). The cards' bands and padding take
some room (`KitLayout`): at a given window size the table may show fewer rows. Controls, ids and sound are unchanged.
No snapshot changed.

The note editor has no tabs any more: its settings are on one screen, in the synth editor's hardware look
(`editors/note.rs`). On the metal, a row of cards, widened together to the strip's width: the note's (its title in
the band, the Velocity, Pitch, Pan and Length knobs), then Trigger, Retrigger, Euclidean, Arpeggio and Timing. The
whole numbers (cycle, offset, retrigger count and rate, pulses, rotation, the arpeggio's range and octaves) and the
arpeggio's scale and direction are spins, two to a column; the chances, the fade and the shift vertical faders with
their value under them. `Id::NoteTab`, `Id::NoteSelectStep` and `EditorState::note_tab` are gone, `Id::NoteSlider`
is `Id::NoteFader`, and `Id::NoteSpin` sets a whole number. The scale and direction are no longer dimmed while the
arpeggio is off. The strip keeps its height. No snapshot changed.

The header is a strip of metal with a row of cards in the note editor's hardware look (`view/header.rs`, the
widgets in `session_header.rs`): PLAY (mode switch, PLAY, REC, the BPM knob), PATTERN (the pattern list, the beats
list, NEW, DUP, NAME, INFO, TAGS), EDIT (QUANT, HUMAN, CLEAR, COMPACT), GENERATE (style, ♫, AUTO, DRUMS, BASS,
CHORDS, a scale spin, a key spin, the three macros as knobs with their label and value), KIT and VIEW. The new
buttons run their menu command (`Id::Command`). The scale and key spins (`Id::PatternScale`, `Id::PatternKey`) set
the pattern's `autoScale` and `autoKeyOffset`, one undo step (`Editor::set_pattern_scale`, `set_pattern_key`), and
draw a generated pattern's lines again from its seed, as the macros do; a pattern without a seed keeps its notes.
The pattern card's title reads NEXT while the pattern waits, the list framed when the blink is on (`View::waiting`
is gone). The header is 52 px taller at scale 1 (`frame::HEADER_CONTROLS_HEIGHT`) and the smallest window wider
(the cards' right edge). No snapshot changed.

The grid lane's tabs are one list box on the left of the bars (`Id::LaneList`, a `Kind::Select` whose values are
indices in `editors::LANES`): it opens the same list, and Up / Down step through it. The rows of tabs are gone, so
the lane at its smallest holds the one-line list at the grid's bottom (`LANE_LIST_HEIGHT`). No strip above the bars
holds it: the bars take all the height under the add-track button. The lane's automatic maximum is 480 px
(`MAX_LANE`) and a drag can set it to 960 px (`MAX_LANE_SET`), three times the old 160 and 320.
No snapshot changed.

The mixer wears the synth editor's hardware look, as the note editor does (`mixer.rs`, `session_mixer.rs`): the
whole region is metal, each strip (tracks, echo, reverb, master, the master's fader) a card with its name in the
title band, the edited track's band marked with a line in the accent colour. Knobs, faders, the mute and solo
buttons and the compressor's switch are drawn as the cards'. The dividers between the sections are gone: the metal
between the cards marks them. Each fader is shorter by the line of its value, now written under it
(`mixer::value_line`); the meters follow their fader. The spectrum is 110 px tall at scale 1 (`SPECTRUM_HEIGHT`,
was 90) and inset 4 px on every side (`SPECTRUM_MARGIN`); `mixer::fader_height` gives all faders one height from
what the strips and the inset graph leave, so the master's grows from 80 px and the others' shrink. The master's
fader starts at the graph's top and its value stays inside the margin. Controls, ids and sound are unchanged.
No snapshot changed.

The track editor is drawn in the header's hardware look (`panel/hardware.rs`, its row controls in
`panel/hardware/rows.rs`): brushed metal down the column, and two cards with a title band. The sound card's band holds
the track's name (it was a title in the accent colour: `Kind::Title` and `Item::title` are gone); the sample bar's
waveform is on a screen. The main tabs are dark buttons on the metal, the one shown yellow, as wide as the cards; under
them, the tab's card, its name in its band (`EditorTab::title`). An effect, an LFO and the synth are each a
`Kind::Cartridge`, a frame without a band, darker while off. The controls take the header's skin: black knobs, ON/OFF
and the two-state buttons dark (yellow when on), lists, one-line screens and the steppers' values green on black,
sliders a dark slot with a light cap (the synth editor's matrix amount too), the sub-tabs dark buttons. The rows'
labels are in the cards' text colour, no longer dimmed (the kit editor's too). `editors::track_editor` places the cards
itself (`empty_track_editor` without a track), so `TrackEditor` lost `sound_bottom` and `tabs_top`. The bands take room:
`TRACK_EDITOR_HEIGHT` is 521 (was 503), still under the synth editor's `MIN_HEIGHT`: the smallest window is the same. Controls, ids and sound are unchanged.
No snapshot changed.

The factory synth presets (`assets/data/synth_presets.json`) are rewritten for the synth as it is now, under the
same names, instruments and styles. Each keeps its tuning, envelope and filter, written out in the current keys (no
`pitchPunch`, no empty matrix lines, the filter envelope's own ADSR when it moves the cutoff), and takes what suits
its instrument: a folded sine and a noise click on the modulation envelope for the kicks, a sweep of the noise
filter for the snares, a metal wavetable in the hi-hat and cymbal clusters, a second filter (a highpass under the
snares, claps and percussion, none under a kick or a tom, a sizzle band beside the cymbals), the velocity on a lowpass's opening, a random drift of pitch or tone on
the played drums, octave filter envelopes, unison, vibratos and the organ, vowel and resonant wavetables on the
melodic ones. The filter envelope's decay and depth, then the master volume, were fitted against
`ordrumbox-probe preset --all` of the former presets: at C3 and velocity 0.8, a level stays within 2 dB and a
spectral centroid within 0.6 octave (the organs the brightest, now drawbar wavetables). A few whose volume was
already at the top come out quieter: `SYNTHPAD_SWEEP` by 3.3 dB, `STRINGS_PIZZ` and `SR601_PAD` by 2.6 dB. The
former file is kept as `ordrumbox-probe/tests/fixtures/synth_presets_0_1_4.json`, which must still load and play.
A library keeps only the presets its user edited: the others follow the new ones. No snapshot changed.

The kits rendered by the synth are rendered again from these presets, by the recipe of "Kits" (each file under its
name: no sample added or removed, `assign_tests/data.rs` unchanged): `808_like`, `909_like`, `606_like`,
`cr78_like`, `simmons_like`, `latin_perc`, `trap_808`, `minimal`, `vintage60` and `punch_synth`, 121 samples, each as
long as before within a few milliseconds (an open hi-hat, a cowbell or a crash up to 40 ms longer). `matt`, `human`,
`delagrange` and `generated` are recordings or older renders, left as they are. No snapshot changed.

Four experimental kits join the shipped ones, after `vintage60`: `metallic` (`MTL_*`: the metal wavetable, FM and
ring modulation), `formant` (`VOX_*`: the vowel wavetable, two filters in parallel as formants), `industrial`
(`IND_*`: fold, hard sync, the console noise, a driven filter) and `glitch` (`GLT_*`: the digital wavetable,
short-loop noise, a retriggered LFO on the volume as a stutter, a random pitch on every note of the toms, perc and
hit). Each has ten samples (kick, snare, clap, hats, crash, two toms and two of rimshot, cowbell, perc,
hit), rendered by the recipe of "Kits"; their 40 presets join `synth_presets.json`. A track whose kit lacks a sound
may now borrow it from them: `assign_tests/data.rs` rewritten, as a meant change (the four kits' rows, and 100 rows
of other kits whose last candidate is now one of theirs). No other snapshot changed.

The synth editor's first row holds the oscillators' card, then the scope in a square card of its own (with its title,
as tall as the row), then the voice, the unison and FM, which keep their widths at the right edge. FM is a narrow
card of one column (`synth_column.rs`) instead of a column beside the filters and the envelopes, which now take the
full width; `synth_rows::place` lost its `Column`. The oscillators' controls spread across their card when it is
widened, each strip's band reaching its right edge. Controls, ids
and sound are unchanged. No snapshot changed.

The header's metal runs from edge to edge, from the menu bar down to the body, with no dark margin around it, and
the pink line under it is gone. The metal of the synth, kit and mixer editors, the track editor and the note editor
reaches the footer's first line (`frame::panels_bottom`), the mixer's and the note editor's across the main editor's
whole width. The grid, the piano roll and the song panel keep their dark background. No snapshot changed.

The basses and melodic sounds are leveled against the drums. A note of each, at velocity 0.8 and held two steps at
120 BPM, is measured through the voice the app plays it with, as its energy over 500 ms (`ordrumbox-probe`,
`balance.rs`): a bass, a lead or a piano carried as much as a kit's kick, and the demos' basses, pianos and leads
sounded 4 to 15 dB over their drums. A melodic preset or kit sample now gives at most −24 dB, 3 dB under a kick: 30
presets have their `masterVolume` lowered (from −0.3 dB for PIANO_CLAV to −11.9 dB for TRAP_BASS) and 12 melodic samples
of the kits a `gainDb` in `kits.json` (from −2.4 dB for `matt/gtr_c3` to −10.1 dB for `trap_808/bass`); the quieter
ones, the pads among them, keep theirs. The drum and percussion presets already played within 4.5 dB of their kits'
samples and are unchanged. In the demos, a bass now sits at the level of the kick (median of the stems: −25 dB for
both, was −20 dB for the bass) and the pianos and leads between the kick and the snare. A preset the user edited
keeps its own copy in the library, and a kit of the user's `kits.json`, its own entries: both keep their level.
`shipped.rs` checks it (`the_synth_presets_play_as_loud_as_the_kit_samples`). No snapshot changed.

A sample's pitch analysis (`analysis.rs`, `fundamental`) correlates the frame centred in `f64`: each centred value was
rounded to `f32` first, a step kept from the web version. No snapshot changed (`tests/analysis.rs`).

Decoupling and file size (review): a kit sample is read and written through its `json_record!` table
(`kit.rs`), as tracks and notes are; a field that cannot be read is an issue with its JSON path, as in a pattern.
`kits.json` writes, as before, `displayName`, `key` and `path`, then the fields away from their defaults. A kit
mapping exported from the kit editor (or `exportKitMapping`) now lists every field of each sample, in the order of
`kits.json` (`displayName`, `key`, `path`, then the sound), where it listed some of them in another order. No snapshot
changed.

Docs, web-version heritage and small things (review). `mapping_rust.txt` lists every field of the synth
patch (the LFO delays and retriggers, the bypass flags, the oscillators' widths, ring, sync, the noise rate, the sub's
wave, glide, unison, and the enums written as their Rust name): the earlier columns are unchanged, the new ones are
appended (`tests/mapping.rs`, rewritten with its `--ignored` test). The fields a synth edit turns on
(`implicit_enable`) are listed with the bypass flag each one clears. A text cut to its width ends in `…`, not `...`
(the panels, the demo descriptions, the kit's sample names, the **File…** button). A toast's number keeps its sign
(`-3 dB` and `+3 dB` are two messages). The stems export names what it wrote, pattern or song. A style's tempo
refusal quotes the tempo read. On Linux the single-instance notice is one line. Transpose shows `+0 st`, never
`-0 st`, at the levels that round to 0. A retrigger note draws its chance before it is placed past the pattern's end,
as an arpeggio note does (the same draws when every repeat fits, which every fixture has). Home and End in a menu go
to its first and last items (they landed on any item), and in a drop-down list as before. Convert to synth names each
track nothing matches once, and says so when nothing changed (`Editor::update_tracks` now says whether the pattern
changed: it said yes for any pattern). A sample added to a kit goes to that kit when another has the same name. A
slider's bar is centred on its handle (it was half a line low). Lane reset says when no note changed. The track
editor's auto-sample LED is as wide as the others. Help > About reads its paths once, when it opens. Only
`mapping_rust.txt` changed among the snapshots.

File > Export project, which wrote the same file as Save project as, is now **Export selected song** (`Command::ExportSong`,
`Export::Song`; `Export::ProjectSaveAs` is now `Export::Project`): the selected song alone, as `<song name>.odbox`,
with the patterns its clips play and the synth presets their synth tracks play, under `synthPresets`
(`Library::song_record`); its rows name only those patterns. Opening a project file that holds synth presets joins
them to the library's own (`Session::with_own_synths`) rather than replacing them. The MCP tool `exportProject` is
replaced by `exportSong` (`song` argument), and `exportSong` is no longer the earlier name of `exportProject`. No
snapshot changed.

File > **Import song into project** (`Command::ImportSong`, `Purpose::ImportSong`, MCP `importSong`) adds the song
of such a file to the project with the patterns it plays, one undo step (`Editor::import_song`,
`editor/songs/import.rs`): a pattern the project holds with the same id and content is played from there, one with
the same id and other content gets a new id, a pattern or song whose name is taken a numbered one; its synth presets
join the library's own. The File menu says which commands act on the project and which on one song: Import project
(replaces all), then, apart, Export selected song and Import song into project.

Text in cells 12 pixels high or more (scale ×2 on a HiDPI display, or ×1.5 with Preferences > Text size larger)
is drawn in Atkinson Hyperlegible Mono Medium (`assets/fonts/AtkinsonHyperlegibleMono-Medium.ttf`, OFL, the static
instance of the commit Google Fonts ships), a font made to be read, instead of Pixel Operator Mono 8 grown blocky;
smaller cells keep the pixel font (`font::SMOOTH_QUARTERS`). The grid is the same, so nothing moves: the smooth font
is sized so its advance fills the cell (`Face::by_advance`), the pixel font still by its capital
(`Face::by_capital`). A character the smooth font lacks (`µ`) is drawn by the pixel font. `$ORDRUMBOX_FONT` is used
at every size. Long texts are spaced `font::READING_LINE` (12) per line: notices and the modal's lines were 11, the
demo browser's already 12. `AGENTS.md` now accepts OFL fonts from Google Fonts. No snapshot changed.

The tempo track of an exported MIDI file is named after the pattern instead of "orDrumbox Pattern" (the
signature text event still says which program wrote it), and the MIDI import's refusals start lower case like the
editor's other messages ("no MIDI notes found in file"). `midi_rust.txt` was written again.

The variations and a generated pattern's drum parts draw their chances with `Rng::chance`, as everything else does:
a chance of 0 (or 1) no longer takes a draw from the random source, so the draws after it move. `flat_notes_rust.txt`
was written again (two notes of one case); no generator snapshot changed.

A track has a three-band equalizer (`ordrumbox-dsp/src/strip/eq.rs`: `eqLowDb`, `eqMidDb`, `eqMidHz`, `eqHighDb`,
`eqOn`), between the strip's filter and its compressor; a band at 0 dB is skipped, so no snapshot changed. Setting one
of its controls switches it on (`Editor::update_track`), as moving a track's groove amount makes the groove its own.
It is the seventh effect of `editors::FX_DEFS`. The mixer's strips have six rows of knobs, three for the equalizer, then
a shorter row for mute, solo and the LEDs (`mixer::BUTTONS_HEIGHT`); the faders and the spectrum share what is left, so
both are shorter, and the smallest window is the same.

A track's saturation (`ordrumbox-dsp/src/strip/saturation.rs`) has two more curves (`tube`, and `fold`, anti-aliased as
the hard clipper is) and five more settings: `saturationBias`, `saturationTone`, `saturationSplitHz`,
`saturationBlend`, `saturationOutputDb`. Each is skipped at its default, and the first three curves are as they were,
so no snapshot changed. `saturationMix` keeps its key and is still the drive (and the `Saturation` lane's target): only
its knob is renamed, from Mix to Drive, and its Rust field, `Track::saturation_drive`. A bias, or the tube, adds DC, which a blocker takes off (`dc_blocker.rs`, moved out of
the synth's drive); the tape's own bias is left as it was. The effect has two rows of knobs; the Sound tab stays the tallest, so
the smallest window is the same.

The strip's filter and equalizer keep their cutoff under 0.45 × the sample rate, as the synth's filters did
(`svf::coefficient`, `ordrumbox-dsp/src/svf.rs`, which the three share): at 44.1 kHz a strip filter set to 20 kHz
works at 19.8 kHz instead of blowing up near half the sample rate. No snapshot changed.

An eighth colour scheme, Cartoon (`theme::SCHEMES`, `colorScheme` 8), the first with a look of its own
(`theme::Look`): the same controls at the same places, drawn by `panel/cartoon.rs` for both skins, each coloured by its
label (`theme::hue`), and the DJ (`assets/images/dj.png`, `image::DJ`) in the live bar
(`LiveBar::dj`), left out of a window with no room for him. `Canvas` gains `fill_capsule` and `fill_arc`
(`canvas/smooth.rs`). The seven others are drawn as before. No snapshot changed.

The Cartoon scheme draws text in cells 12 pixels high or more in Maple Mono NL Bold
(`assets/fonts/MapleMonoNL-Bold.ttf`, OFL, release v7.9 of its author's repository) instead of Atkinson Hyperlegible
Mono (`Look` picks it in `Loaded::face`); smaller cells keep the pixel font. The grid is the same, so nothing moves. The
file is read when that look is first drawn (about 20 ms), not at start. `Face::by_advance` also keeps a font's `g`
within `font::DESCENT` of the baseline: Maple Mono is drawn a little smaller for it, Atkinson Hyperlegible Mono as
before. No snapshot changed.

The Cartoon scheme is light: dark ink on white cards, over a pastel ground of its own for each view (`theme::Ground`,
set by `Session::draw`). The synth editor's cards and strips and the mixer's strips take a vivid colour, and each of ten
tracks a row colour and a note colour in the grid (`theme/cartoon.rs`, `view/row_colors.rs`); its beats alternate, light
and full, and a note keeps its full colour whatever its velocity. An accent drawn as text or as a
line goes through `theme::on_ground`, which darkens it there and leaves it alone in the seven dark schemes, drawn as
before. No snapshot changed.

In the Cartoon scheme's grid, a note is the silhouette of its instrument (`character::Character::of`, from the track's
name), as big as the note is loud; a repeat is a smaller one, and a chord whose notes are too narrow for a shape (`MIN_RADIUS`,
`view/grid/notes.rs`) stays in blocks. Each row shows its character's face over the volume slider (`Layout::face_rect`), in room
that was empty, and none when the row is too short: nothing moves. The piano roll and the other schemes draw notes as
before. No snapshot changed.

The Cartoon scheme's frame: the header's buttons that have a look of their own (`panel/cartoon/frame.rs`, `icons.rs`), lists
as pills, a spectrum in rainbow, menus, lists, modals and notices as outlined bubbles, a toast as what the DJ says. He stands
at the left end of the live bar and its cards start after him (`LiveBar::dj`), in a window with room for him (the smallest
at every scale has it); only the window's width and the scheme tell, so nothing moves in a session. The generation and
live cards are titled ASK THE DJ and MOVES (`view::generate_title`, `live_title`). The other schemes are drawn and laid
out as before. No snapshot changed.

The Cartoon scheme's piano roll, song, kit and synth editors: what they draw of their own is in a `cartoon.rs` beside
each view (`piano_roll/`, `song_view/`, `view/kit/`, `synth_paint/`), chosen by `theme::look()`. A colour per pitch class
(`theme::cartoon::pitch`) on the roll's keys, rows, notes and lane bars (`view::BarColor`); a clip's notes in miniature
(`SongView::patterns`); a sample's character from its instrument (`KitView::instruments`), whose room is taken from the
file's name, the other columns as they were. The other schemes are drawn as before. No snapshot changed.

Breeding a synth preset (the synth editor's **Breed** button, in every colour scheme): `synth_model::Breeding`
(`ordrumbox-engine/src/synth_model/breed.rs`) makes a child from the parent, a second one, the strangeness and a seed, and
nothing else, so the session keeps no child: it makes the one heard or picked (about 3 ms, with the two notes rendered
to give it its parent's level), and an undo finds the same family. The family (`breed_view.rs`, `session_breed.rs`)
takes the place of the cards; its faces are `assets/images/crew.png`, nine squares one under the other (2.3 MB once
decoded in the program), resampled at the size drawn and kept (`image/resampled.rs`). A new kind of item,
`Kind::Drawn`, is a place that its view paints. No snapshot changed.

Orbit (Ctrl+8, in every colour scheme) is a main view on the grid's own state: its cursor, notes, menus and note drag
(`Session::nearest_step`), its beats (`beat_window`, `orbit_view::TURN_BEATS` a turn) and its rows (`row_window`).
`orbit_view.rs` holds the layout and what is under the pointer, `orbit_view/draw.rs` the drawing, `session_orbit.rs` the
session's side. Where a track sounds again is computed once for both views (`view/repeats.rs`). A click on a step of a loop's
next turns edits the step it repeats. The header's VIEW card is wider by a button, the spectrum narrower by as much, and
`Canvas::fill_disc` fills the inside of a disc by runs, the same pixels. `fill_arc` looks only at the pixels round the arc:
a knob a hair over its lowest value no longer has a faint line opposite its arc. No snapshot changed.

The stage (Ctrl+9, in every colour scheme) is a main view on what the mixer sets: a track's pan across, its volume in
depth, its two sends as a halo and ghosts. `stage_view.rs` holds the layout, both ways (`place` and `grip`, then `moved`
back to settings), `stage_view/draw.rs` the drawing, `session_stage.rs` the session's side. A drag sets the pan and the
volume in one edit; while a song plays each goes to its lane as a mixer control does, so `session_automation_live.rs`
now keeps a list of what is held, under one undo key. The list beside Orbit and the stage is one module
(`track_list.rs`). The header's VIEW card has four equal pairs of views, as wide as before. `fill_arc` over a whole turn
has no seam at the right and the left. No snapshot changed.

A pattern's tries: `ordrumbox-logic/src/tries.rs` keeps seven places per pattern id, in the `Editor`, not in the library: they
are not saved, no undo step takes them back, and opening a library or removing the pattern drops them. Each generation of
`editor/generation.rs` runs through `Editor::trying`, so that the MCP tools leave tries too; Evolve's loops do not. Two
patterns are the same try when their notes are. The live bar has a third card for them (`session_tries.rs`,
`tries_view.rs`), narrow enough that the smallest window is as wide as before and still has room for the DJ at every scale. No snapshot changed.

The map of other sounds (the kit editor's **TRY OTHERS**, in every colour scheme): `assign::samples_for_track` says which
samples of the bank suit a track's name, `analysis::sound_traits` how bright and how long each is (measured once per
session). `sound_map.rs` places a page of them by rank, never one over another; `session_sound_map.rs` is the session's
side. While the mouse is on one, `Controller::try_sample` rebuilds the passes with it on the track; the library is
edited by a click only. A kit's face is in `assets/images/kit-crew.png`, one square under the other in the order of
`image::KIT_CREW_NAMES`; a kit of the user's borrows one by its name. The record a face is on is shared with Breed (`face_record.rs`).
`ORDRUMBOX_VIEW=sounds` starts on the map. No snapshot changed.

Binaural placement (the stage's **BINAURAL** button, Play > Binaural): `ordrumbox-dsp/src/binaural.rs`, after each track's
strip. Neither the strip nor the voices then pan by the track (`Event::note_pan` keeps a note's own share). It is Brown and Duda's structural model (the delay between the ears and the head's shade of a
spherical head) with one reflection a wall of a small room; the pan is the angle, the volume the distance. The shade is
divided by the mean power of both ears, so a track ahead is its own sound, only later by the head's radius. The places
are drawn wider than life, to be heard in a full mix (`WIDER`, `DEEPER`, `WALL_GAIN`). No recorded response is shipped. It costs about 0.25 % of a core a track (release, 44.1 kHz), and nothing while off. What a track sends to the
reverb is taken before it, what it sends to the echo after it. The renders follow the setting (`RenderSetup::is_binaural`);
`--binaural` does in the `render` example. Off, the default, everything sounds as before: no snapshot changed.

The track editor's title is the list of tracks (`session_track_list.rs`), each line with the sound it plays, only told. In
pattern mode it holds the pattern's tracks by index, in song mode `song_instruments` by name; one the pattern shown lacks
shows the first pattern along the song that has it, pinned as a double-click on a clip does. No snapshot changed.

The track editor has a Chords tab: a wheel of the chords of the pattern's key (`chord_wheel.rs` in `ordrumbox-logic`,
`chord_view.rs`, `session_chords.rs`). `Editor::add_chord` takes a `Voicing`, the pitches and the length to write, which a
`Chord` of the menus gives too (one step long, as before), and `Controller::preview_notes` sounds several notes in one
pass. The main tabs are as wide as their labels ask. No snapshot changed.

The song panel has energy hills over its ruler (`song_view/hills.rs`, `session_song_hills.rs`). `SongClip::energy`, -100 to
100, is applied when a clip is expanded (`shape_hits`, `ordrumbox-core/src/song/energy.rs`): the notes' strength, the hits
dropped or added, always the same ones, for it draws nothing from the generator of the pass. A calm clip also lowers the
high EQ band of its tracks (`pass/song_strips.rs`). At 0, the default and never written to a file, a clip plays as before:
no snapshot changed.

The song view's ARRANGE card shakes a song up (`Song::swap_parts`, `surprise_break` and `build_finish`,
`ordrumbox-core/src/song/shake.rs`; `session_song_shake.rs`): clips, their energy and the automation change, never a
pattern. A part is a run of measures that play the same patterns. The card's rows are now 8 + 8 (`SongButton::arrange`);
its width and its place are the same. No snapshot changed.

A whole song goes to a MIDI file (`midi::export_song`, `ordrumbox-logic/src/midi/song_export.rs`), also as the MCP tool
`exportSongMidi`. It reads the song as playback does (`active_clips_at`, `shape_hits`), and the lanes that decide of a note
through `song/note_lanes.rs`, moved from the engine (`pass/song_notes.rs`) so that both share it. No snapshot changed.

The menus can be searched (`menu/search.rs`, `session_menu_search.rs`): Ctrl+F, Help > Search the menus, or the word after
the last title of the bar. It reads the menus as they are built, so a new command is found with nothing to add. An overlay
is now given every character typed, the space and the signs included, but none while Ctrl or Cmd is held. No snapshot
changed.

The DJ of the live bar and of the stage plays along instead of nodding: `assets/images/dj.png` is now his eight poses,
288 x 320 each, one under the other (2.9 MB once decoded in the program), `image::dj` one of them. They share two beats
equally (`session_draw::dj_pose_at`); while nothing plays he keeps `image::DJ_REST`. Poses 0 and 5 are the two images of
the GIF he comes from, the others lead from one to the other. No snapshot changed.

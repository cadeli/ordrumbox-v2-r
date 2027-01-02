# orDrumbox — development

Building, testing and changing orDrumbox. The user documentation is
[`docs/user-manual.html`](docs/user-manual.html), with [`README.md`](README.md) as the short way in; the rules for code changes are in
[`AGENTS.md`](AGENTS.md).

## Crates

| Crate | Role | Dependencies |
|---|---|---|
| `ordrumbox-core` | data model, `library.json` codec, pattern engine, song clips, instrument catalog, JSON, RNG, decimal rounding | none |
| `ordrumbox-logic` | library being edited: commands with undo/redo; pattern generators; Standard MIDI Files | core |
| `ordrumbox-dsp` | sample voice, synth voice, channel strip, shared returns, master bus | none |
| `ordrumbox-engine` | WAV, kits, sample analysis, synth presets, passes, engine, UI link, offline renders | core, dsp |
| `ordrumbox-probe` | sound measurements, command-line only | core, dsp, engine |
| `ordrumbox-system` | the user's files, assets and kits on disk, MCP protocol and link, update check, other programs, failure reports | core, dsp, logic, engine |
| `ordrumbox-ui` | session, views, input, MCP tool catalog | core, dsp, logic, engine, system, fontdue |
| `ordrumbox-app` | window, input translation, audio output, MIDI ports, file dialogs (`ordrumbox(.exe)`) | core, engine, system, ui, winit, softbuffer, cpal, midir, rfd |
| `ordrumbox-test-support` | what the tests share (dev-dependency only) | none |
| `xtask` | `audit`, the checks of `AGENTS.md`; `release`, a new version | none |

The domain crates and `ordrumbox-system` take no third-party dependency. `ordrumbox-app` has one for its tests only,
`assert_no_alloc`: `tests/audio_allocations.rs` plays every library shipped and fails when a block
of the audio callback allocates or frees.

## Prerequisites

Rust 1.100 or later (`rust-version` in `Cargo.toml`, which a job of CI builds with), with `rustfmt` and `clippy`, and the system's C linker. On Linux, also
the development files of ALSA, X11 and Wayland, as CI installs them:

```sh
sudo apt-get install pkg-config libasound2-dev libx11-dev libxcb1-dev libx11-xcb-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
```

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
table above, the cycles between the modules of a crate, the banned names (`nb_`, `num_`, `_idx`, `get_`, `ctx`, `bar` for
a measure…), in identifiers and in file names (`helpers.rs`), a
comment citing the web version's JS (`.js` files, "the JS"), `#[allow]`, `static mut`, `thread_local` and a `static` that can change (a lock, a cell, an atomic), a `pub use` outside `lib.rs` of
something that is not one of the file's own submodules, the size of files
(about 500 lines of code, 800 at most), the `impl Session` blocks, the modules of `session.rs`
and the uses in the cycles between those modules, read from their paths and not from the methods of `Session` they call
(frozen: `audit/session_size.rs` holds their limits, lowered when a subject leaves the session), the nesting of `if`/`match`/loops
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

To check a layout, `$ORDRUMBOX_VIEW` opens a view at start (`grid`, the cursor on a step, `roll`, `orbit`, `stage`, `pedals`, `song`, `synth`, `breed`,
`kit`, `sounds`, `gen`, `bands`, the lane on RETRIG, `lfo`, the volume's popup, or `reset`, the starter library) and `$ORDRUMBOX_SCREENSHOT=<file>.bmp` keeps the first frame there and quits.
`$ORDRUMBOX_FONT` names another font file (`AGENTS.md`, "Text font").

A release is a `v<version>` tag matching `Cargo.toml`: CI then builds the release
program of each system with `assets/` next to it. Its files are named after the tag
(`ordrumbox-v0.1.5-windows-x64.zip`, `<tag>` below). The release holds the Windows zip
(`ordrumbox.exe`, `assets/`, `LICENSE`, `THIRD-PARTY-LICENSES.txt`), the Windows setup
made from the same files, the Linux zip (the same files, the binary linked at run time
against the system's ALSA and X11 libraries, plus the `.desktop` file and icon), and the
macOS `orDrumbox.app` (`installer/Info.plist` and `ordrumbox.icns`; the binary, universal: Apple silicon
and Intel, and `assets/` in `Contents/MacOS`, the licenses in `Contents/Resources`). The icon of the window comes from
`installer/ordrumbox-setup.png`, decoded by `crates/ordrumbox-app/build.rs`; the `.exe`
carries `ordrumbox.ico`. `SHA256SUMS.txt` gives the SHA-256 of each file (`sha256sum -c`, on macOS
`shasum -a 256 -c`).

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

## Patched dependencies

`vendor/` holds a dependency changed for orDrumbox, used in place of the crates.io one through `[patch.crates-io]`
(`Cargo.toml`); it is not a crate of the workspace (`exclude`), so the rules of `AGENTS.md` and the audit do not apply to
it. Each change is marked `orDrumbox:` in its comments.

- `vendor/softbuffer`: softbuffer 0.4.8, the macOS image tagged with the window's colour space instead of Device RGB.
  Otherwise Core Animation converts each frame to the display's colours on the CPU, on the UI thread: 9.7 ms a frame
  for a window of 2560 × 1728 pixels, against 0.1 ms. The colours are then shown as the display gives them, without
  colour matching. When a later softbuffer does the same, or presents through the GPU, the patch goes.

A patched crate has no source in `Cargo.lock`, and `cargo deny` passes it by: `advisories.yml` looks up the advisories
of each folder of `vendor/` by its name in the RustSec database ("Known flaws"). One that reaches the patched version
is cured by patching a fixed release; one that does not goes in `ignore` of `deny.toml`, with its reason.

## Known flaws

`.github/workflows/advisories.yml` compares `Cargo.lock` with the RustSec advisories, when it changes and each
Monday; it is apart from CI, so that a flaw published overnight does not stop an unrelated change. `deny.toml` says
what it refuses: a flaw, a yanked version, a crate from elsewhere than crates.io. By hand:

```sh
cargo install --locked cargo-deny   # once
cargo deny check advisories sources
```

It also looks up the advisories of the crates of `vendor/`, which `cargo deny` does not see ("Patched dependencies").
The cure is a `cargo update -p <crate>`, then the licenses again ("Licenses"). An advisory that does not reach the program goes in `ignore`, with its reason.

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
- **`rootMidi` is the note heard**, not the one the preset is played at (a bass played at C3 that sounds C2 has 36): the
  MIDI export and output write a sample's notes from it. The drums of `electro`, `8bits` and `punch_synth` keep older
  roots (not their cowbells: those are tuned to C5 by their `transpose`, their lowest partial there), which only a track
  without a General MIDI drum key would use. `ordrumbox-probe kit` flags a melodic sample whose steady pitch is over 25
  cents from it, octave included (`shipped.rs`: `every_melodic_kit_sample_sounds_its_root_note`); a drum, whose pitch
  falls as it is struck, is not checked.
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

  Their melodic samples are rendered from the presets of the melodic instruments instead, those the demos that recommend the
  kit had ("Demos"): at C3 for a bass (`bass-c3.wav`), else at C4 and tuned an octave down (`transpose` −12), so that high notes
  last (`cr78_like/skank-bb3.wav` at A#3, −10, where its pitch is clear). The note is held (`--gate`) for as long as the demos hold it.

  | Preset | Kits |
  |---|---|
  | `BASS_TOUCH` | `minimal`, `modal`, `ghost` |
  | `BASS_ANALOG` | `808_like`, `606_like`, `punch_synth`, `simmons_like` |
  | `BASS_SUB` | `cr78_like`, `drone`, `glitch` |
  | `BASS_PLUCK`, `BASS_WOBBLE`, `BASS_FM` | `909_like` and `trap_808` (`pluck-c4.wav`, a `PIANO`), `industrial`, `fm` |
  | `PIANO_EPIANO` | `minimal`, `909_like`, `cr78_like`, `simmons_like` |
  | `ELEC_RHODES`, `PIANO_KEYBELL` | `vintage60` and `ghost`, `808_like` |
  | `PIANO_CLAV` | `modal` (`piano-c4.wav`, and `guitar-c4.wav`, shorter) |
  | `CROMAPERC_BELL`, `CROMAPERC_MARIMBA` | `minimal`, `punch_synth`, `trap_808` and `cr78_like`; `vintage60`, `808_like` and `glitch` |
  | `SYNTHLEAD_SQUARE`, `SYNTHLEAD_SAW` | `minimal` and `trap_808`; `808_like`, `punch_synth` and `ghost` |
  | `SYNTHLEAD_SUPERSAW`, `SYNTHLEAD_SYNC` | `909_like`, `606_like` |
  | `SYNTHPAD_WARM` | `909_like`, `trap_808` |
  | `ORGAN_DRAWBAR`, `ORGAN_PERC` | `vintage60` and `modal`, `trap_808` and `cr78_like` |
  | `BRASS_STAB`, `DUB_SKANK` | `808_like`, `modal` and `ghost`; `cr78_like` |
  | `STRINGS_ENSEMBLE`, `STRINGS_PIZZ`, `DUB_SIREN` | `vintage60`, `modal`, `zap` |

  The recipe:

  ```sh
  cargo run -p ordrumbox-probe -- preset <names> --gate 1 --rate 44100 --velocity 1 --wav <folder>
  # rename the files after their instrument (kick.wav, chh.wav, bass-c3.wav…)
  cargo run -p ordrumbox-probe -- fix <folder> --write                       # peak at −3 dB
  cargo run -p ordrumbox-probe -- fix <file> --length <ms> --fade-out 20 --write   # end at −60 dB + 30 ms
  ```

  Then cut each file 30 ms after its end at −60 dB (`ordrumbox-probe wav` gives `endMs`), with a 20 ms fade-out.
  Drums at C3 with `--gate 1` (a whistle `0.35`); melodic sounds are named after their note: a bass
  at C3 with `--gate 0.5`, a lead at C4 with `--gate 0.6`, a pad at C4 with `--gate 1.2`, a bell or a mallet (`CROMAPERC`) played
  at C3 with `--gate 5`, to ring to its end (a bell sounds C4). Pulse waves carry DC:
  add `--highpass 30` to `fix`. `ordrumbox-probe/tests/synth_audio.rs` checks every factory preset.

  Every kit of the table is rendered from the presets, and by the synth, as they are now: a change to either that changes
  the timbre of a preset means rendering its samples again (a change of phase alone, as in a noise, does not: compare the spectra). `glitch/hit.wav` and `zap/perc.wav` alone may differ, their
  presets drawing a part of each note at random. Two files take another gate: the Rhodes of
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
  `ordrumbox-probe/tests/shipped.rs` renders every demo pattern with the first
  kit and one other, each kit in its turn, and every demo song with the first kit.
- **A demo's tracks follow the kit**: auto sample, no `samplePath`, no `useSynth`, so that changing the kit while a
  demo plays changes its sounds. A drum track always does, a melodic one or an effect unless there is a reason: notes held longer
  than the kits' samples, legato notes that glide, a sound the demo is about (a chiptune lead, a marimba piece), chord stabs that
  a pad of another kind would swallow, held strings that could come out plucked. Each exception is in `FIXED_SOUNDS` with
  its reason (`shipped.rs`: `a_track_of_the_demos_follows_the_kit_but_for_a_reason`,
  `no_drum_track_of_the_demos_has_a_fixed_sound`). A sound no kit holds keeps its preset. A melodic track in auto sample plays, in
  a kit without its instrument, a synth preset of its name drawn at each play.
- **A demo recommends a kit** at the end of its description (`Recommended kit: fm.`): a song, or a pattern no song plays. The
  kit has a sample of each melodic track in auto sample (`every_demo_recommends_a_kit_that_has_its_melodic_sounds`); `matt` for the
  acoustic drums. *Marimba Phasing* and *Objets sonores* have none: their sounds are all fixed. The app does not select it.
- **`10-rock_pop.json` holds a set of parts to assemble**, tagged `rock grooves`, `rock breaks` and `rock fills`: each has
  the same tracks at the same settings, and a fill is one measure (`shipped.rs`: `the_rock_parts_fit_together`). They
  are not tagged `rock`, so that their fills and breaks do not teach the rock style its everyday beats.

## Snapshots

Tests need nothing outside the repository. Expected outputs are Rust snapshots in each
crate's `tests/fixtures/`, each written by an `--ignored` test of the file that checks
it; see `AGENTS.md` for the rules (never edit a snapshot by hand, rewrite one only for
a meant change of behaviour, and note that change below).

| Crate | Snapshots | Inputs |
|---|---|---|
| core | `flat_notes_rust.txt`, `library_rust.json`, `edge_library_rust.json`, `sub_positions_rust.txt`, `draw_order_rust.txt` | `edge_library.json`, `engine_cases.json`, `song.json` |
| dsp | `effect_renders.bin`, `synth_renders.bin` | |
| engine | `analysis_rust.txt`, `mapping_rust.txt`, `pattern_renders.bin`, `synth_editor_rust.txt` | `generated_sounds.json`, `kick.wav` |
| logic | `compose_rust.txt`, `composition_rust.txt`, `generators_rust.txt`, `midi_rust.txt` | `generator_cases.json`, `midi/`, `midi_exports.json` |
| probe | | `synth_presets_0_1_4.json` |

What the tests of several crates share is `ordrumbox-test-support`, a dev-dependency only (nothing that ships
depends on it): a crate's fixtures (`fixture_text`, `fixture_bytes`), the files of `assets/data/`
(`asset_text`), the text snapshots (`TextSnapshot`: the lines are compared before their count, so a failure shows
the first line that differs) and the render snapshots (`RenderSnapshot`, `thin`, within `AUDIO_TOLERANCE`), a
scratch folder of its own for each test (`scratch_dir`, removed at its end) and `rms`. A test adds no copy of these.

### Fuzzing

`fuzz/` feeds the file readers with damaged files made by the million (`cargo-fuzz`, libFuzzer), starting from the
files of the tests: `midi` (the MIDI import), `wav`, `library` (libraries and projects, which must also save as a file
that loads the same) and `kits` (kits and synth presets). A panic, 10 s or 2 GB for one file is a failure. It is a
workspace of its own, outside `cargo test`: it needs nightly Rust, on macOS or Linux.

```sh
rustup toolchain install nightly --profile minimal   # once
cargo install --locked cargo-fuzz                    # once
fuzz/run.sh 60              # the four targets, 60 s each
fuzz/run.sh 600 midi        # one of them, longer
```

`.github/workflows/fuzz.yml` runs it each Monday, 10 minutes a target, and by hand (Actions > Fuzz > Run workflow). What
it finds is a file, in `fuzz/artifacts/<target>/` (in CI, an artifact of the run): `cargo +nightly fuzz run <target>
<file>` plays it again, `cargo +nightly fuzz tmin <target> <file>` makes it smaller. Fix the reader, and add the case to
its tests: the corpus is not committed.

### Sanitizers

`sanitize/` plays the shipped libraries with the window's thread and the audio thread running at the same time, while kits,
patterns, songs, the tempo and the surface of JAM change under the music, and a third thread sends a MIDI clock, followed then
let go. ThreadSanitizer looks for data races between them; RealtimeSanitizer for what may allocate, wait or call the system in
the audio callback. The output must also be finite and stay under full scale. A third check, `late`, plays them as released,
with no sanitizer, and times each audio callback: one that takes more than three quarters of the time its block lasts (128
frames, 2.7 ms) is a failure. It is a workspace of its own, outside `cargo test`: it needs nightly Rust, on macOS or Linux.

```sh
rustup toolchain install nightly --profile minimal   # once
sanitize/run.sh 60              # all three, 60 s each
sanitize/run.sh 300 thread      # one of them, longer (thread, realtime, late)
SEED=42 sanitize/run.sh 60 late # with the same steps as another run
```

What is done under the music (`steps.rs`: the commands, the surface, the clock followed or not, the time between two) is drawn
at random from a seed, new each time and written first; a failure gives the command that runs it again. The seed gives the
same steps for a library, not the same moments: the threads meet otherwise at each run, and a sound drawn by the auto sample
is drawn again. A race may take a few runs to come back. A command added to the app that changes what plays joins `COMMANDS`,
unless it opens a dialog, a file or another program, or draws at random itself.

Each first reports a fault made on purpose (`faults.rs`), else the script fails: a silent check proves nothing. What they do not see:

- the standard library, which is not built with them, and the memory order of the `fence`s of `controller/link.rs`, which
  ThreadSanitizer does not follow;
- a callback kept waiting for a processor: `late` counts the processor time of its thread alone, so that other programs
  running change it little;
- the callback of `cpal` itself: `callback` in `sanitize/src/play.rs` does what `ordrumbox-app/src/audio.rs` does, and changes with it;
- `pthread_mutex_unlock`, left out in `rtsan.supp`: the audio side gives back the locks it took with `try_lock`.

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
and repaints a lane's own values (no change); `ordrumbox-logic/src/editor/songs/automation.rs` undoes and redoes
every kind of lane edit, twice over (the same library each time). No fixture, nothing to rewrite.

### Changes of behaviour

What changed a sound, how a file is read or written, a shipped kit, preset or demo, or a snapshot: each with the
snapshots it rewrote, or "No snapshot changed". A change of the interface alone is not noted here: the user reads it in
`CHANGELOG.md`, the code says how it works. An entry says what was true when it was written; when a later change undoes
part of it, that part is taken out of it, so that no two entries contradict each other.

32 samples of 14 kits are rendered again from the presets whose timbre the warm filter or the oversampled drive (both below) changes, by the
recipe of "Kits", each at its former length: those whose third-octave bands move by 0.25 dB or more on average, once at one level.
`electro/acid-synth-c4` and `acid-bass-c2` change the most. The other samples with a drive, hats and cymbals above all, have the same spectrum,
their waveform alone differing, and stay as they were. Six take 0.2 to 1.1 dB less `gainDb`, to stay under the −24 dB ceiling: the brass
of `808_like`, `modal` and `ghost`, the leads of `606_like`, `trap_808` and `minimal`. A `gainDb` saved by the user stays as saved. No snapshot changed.

The synth's main filter may be warm (`filter.warm`, off unset; `synth/warm_filter.rs`): a soft clipper in its resonance adds damping as the
signal grows, and under a damping of 0.1 (a Q of 10) the resonance is raised, so that it sounds by itself from a Q of 20. It runs at twice the
output's rate, under 80 kHz, and comes out a few samples later; a second filter in parallel is given its input as late. It adds 66 to 99 ns a
frame to a voice that takes 55 to 157 (mono). A preset without it plays as before. It is on in 18 presets: the basses, leads, pad,
clavinet and brass with a lowpass of Q 1.2 or more where it is heard (a difference over −27 dB from the clean filter, at one octave at least of
three), and three resonant hits (`ZAP_PERC`, `IND_PERC`, `DRN_HIT`). It is left off where it is not heard (`BASS_ANALOG`, `BASS_TOUCH`), on the drums
and on the bandpass percussion, whose sound is its resonance: held, it loses up to 11 dB. At C3 `SYNTHPAD_SWEEP` is 1.1 dB lower, `DRN_HIT` 0.9,
the others within 0.3. `mapping_rust.txt` (engine) lists the field in each `synth` line; `warm_filter` and `warm_filter_steep` were added to `synth_renders.bin`.
The drive's higher rates are flushed every 64 samples, where it was each block: the size of the blocks no longer moves the last bits.

The synth's drive is oversampled (`synth/oversampling.rs`): its first stage at four times the output's rate, its second at twice, unless that rate is
80 kHz or more. What it makes past half the rate no longer folds back: 25 dB less at least for a 2 kHz sine at a drive of 90 %, at the same level.
A driven voice comes out a few samples later and costs about 2.4 times as much (39 to 96 ns a frame, mono); one without drive is as it was.
`synth_renders.bin` (the cases with a drive) and `pattern_renders.bin` (`synth_and_effects`) were rewritten.

The synth's amplitude envelope has a hold (`envelope.hold`, 0–0.1 s, 0 unset) between its attack and its decay, which the filter and
modulation envelopes do not have, and its noise may go past the filters and the drive (`noise.direct`), keeping its share of the mix.
A preset without them plays as before: no audio snapshot changed; `mapping_rust.txt` (engine) lists the two fields of each `synth`
line. Two presets use them, `SNAP_BASS` (from `BASS_PLUCK`) and `SNAP_KICK` (from `TR909_KICK`), each about as loud as the one it comes from.

A synth preset, `TRAP_BASS_HARD`: `TRAP_BASS` with its lowpass at 3.5 kHz (600 Hz there) and more drive, a sine sub-oscillator sent past
both (`sub.direct`, `octave` 0), as the folded wave alone loses its fundamental, and legato for its glide. It gives the energy of `TRAP_BASS`
(−24.2 dB). The drop and the glitch break of a new demo song, Hyperpop Rush (`demos/14-modern.json`), play it; its verse plays
`TRAP_BASS`. Another new song, Laid-back Trap (`demos/07-hiphop.json`), plays it throughout. No snapshot changed.

The master bus ends with a limiter that reads 1.5 ms ahead (`master_bus/limiter.rs`, `ceiling`, −1 dB), where it rounded what was over
0.9, and has a colour before its volume (`master_bus/color.rs`): `presence` (0.4), a lift of the mids and highs, then `saturation` (0.5),
a tape saturation over 150 Hz. Its compressor is softer by default (−24 dB, 3:1, 20 ms, 200 ms, knee 12, makeup 12, where it was −18 dB, 8:1,
2 ms, 80 ms, 3, 8), its low cut lower (20 Hz, where 35 Hz), its high cut (18.5 kHz) gone: a `hicut` in `settings.json` is read past. The demo songs play at −13 LUFS, the median, where
they were at −16.6. A master saved in `settings.json` keeps the values it has, and takes the defaults of the new ones. The mix comes out of the engine
late (`Engine::latency_frames`), after the tracks split from it; the offline renders take it off. Each stage has a switch
(`lowcutOn`, `presenceOn`, `saturationOn`, `limiterOn`, beside `compBypass`), a share that glides over 20 ms: `compBypass` leaves out the
compressor with its pre-gain and makeup only, where it left out the low cut too. Without the limiter the mix is as late, and clips at
full scale. `effect_renders.bin` (the master's cases, `colour_alone` added) and `pattern_renders.bin` were rewritten.

The master's compressor can work in three bands (`multiband`, 0 by default; `master_bus/bands.rs`), split at 140 Hz and 2.5 kHz, their
thresholds under the compressor's by what keeps the balance of the median demo song. At 0 the bands are not run, and nothing changes; `three_bands` was added to `effect_renders.bin`.

A WAV export goes through the master set in the mixer (`RenderSetup::master`), where it had the default one, and starts with the master and
the returns at their settings (`AudioSide::settle_output`), where the returns glided to them from their defaults over 20 ms. With the
default settings nothing changes.

The fade of the sound a PANIC cuts (5 ms) takes only the room a sound started meanwhile leaves under full scale: added after the
master's limiter, it could go over it. Alone, it is as it was. No snapshot changed.

A track in auto sample whose kit has neither its instrument nor a variant of it, and with no synth preset of its name, plays a
catalog substitute of the selected kit (`subst`, in its order) before another kit's sample of its instrument, where it was the
other way round. A melodic track takes only a melodic substitute there. 368 rows of `assign_tests/data.rs` were rewritten. The
sirens of the demos (`SYNTHEFFECT`) name their sample, `zap/siren-c4.wav`, to keep it in every kit. No snapshot changed.

246 melodic tracks of the demos and the starter library (basses, pianos, organs, brass, guitars, leads, bells, marimbas, a few pads) are in auto
sample, where they had a synth preset or, in Feature Demo, a fixed sample ("Demos"). The volume of the dub guitars, of the
Reggaeton piano and of the basses of Minimal Deep Tech, Dub Digital Riddim and Acid Squelch was lowered to match. A user's library keeps its
own copies as they are. No snapshot changed.

Five kits have a melodic percussion (`CROMAPERC`), which none had, rendered from five new presets: a marimba in `latin_perc`
(`LAT_MARIMBA`), a vibraphone in `modal` (`MOD_VIBES`), a bell in `metallic` (`MTL_BELL`), a glass bell in `fm` (`FM_BELL`) and
a chip bell in `8bits` (`CHIP_BELL`). `assign_tests/data.rs` has no such track, no row changed. No snapshot changed.

Fifteen kits have 47 more melodic samples (basses, pianos, organs, leads, pads, bells, marimbas, brass, guitars), rendered from the
presets the demos had ("Kits": the table of the presets). A melodic track in auto sample plays them in those kits, where it drew a synth
preset, and a guitar track borrows one of two more guitars in the others: their rows of `assign_tests/data.rs` were rewritten, and
those of an unknown name, which can draw any sample. The dub guitars and the warm pads of Future Bass and Trance Supersaw are a little
louder, the lead of Electro-Punk Loop softer. No snapshot changed.

`vintage60` has a string ensemble and `modal` a pizzicato (`STRINGS`), `zap` a dub siren (`SYNTHEFFECT`), which no kit had, rendered
from `STRINGS_ENSEMBLE`, `STRINGS_PIZZ` and `DUB_SIREN`. No
row of `assign_tests/data.rs` and no snapshot changed.

In a track, a `loopLength` or a `chokeGroup` of 0 is read as none (`Track::given_value`), from a file or an edit, and is not
written back: the engine played the whole track, but Orbit showed a loop of a step, and an edit put a group of 0 in group 1. An
edit keeps `probability` within 0 to 1, as a note's. Eleven spellings of keys are read no more (`probPitch` to `probArp`,
`everyOffset`): they were written for a day, before the first release; the web version's (`prob_pitch`...) still are. No
snapshot changed.

The loading of a library that is not an object, of a song's or a project's text that is none, of an arpeggio of more notes than it
plays, and of a synth preset's unknown names (`synth_preset/issues.rs`) is reported; what plays is the same. No snapshot changed.

The samples of a kit that changes are posted to the engine with the pass and the key map that name them (`Controller::set_bank`),
and a synth note held reads its random wave from the bank it started in. Each build of a pass has a number (`Pass::build`), which
the engine publishes: a rebuild it was given too late, the next pass having started, is seen and made again
(`Controller::is_edit_missed`). No snapshot changed.

`settings.json` has a `toasts` key, `true` or `false`, written when they are turned on or off; without it they are shown. No
snapshot changed.

A track both muted and soloed is heard in its pattern, as it was in a song and in the MIDI files: its solo wins, by one rule
(`switch::is_silenced`) for the tracks and the rows, whatever plays, exports or shows them. A clip's energy follows it too: the
light hits go to a track that is heard, where they could go to one a solo silences. `strip_settings` leaves the mute to its
callers, so a muted track is heard when it is auditioned, as said below. Rewritten: `mapping_rust.txt`, the `volume` of the
muted track `L` (1.7, its own; it was 0).

A track silenced by another's solo still plays, unheard, as the sidechain key of a track that is heard, in a pattern and in a
song (`Event::is_key_only`): the track soloed was not ducked any more, nor its compressor keyed. A track muted keys nothing,
as before. No snapshot changed.

A PANIC cuts the tails too: the tracks' reverbs and delays, the shared echo and reverb and the binaural reflections forget
what they hold (`Strip::silence`, `Binaural::silence`, `Returns::silence`), where they rang on. What was heard last goes to
0 in 5 ms (`engine/landing.rs`) instead of dropping at once. No snapshot changed.

The Funk Song of `library.json` and `demos/06-funk_disco.json` plays its synths at the level of its drums: the presets were
lowered ("The basses and melodic sounds are leveled against the drums", below) and its track volumes were not raised. BASS
goes from 0.12 to 0.62, PIANO from 0.13 to 0.38, BRASS from 0.12 to 0.42: -3, -3 and -5 LU against its kick (-17, -12 and
-15 before). The bass's volume lane in the outro starts from the new volume. The starter library's tempo is that song's,
100 BPM (it was 120). No snapshot changed.

The kits rendered by the synth are rendered again where they no longer matched it, by the recipe of "Kits": 116 of 238
samples, in every such kit but `fm`, `zap` and `drone`. Nearly all have a drive, whose two stages (below) came after the
kits; `industrial` changes the most, the others little. `latin_perc/lo_timbal` takes a `gainDb` of −0.5, to stay within
4.5 dB of its preset. The notes of nine samples (`rootMidi`) are those heard: the basses of `vintage60` and `8bits` were
an octave high (48 → 36), so their MIDI export was too; `punch_synth/kick`, `metallic/kick`, `glitch/kick`,
`latin_perc/hi_congas` and the three toms of `vintage60` were one to four semitones off. The bass of `generated`, not
rendered by the synth, was an octave low (36 → 48): it is the same file as its guitar. The cowbells of `8bits` and
`electro` are tuned to C5, the C nearest their lowest partial, by a `transpose` (−0.55 and −3.55 semitones; `rootMidi`
72): the WAV files are the same, renamed from `cow.wav` to `cow-c5.wav`. A track, a song or a kit saved with the former
path finds them (`renamed_samples.rs`); the table of `assign_tests/data.rs` has the new names. A sample of the user's
saved `kits.json` takes the shipped `rootMidi` of its file at start (`update_root_notes`), unless the user's samples
folder holds that file; its other settings stay as saved. No snapshot changed.

The synth has where each oscillator's cycle starts (`phase.vco1` to `phase.vco3`), whether each mono note starts them
again (`phase.restart`), and the sub-oscillator's octave (`sub.octave`) and way past the filters (`sub.direct`). A
preset without them plays as before (`synth_renders.bin` unchanged); `ordrumbox-engine`'s `mapping_rust.txt` and
`synth_editor_rust.txt` were rewritten for the new fields and cards alone. Five presets use them. `BASS_ANALOG`,
`BASS_PLUCK`, `BASS_TOUCH` and `BASS_WOBBLE`: the fundamental comes from a direct sub at oscillator 1's octave, under
a highpass at 130 Hz on the detuned saws, which made it fall by 11 to 16 dB along a held C3; it now stays within 5 dB
(7 dB at C4). `BASS_BITE`, whose saw and square cancelled their fundamental at the note's start (−44 dB, 30 under the
others): a direct sub too, oscillator 2 at −3 cents instead of −6. `BASS_TOUCH` is darker played softly (velocity on
`filter.open`), to answer the velocity as much as before. All stay at the −24 dB ceiling of `balance.rs`.

Ten bass presets reworked (`BASS_ANALOG`, `BASS_BITE`, `BASS_FM`, `BASS_PLUCK`, `BASS_SQUARE`, `BASS_SUB`,
`BASS_TOUCH`, `BASS_WOBBLE`, `SR601_BASS`, `TRAP_BASS`), all at the −24 dB ceiling of `balance.rs`: `BASS_TOUCH`,
`BASS_WOBBLE` and `TRAP_BASS` played 3.5 to 4 dB under it. The sine basses have a body: what they give over 150 Hz, all a
small speaker plays of them, goes from between −43 and −46 dB to about −35 dB (a kick: −31 to −38 dB), from a folded
second oscillator, more FM or more drive. Their attack is a short burst of noise (the modulation envelope on
`noise.mix`) or a fast pitch fall. The velocity opens the filter from lower and further up. `TRAP_BASS` was tuned a major
third high (`detune` 400) and an octave under the other basses: a C3 now plays C2, as theirs, so Drift Phonk and Footwork
have their 808 in tune. `trap_808/bass.wav` (now root C2, `rootMidi` 36) and `vintage60/bass-c3.wav` are rendered again
from them. A preset the user edited keeps its own copy. No snapshot changed.

What a MIDI import says counts in words (`1 track`, `8 tracks`, not `8 track(s)`); what it reads is the same.
`ordrumbox-logic`'s `midi_rust.txt` was rewritten: its `message` lines only.

A track takes six more LFOs (`probabilityLfo`, `decayLfo`, `echoSendLfo`, `reverbSendLfo`, `delayMixLfo`,
`delayFeedbackLfo`), and an LFO a `sync`, the length of its cycle (`ordrumbox_core::lfo::SYNC_RATES`), over its `freq`. A
`freq` past 2 still plays at 2: shipped demos have some, up to 10. Each hit draws its chance from the probability LFO at its
own tick. A song lane or a move of Perform on a send takes the place of its LFO only where it sets a level. No snapshot changed.

The MIDI exports read a track's volume and transpose LFOs at the tick of the file (`note_event`), as playback does at the
transport's: they read them at the tick of the loop, or of the clip's repetition, so that a cycle longer than it started
again each time. A single loop is written as before. No snapshot changed.

A hit's stereo position is the exact mean of the note and track pans (`Hit::playback_pan`): it was floored to the
hundredth, which put every pan between two hundredths up to 0.01 further left (and, through the rounding of 0.57 × 100 to
56.999…, a track and a note both at 0.57 at 0.56). No snapshot changed: no render of `pattern_renders.bin` has such a pan.

The stems of a song are its strips, one per track name (`offline::stem_names`): they were counted and named by the place
of the tracks in the patterns, so the files exported change. A track's MIDI key is that of the instrument whose id it is,
its number left out (`Catalog::by_track_name`), before the first one whose patterns fit, in the file as live; PERC, not a
drum in the catalog, goes to its GM key too. In `instruments.json`, keys 43, 47, 52, 53 and 55 are LO_TOM, MTOM, CRASH,
RIDE and CRASH (they were PERC), and CHHK is 44 (it was 42). The file rounds a key (it cut it), leaves out a silent track
that shares its name with one that plays, and writes no program on the drum channel. The import counts the notes it moves
to a step. Rewrote `midi_rust.txt`: the messages of three imports, the track names of two, and the exports with a
fractional pitch (`salsagroovy`, `ragga`, `rap`, `electro`, `house2`, `midi-edge`) or with HIT and RIMSHOT (`dub-roots`).
`tests/instruments.rs` (core) has the new keys.

What a file gives is held to what plays, and said (an `Issue`): a pass to `MAX_PASS_HITS` hits (the notes past them are
left out), a kit sample's gain, tune, decay, attack and hold to their knob's range (the shipped kits are within them), a
note folded past the last beat to the first one, a `retriggerRate` that rounds to 0 to its default; a style's weight that
cannot be read is 0 on its own step. A WAV file whose frames are not as long as its samples is refused. A MIDI data byte
keeps its low 7 bits, a meta event the bytes of its track. A kit that replaces another lists the files it does not play as
`removed` (`put_kit`). A sample is normalized by its louder channel, not by its mono mix. `tests/library.rs` (core) expects
one more line, the clip of `edge_library.json` that starts at 3.7. No snapshot changed.

The note variation offers only what changes how a note plays (`NoteOp::changes`): not a retrigger of one hit on a plain
note, nor a Euclidean fill of one pulse or with no free step before the next note. Their cost goes to other variations, so
every track with a note variation varies differently. Rewrote `flat_notes_rust.txt`, its cases with a note variation.

DRUMS and the drums' auto mode write the drum tracks alone (`generate_drums`): they no longer draw a key and a scale, nor
the bass and chord lines, nor remove the melodic tracks without a note. The loop of a generated melodic line, and its
notes, stay within the track (`loop_point`), where a track under four beats got a loop of four. The variation finds a note
off the grid by its place on it (`played_steps`), so patterns with shifted notes and a hit variation vary differently; the
energy of a clip drops the hits it chose (`drop_weakest`), not the first of their tick. Rewrote `generators_rust.txt`:
its `toggles`, and the melodic tracks under four beats, cut at their end.

Compact tracks (`Track::compact_loop`) compares what the engine plays over the whole pattern, not only over the steps the
track has: a loop it cannot shorten without changing what plays stays. Steps per beat changed, a loop is scaled to the
same length in beats, to the nearest step (`Editor::set_steps_per_beat`), where it kept its number of steps. An edit that
would make a song longer than a file may hold (`MAX_LOADED_MEASURES`) is refused. No snapshot changed.

An empty `instrument` or `style` in a preset of the library is a tag the user took off a factory preset: absent, it is
taken from the factory's (`inherit_tags`). A track auditioned while the pass playing silences it opens its strip until that
pass ends (`Engine::preview`). No snapshot changed.

A strip's, a return's or the master's parameter that glides ends on its target (`SETTLED_SHARE`, a millionth of its range):
rounding held it a denormal away, so a hard clip, a bitcrush, a compressor or a saturation turned off while playing stayed
on. A send closed is closed too, so the returns now rest after `IDLE_SECONDS` of silence and the echo's wow stops with
them: the later echo throws of the demo song waver differently, at the same level. A stage of a strip that is off is put
at rest (`strip/rest.rs`), the binaural placement as it comes back. The damping of a synth's filter stage goes down to a
24 dB/oct filter's at a Q of 24 (`K_RANGE`), where it stopped at a Q of 20: a Q over 20, or over 10.8 at 24 dB/oct, rings
more; of the shipped presets only the noise of `MOD_RIMSHOT` (Q 24) is, its peak at 0.202 for 0.200. In
`synth_renders.bin`, the `busy_*` cases with a route that did nothing (an LFO at 0 Hz, a release past the end, no FM) are
given one that does, and rewritten; no other render changed.

A MIDI clock followed (`Engine::follow`): a drift of up to 20 ms is made up over a tenth of a second, each note played
once, where any drift past 32 frames moved playback at once, over its notes. A pass says at which tick of the transport it
starts (`Pass::transport_tick`), so a loop is followed in rounds of its own length; its LFOs run from that tick. A pattern
started again from its top starts its LFOs at 0, whatever the pass before it started from. No snapshot changed.

Each round of a song plays as its first (`Song::active_clips_at`): a clip whose length is not a whole number of its
pattern's repetitions went on, on the next round, from where it was cut or later, as it was counted on the unwrapped
transport. A clip's repetitions, which its cycles and draws follow, now count on from its own last one. The rows past a
song's end of the tables of `ordrumbox-core/tests/song_clips.rs` are rewritten; no render snapshot changed.

A pass starts with its strips where its LFOs, its song's lanes and Perform's moves have them (`Engine::load`), not at the
tracks' own settings until the next quantum, and a note without a lock leaves the cutoff to its LFO: renders with an LFO
or a lane on the volume, the pan, the filter or a send differ for a few milliseconds at each pass's start. A pass built
again goes on from the same place of its pattern (`Pass::frame_going_on`), not from the same frame, and a voice whose
sample is not the same in a new bank fades out from the old one. No snapshot changed: no render of
`pattern_renders.bin` has an LFO or a lane.

A sample of a float WAV file that is not a finite number (NaN, infinity) is read as silence (`wav::finite`), and the
master bus starts again from silence at the block after one that got into its state (`MasterBus::recover`): one such
sample cut the sound for good. A render of more than 8 GB (`offline::MAX_RENDER_BYTES`: a mix of over six hours, stems
of less by their number) is refused by the exports. No snapshot changed.

A setting of a note or a track that rounds to its default, in a file that keeps 2 decimals, is left out of the save
(`record::rounded_fields`): a velocity of 0.802 was written 0.8, the default, then dropped by the save after. What
loads is the same. No snapshot changed.

Four colour schemes are removed: Amber, Deep sea, Crimson and Toxic (`theme::SCHEMES`). Shift + C cycles Indigo,
Graphite, High contrast and Cartoon; each keeps its number in `settings.json` (`colorScheme` 1, 6, 7, 8, now a field
of `Scheme`), so a saved choice stays. Cartoon is the default of a new installation (`theme::DEFAULT_SCHEME`), and a
removed number (2 to 5) is reported at start, Cartoon used. No snapshot changed.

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
drive play at their level without that step: `SYNTHLEAD_SAW` (`masterVolume` 0.5 → 0.46), `ORGAN_DRAWBAR` (0.53 →
0.47), `SR601_LEAD` (0.32 → 0.26) and five basses are back under the ceiling of
`ordrumbox-probe/tests/shipped.rs` (−24 dB). Rewrote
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

`electro` and `8bits` are rendered from factory presets, by the recipe of "Kits", instead of presets that were
not kept. `electro` has thirteen new presets, `ELEC_*` (808-style drums, rototoms, an acid bass and synth, a
Rhodes), tuned with `ordrumbox-probe wav` against its former samples; `8bits` keeps `CHIP_KICK`, `CHIP_SNARE`,
`CHIP_TOM`, `CHIP_HAT`, `CHIP_BASS`, `CHIP_LEAD` and `CHIP_PULSE`, and has seven new ones for the rest
(`CHIP_OHH`, `CHIP_CLAP`, `CHIP_COWBELL`, `CHIP_CRASH`, `CHIP_KEYS`, `CHIP_BRASS`, `CHIP_PAD`). The 27 files keep
their names and `kits.json` is unchanged, so `assign_tests/data.rs` is too; each is cut 30 ms after its end at
−60 dB, so most are shorter than before. No snapshot changed.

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

The text size (UI-15); no snapshot changed:

- `Zoom` has a `TextSize` (`text_size.rs`, `textSize` in `settings.json`): `Zoom::base` is the display's scale plus
  its quarters (0, 1, 2); `uiZoom` now counts from that base, and Ctrl+0 comes back to it. Preferences has a Text
  size row before OK.

Pattern groove (UI-05); no snapshot changed:

- A pattern has a groove and an amount (`groove`, `grooveAmount` in its JSON, written only when set), which the GENERATE card sets (groove list, Groove knob). A track plays it unless it has a groove of its own: a
  track's `groove` is now optional, absent meaning the pattern's. A file's track with a groove written keeps it as
  its own; one with none, or an old straight `swingResolution`, plays the pattern's, straight in those files.
- The track's groove list starts with *Pattern*. Its Amount shows the amount the track plays; moved on a track
  that plays the pattern's groove, it makes that groove the track's own (`Editor::update_track`).
- The generators set a swing as the track's own only when the style swings; otherwise the track plays the
  pattern's groove (it was straight of its own). Style learning reads the groove each drum track plays.
- New groove presets: Pushed, Ghost notes, Funk 16th, House 16th, Samba, Loose, Drunk.
- MCP: `setPatternGroove`; `loadPattern` answers the pattern's `groove` and `grooveAmount`.

A song keeps the order of its rows (`rowOrder`, written only once a row is moved); moving a row no longer reorders the
library's patterns. No snapshot changed.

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
- The synth's filter Q goes to 24 in the sound as on its knobs; it stopped at 20. No snapshot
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
unchanged, but for the scales. Newly reported, the default kept: a library's `info` or `patterns` of the wrong type; a
project's `selectedPattern` or `selectedSong` that is not a whole number from 0 (a fraction used to be cut, a negative
to become 0 unsaid); a song clip's `startMeasure` or `measureCount` that is not a number, a negative start or a count
of 0 or less; a pattern `id` that is not text; arpeggio intervals that are not numbers, or an `intervals` that is not
a list (`arp::problem`: the arpeggio plays as before); a kit with no `samples` list, and a sample's values of the
wrong type (`kits.json` and mapping files: the message of Load and Import says the first); a synth preset, a group of
one or a value of a group no patch can read (`SynthPresets::issues`, at start). `scales.json` has one reader,
`Scales::from_json`: a scale whose `scaleSteps` is not a list of whole numbers is not used (the note editor's arpeggio
scales used to read a non-number as 0), and is said at start. An MCP `createSynthPreset` from a preset that is not an
object is refused (it used to start from nothing). `tests/library.rs` (core) expects one more line, the clip of
`edge_library.json` that starts at −3; `tests/flat_notes.rs` (core) expects the issue of the `"x"` interval of
`engine_cases.json`. No snapshot changed.

A MIDI import says what the file did not hold whole: the message counts the events cut short by the end of the
file and the data bytes with no running status, which are skipped (they used to be read as a note of status 0, which
nothing played). `midi_rust.txt` rewrote one line, the message of `truncated.mid`; its events and patterns are
unchanged.

A preset's `bypassPitchEnv` (new, read only when true) plays its pitch envelope with no swing, its decay kept. A preset
without it plays as before. No snapshot changed.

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

Tracks can send to two shared returns, a tape echo and a spring reverb (`ordrumbox-dsp/src/returns.rs`,
`ordrumbox-engine/src/engine/returns.rs`): `echoSend` and `reverbSend`, 0 by default, taken after the strip's volume
and pan; each return is a `Strip` with a `dry` level of 0 (a new strip setting, 1 by default: the strips play as
before). The returns' settings are `settings.returns` (`ReturnSettings`), the echo's time in beats at the tempo of the
pass playing. With every send at 0 the returns stay silent: no snapshot changed.

A synth note is 3 dB quieter: its level (`peak_level`, `synth_preset/patch.rs`) is trimmed by `SYNTH_TRIM`, −3 dB, the
peak a kit sample is normalised to, so a synth at full velocity peaks where a sample does instead of 3 dB above it.
Presets and patterns are unchanged. This rewrote `mapping_rust.txt` (engine: the `velocity` of each `synth` line,
×0.708, nothing else) and `pattern_renders.bin` (engine); `synth_renders.bin` (dsp) renders patches directly and is
unchanged.

The synth has three chip controls, read from a preset when present and written only once set (like `filter.slope`):
`vco1`..`vco3` `width` (the pulse width of a square wave, 0.5 the plain square) and, in `noise`, `mode` (`white`,
`long`, `short`: the 15- and 7-bit shift registers of an 8-bit console) and `rate` (its clock, Hz). A preset without
them plays as before: the audio snapshots are unchanged. The factory presets `CHIP_*` use them; `vco1`..`vco3` `width`
and `noise.rate` are also targets of the matrix (`vcoN.width`, `noise.rate`, after the others in `LfoTarget::ALL`, so
no code moved), which rewrote `synth_editor_rust.txt` (engine: more targets in the LFO lines; the audio renders are
unchanged). Their names keep them out of the auto-assign, so no row of `assign_tests/data.rs` changed.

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
(`ordrumbox-dsp/src/synth/pitch_env.rs`, `cross_mod.rs`). `pitchEnv` (`amount`, −48 to 48 semitones, and `decay`, 5 ms
to 1 s, the time to fall to a hundredth) is a group of the editor's defaults, with a card of its own; `vco2` `ring`
(0–1) and `sync` (`off`, `vco1`) are written only once set, like `width`. `pitchEnv.amount`, `pitchEnv.decay` and
`vco2.ring` are targets of the matrix, after the others in `LfoTarget::ALL`. A preset without them plays as before:
the audio snapshots are unchanged. This rewrote `synth_editor_rust.txt` (engine: the `pitchEnv` group in each hydrated
preset and its card, the three targets in the LFO lines).

The factory presets whose modulation envelope swept the pitch (attack of 5 ms at most: the kicks, toms and electronic
snares of `TR808_*`, `TR909_*`, `TR606_*`, `SDS_*`, `TRAP_*`, `MIN_*`, `PUNCH_*`, `CHIP_*` and `KICK_SYNTH`) use the
pitch envelope instead: 12 semitones, a decay of 1.37 × the old one (the same time to fall to half the sweep; the
curve is exponential, not cubic), and the modulation envelope no longer moves the pitch. `LAT_CUICA`, whose sweep
rises first, keeps its modulation envelope. The kicks and toms also get a matrix line velocity → `pitchEnv.amount`
(0.1): 10 semitones and the line give 12 at a velocity of 0.8, more on a harder hit. `LAT_COWBELL` and `COWBELL_SYNTH`
have `vco2.ring` at 0.35. On the cymbals, ring modulation changed nothing the probe measures (their noise and
band-pass make the sound), so they are as they were. The kit samples rendered from these presets (26 files of
`808_like`, `909_like`, `606_like`, `simmons_like`, `trap_808`, `minimal`, `punch_synth`, `8bits`, `latin_perc`) were
rendered again with the recipe of "Kits rendered by the synth", cut to their former length; the same recipe gives the
former files back, bit for bit, from the former presets. Their note stays within a third of a semitone, their decay
within 6 ms and their level within 0.7 dB; the measured sweep differs by its curve (`ordrumbox-probe compare`). No
snapshot changed.

The factory preset `SYNTHLEAD_SYNC` is a hard-sync lead: `vco2` a sawtooth an octave up, synced to `vco1`, swept 7
semitones down at each note by the modulation envelope through the matrix, brighter with the velocity, drifting with
LFO1. Added last of its instrument, it changed the last pick of the auto-assign, so the `SYNTHLEAD` rows of
`assign_tests/data.rs` were rewritten.

The synth editor has a `matrix` group (`source1`..`source11`, `target1`..`target11`, `amount1`..`amount11`) in its
defaults, so a hydrated preset holds it and the editor has a Matrix card. This rewrote `synth_editor_rust.txt`
(engine); the audio renders are unchanged, a preset whose lines are all `off` adds nothing to any control.

Four factory presets use the matrix (`BASS_TOUCH`, `BASS_WOBBLE`, `SYNTHPAD_DRIFT`, `PIANO_KEYBELL`). Added last of
their instruments, they changed the last pick of the auto-assign for `BASS`, `SYNTHPAD` and `PIANO` tracks: those rows
of `assign_tests/data.rs` were rewritten.

The synth editor has a `unison` group (`count`, `detune`, `spread`) in its defaults, so a hydrated preset holds it and
the editor has a Unison card. This rewrote `synth_editor_rust.txt` (engine); the audio renders are unchanged, a preset
without the group has one layer. The factory preset `SYNTHLEAD_SUPERSAW` comes with it: it changed the last pick of
the auto-assign, so the `SYNTHLEAD` rows of `assign_tests/data.rs` were rewritten.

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

A track's delay is now set up (time, mode, feedback) even when its amount is 0, and the strip has a `reverb_on` and a
`delay_on` flag (0 for the `none` types), so that an effect the pattern leaves silent can be raised while it plays.
This rewrote `mapping_rust.txt` (engine); the audio renders are unchanged.

A retrigger now fades: a note's `retriggerFade` (0–1, 0.6 by default, the Fade fader of the note editor's Retrigger
card) lowers each repeat's velocity by `fade × i / count`, so at 1 the repeats step down towards silence and at 0 they
all play at the note's velocity. Arpeggio notes and euclidean fills do not fade. Saved notes without the key take 0.6.
This rewrote `flat_notes_rust.txt` (core) and `midi_rust.txt` (logic).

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

A file's numbers are bounded when it loads. A setting past ±1e9 is reported and takes its
default. So is a length past what a file may hold: 1024 beats for a pattern or a track,
96 steps a beat, 98304 steps for a loop, beat 1024 and step 98304 for a note's place
(either side of 0), 64 hits for a retrigger. A song's clip that ends past measure 10000
is left out and reported, a loop past it is no loop. A synth preset's levels (master
volume, oscillator and sub gains, noise mix) are brought inside 0–1, the range of their
controls. These used to be taken as written: a track of a billion beats ran out of
memory, a level of 1e308 played samples that were not numbers. No snapshot changed.

A note has a length and a shift. `lengthSteps` (1 by default, in steps of its track, may be a fraction) is how long it
is held: a synth note before its release, the MIDI note sent to the MIDI output, the note a MIDI export writes; a
sample plays to its own end. `shiftSteps` (0 by default, half a step either way) moves the note and its repeats off
the grid, in the hits themselves (`expand_hits`), so every reader of the hits gets it. A MIDI note sent or exported
used to last a 16th whatever the track's grid; it now lasts a step of its track, so the notes of tracks that are not 4
steps a beat changed length. This rewrote the export lines of `midi_rust.txt` (logic); the audio renders and
`flat_notes_rust.txt` are unchanged. Play > Record off the grid keeps a recorded note's timing as its shift (off by
default). A MIDI import reads no shift.

A note has parameter locks: `filterLock` (0–1, 20 Hz to 20 kHz by octaves), `reverbLock` and `delayLock` (0–1, the
track's mix), each an `Option`, absent by default. `build_pass` gives the events of a track that has any lock a
`StripLock` (`strip_settings.rs`): the values the note locks, held until the track's next note. The engine applies it
at the event's frame to the strip's target and to its current settings at once (a voice start, not a ramp); a lock
switches on the lowpass filter or the room reverb a track has off, not a delay of type none. It holds over the track's
LFOs and the song's lanes. No snapshot changed.

A song's automation lanes can set a track's pan, filter cutoff and Q (`AutomationTarget::Pan`, `Cutoff`, `Q`,
keys `pan`, `cutoff`, `q`), as its volume: `AutomationTarget::to_control` and `from_control` convert a lane's 0 to 1
to the control's unit (the cutoff logarithmic, 20 Hz to 20 kHz). The engine sets them tick by tick over the track's
LFO where they change in a pass (`song_strips.rs`, `set_per_tick`); a cutoff lane switches on the filter of a track
whose filter is off. The mixer's pan knob and the track editor's pan, cutoff and Q knobs write or take back their
lanes as the fader does; any control held while recording writes on (only the grid's volume slider did). Without
lanes nothing changes: no snapshot changed.

Lanes also set a track's sends and effect amounts (`EchoSend`, `ReverbSend`, `ReverbMix`, `DelayMix`, `DelayFeedback`,
`Saturation`, `Bitcrush`, `HardClip`, `CompMix`), linear over the track field's range (`Track::value_range`). What
each target is moved to `ordrumbox-core/src/automation/target.rs`. The engine carries them tick by tick in
`StripLfo::controls` (`strip_control`, `set_strip_control`), which the strip approaches once a quantum: the render
path is unchanged. Without lanes nothing changes: no snapshot changed.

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

No sample and no instrument are `None`, no longer a word. A track's `sample_path` is an `Option`: the web version's
`"NOT_DEFINED"` and an empty `samplePath` are read as none, and not written (an empty one was written back before). A
kit sample's `key` is an `Option`: an empty or `"NOT_FOUND"` key is read as none and written as `"NOT_FOUND"` (an
empty one was written back before). MCP answers give such a key, or a track's missing sample, as `null`; the kit's
instrument menu shows it as `—`, and only an id of the catalog can be chosen. A catalog entry without an id is left
out. No snapshot changed.

A pattern's tags are styles or features (`ordrumbox-core/src/tags.rs`, `FEATURE_TAGS`): `Pattern::style_tag` is its
first tag that is not a feature. `compose::learn` learns a style from style tags only, so the feature tags no longer
show as learned styles; `Editor::set_pattern_tags` keeps tags normalized (`tags::normalize`: lower case, no repeats).
The demo library's tags are cleaned: `default`, `song` and `sends` removed, `exp` renamed `experimental`, the two
`polyrhythm` patterns given `experimental` as style. No snapshot changed.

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

The kit is part of the library (`Library::kit`, the key `kit` of a library and of a project file, written when set):
`Editor::set_kit` is an undo step (`Change::Kit`). A kit chosen by the user (`Session::choose_kit`: the KIT list, the
kit keys, a random kit, `selectKit`, a kit folder imported) is played and kept; after an undo, a library or a project
loaded, `Session::follow_kit` plays the library's kit (once per library revision, as `refresh_synths`). The project's
name and description are undo steps too (`set_library_info`, `Change::Info`; `setProjectInfo` one step for both).
Deleting a synth preset, already an undo step, no longer asks first. A file without `kit` keeps the kit in use: no
snapshot changed.

A sample's loop has points of its own (`SampleShape::loop_start`, `loop_end`; `loopStart`, `loopEnd` in `kits.json`,
ms): the voice plays from the region's start (its end, reversed) into the loop, then wraps at the loop's edge ahead
(`SampleVoice`: the stop bounds are the loop's edge ahead and the region's edge behind, so the test per frame is the
same; `LoopSpan` wraps and crossfades). Without them the loop is the region, as before: no snapshot changed, the
voice's output bit-identical and its speed the same in release (5.1 ns a looping frame). The waveform's handles
(`session_wave_drag.rs`, `sample_overlay::Handle`) drag the start, the end, the loop's points and the end of the
decay; the points snap to the nearest zero crossing within 3 ms (`SampleBuffer::nearest_zero_crossing`).

The shipped kits were renewed (see "Kits"): `808_like`, `909_like`, `606_like`, `cr78_like`, `simmons_like`,
`latin_perc`, `trap_808`, `minimal`, `vintage60` and `punch_synth` are new, rendered from synth presets; `8bits` and
`electro` are rendered again (`electro` with two rototoms, `lo_tom.wav` and `hi_tom.wav`); `human` has a new kick and
snare; `matt` has no crash (its `CRASH` tracks play `CRASH_SYNTH`); `real`, `open`, `ropen`, `punchy` and `vintage` are
gone. Each change rewrote `assign_tests/data.rs`, as a meant change. No other snapshot changed.

`matt` has a bass (`bass_c2.wav`, C2) and a guitar (`gtr_c3.wav`, C3), repaired by `ordrumbox-probe fix`: its `BASS`
tracks play the bass instead of a synth preset, and the `GUITAR` tracks of the kits without one borrow the guitar
instead of playing `BASS_ANALOG`. `assign_tests/data.rs` rewritten, as a meant change (34 rows).

The kit list is built from the folders of `assets/kits/` (`kits_from_folders`), `kits.json` only describing them.
Before, the user's `kits.json`, once written, replaced the shipped one whole, so new shipped kits and samples did not
appear; a shipped sample the user removed before this change comes back once. No snapshot changed.

The random wave (`rnd`) of the synth's oscillators no longer draws pseudo-random values: each cycle holds a frame
of the track's sample, reading it from the start at every note and moving on by 0.618 of the sample a cycle
(`GOLDEN_STEP`), looping over it (`held_value`, `ordrumbox-dsp/src/synth/oscillator.rs`; `SynthVoice::render` takes
the frames). The step spreads the frames read over the whole sample; one frame a cycle, tried first, read only the
silence before its sound. The wave sounds as the pseudo-random one does, 10 to 20 dB quieter (the level of the
sample). The track's sample is the one its `samplePath` names, else the first sample of its instrument in the
selected kit (`track_sample`, `ordrumbox-engine/src/assign.rs`); `TrackSound::Synth` and `SynthStart` carry it.
With no sample (`ordrumbox-probe`, the DSP tests), it draws the pseudo-random values as before. The LFOs' random wave
is unchanged. No snapshot changed: none plays an oscillator's random wave through the engine.

A track's `filterType` and `delayType` are types of their own (`FilterType`, `DelayType`,
`ordrumbox-core/src/effect_types.rs`), read and written under the same names. An unknown name is now an `Issue` that
lists the names known, and the default is kept: an unknown `filterType` is `allpass` (the filter is skipped; it used
to play as a lowpass, unsaid, and was saved back as it was), an unknown `delayType` is `tape` (as it played before,
now said, and saved as `tape`). An MCP `updateTrack` with an unknown name is refused as of the wrong type. The strip's
switches and modes stay `f32`, as the doc of `audio_params!` says why. `mapping_rust.txt` (engine) rewrote one line,
edge track `N` (its `weird` filter now skipped: cutoff 20000), and `tests/mapping.rs` expects its two issues.

The synth editor has no tabs: every card is on one screen, in the order of `synth_model::GROUP_ORDER`, what makes the
sound, then what moves it. This rewrote the card lines of `synth_editor_rust.txt` (engine), only their order; no sound
changed.

The Matrix card's target list keeps each card's controls together: an oscillator's width (and VCO2's ring) follows its
detune, the noise's clock its filter, where they used to come after the envelopes, out of sight of their oscillator.
This rewrote the `lfo targets` line of `synth_editor_rust.txt` (engine), only its order; no sound changed.

The synth has more settings: the filter envelope's own stages, a second filter, the LFOs' delay and retrigger, and the
voice (mono, legato, glide, accent). They are extra fields, written once set: a preset without them plays as before,
and no audio snapshot changed. This rewrote the card lines of `synth_editor_rust.txt` (engine), which list the three
new cards (Voice, Filter Env, Filter 2), and its `lfo targets` line, which gains `filter2.freq`.

28 shipped synth presets (`assets/data/synth_presets.json`) use these settings, which changes how they sound: the
basses play mono (legato with a glide for BASS_ACID, BASS_WOBBLE; a glide for BASS_ANALOG, BASS_SUB, TRAP_BASS; an
accent for BASS_ANALOG, BASS_PLUCK, BASS_ACID), the leads glide in legato and their vibrato comes in after a delay
(SYNTHLEAD_SAW gains one), the pads' filter swells with its own envelope and a second filter clears their lows, and
BRASS_SYNTH, PIANO_EPIANO and PIANO_CLAV hold their filter envelope. The drums and percussions sound as before.
`ordrumbox-probe preset` measures them all without a clip; no snapshot renders them.

A synth preset's key makes a card of the synth editor only when its value is an object of fields
(`synth_model::groups`): a stray text or number (such as `"profile": "bass"`, of a version never released) is
kept in the file but no longer shows as an empty card. `synth_editor_rust.txt` changed for it (the `partial` preset's
`"zeta": 3` is no longer a card).

`TR909_SNARE` uses the filter envelope's own stages and the second filter: its lowpass sits at 6 kHz (was 11) and its
envelope (decay 90 ms, no sustain) opens it on the hit, and a highpass at 110 Hz clears the lows under the body. The
crack is as bright, the tail darker: the brightness moves 0.92 octave (was 0.13), the centroid is at 3.6 kHz (was
5.4), and at the same −3 dB peak the RMS is 2.9 dB lower (`ordrumbox-probe compare`). `909_like/snare.wav` was
rendered again with the recipe of "Kits rendered by the synth", cut to its former 232 ms. The other `TR909_*` presets
are unchanged: on the clap and the hi-hats, whose sound is made by the noise's own filter, the filter envelope moved
the brightness by under 0.15 octave. No snapshot changed.

Seven more snares use the filter envelope's own stages, all with an attack of 1 ms, a decay of 120 ms, no sustain and
a release of 50 ms, which open their lowpass on the hit: `TR808_SNARE` (lowpass at 6.3 kHz, was 9), `SR601_SNARE`
(1.75, was 5), `PUNCH_SNARE` (1.4, was 4), `SDS_SNARE` (4, was 8), `CR78_SNARE` (3, was 6), `TR606_SNARE` (6, was 12)
and `TRAP_SNARE` (4.2, was 12). Their brightness now moves 1 to 1.8 octaves (was under 0.3), their centroid stays
within 3 % (`808_like`, `vintage60`, `punch_synth`, `cr78_like`) or drops by 18 to 24 % (`606_like`, `trap_808`,
`simmons_like`), and at the same −3 dB peak their RMS is 0.3 to 1.3 dB lower. Their `snare.wav` were rendered again
with the recipe of "Kits rendered by the synth", cut to their former length. The other drum presets with a lowpass
were tried the same way and left as they are: on the kicks, toms, congas, bongos, claves, cowbells and `MIN_SNARE`,
the filter envelope moved the brightness by under 0.15 octave.

Five basses and leads that had no filter envelope stages of their own now have them, over a lower lowpass:
`BASS_SQUARE` (250 Hz, Q 2, was 650 and 0.9), `SYNTHLEAD_SQUARE` (900 Hz, Q 1.4, was 4000 and 0.8),
`SYNTHLEAD_SUPERSAW` (1500 Hz, Q 1, was 7000 and 0.8), `SYNTHLEAD_SYNC` (1800 Hz, Q 1.2, was 5000 and 1) and
`SR601_LEAD` (900 Hz, Q 1, was 3200 and 0.8). Their brightness now moves 0.5 to 0.8 octave on a note (was 0.01 to
0.43; the supersaw's, already 2, stays). `vintage60/lead-c4.wav` was rendered again from `SR601_LEAD` with the recipe
of "Kits rendered by the synth", at its former 682 ms; its RMS is 1.1 dB lower at the same −3 dB peak. `BASS_TOUCH`
was tried and left: its velocity already opens its filter. The sine basses (`BASS_SUB`, `BASS_FM`, `SR601_BASS`,
`TRAP_BASS`) have nothing for a filter envelope to open.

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

Binaural placement (the stage's **BINAURAL** button, Play > Binaural): `ordrumbox-dsp/src/binaural.rs`, after each track's
strip. Neither the strip nor the voices then pan by the track (`Event::note_pan` keeps a note's own share). It is Brown and Duda's structural model (the delay between the ears and the head's shade of a
spherical head) with one reflection a wall of a small room; the pan is the angle, the volume the distance. The shade is
divided by the mean power of both ears, so a track ahead is its own sound, only later by the head's radius. The places
are drawn wider than life, to be heard in a full mix (`WIDER`, `DEEPER`, `WALL_GAIN`). No recorded response is shipped. It costs about 0.25 % of a core a track (release, 44.1 kHz), and nothing while off. What a track sends to the
reverb is taken before it, what it sends to the echo after it. The renders follow the setting (`RenderSetup::is_binaural`);
`--binaural` does in the `render` example. Off, the default, everything sounds as before: no snapshot changed.

The song panel has energy hills over its ruler (`song_view/hills.rs`, `session_song_hills.rs`). `SongClip::energy`, -100 to
100, is applied when a clip is expanded (`shape_hits`, `ordrumbox-core/src/song/energy.rs`): the notes' strength, the hits
dropped or added, always the same ones, for it draws nothing from the generator of the pass. A calm clip also lowers the
high EQ band of its tracks (`pass/song_strips.rs`). At 0, the default and never written to a file, a clip plays as before:
no snapshot changed.

A whole song goes to a MIDI file (`midi::export_song`, `ordrumbox-logic/src/midi/song_export.rs`), also as the MCP tool
`exportSongMidi`. It reads the song as playback does (`active_clips_at`, `shape_hits`), and the lanes that decide of a note
through `song/note_lanes.rs`, moved from the engine (`pass/song_notes.rs`) so that both share it. No snapshot changed.

How the user's files are written (`store.rs`, `user_data.rs`). A file name made of a name keeps the letters of every
alphabet (`safe_name`; only ASCII ones before, "Été" gave `_t_`), cut at 200 bytes: exports and projects with such a name
get another file name, and a project saved before stays under its old one. `write_atomic` follows a link to the file it
leads to, where it put a plain file in the link's place, and keeps the rights of the file it replaces (Unix). A failed
copy of the user's files takes away what it copied. No snapshot changed.

The filter and the echo of the whole mix (`mix_filter.rs` in `ordrumbox-dsp`, `Surface` in `HostMix`), moved live by JAM's
surface or a MIDI controller. At rest, where they start and where the surface leaves them, the mix is not touched: no
snapshot changed. The exports do not hear them. In `settings.json`, a binding of `midiControls` may name a pad's note in
the place of a knob's controller, and an action or the filter and echo of the mix in the place of a track's control.

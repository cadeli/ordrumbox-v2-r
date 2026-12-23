---
name: structure-review
description: "Review of structure against AGENTS.md (decoupling, reuse, naming, errors and idioms, simplicity and dead code, audio thread and concurrency, conformity to every section, file size), of the whole workspace, of some crates, or of what changed since a commit, written up as docs/revue-AAAA-MM.md in French with findings and proposed lots, then fixed lot by lot on the user's go-ahead. Started by the user only, with /structure-review [scope]. Not for a diff or a PR, which is /code-review."
disable-model-invocation: true
---

# Structure review

A review of the workspace (or of the scope below) against the rules of `AGENTS.md`.
Reply to the user in French; the report is in French; code, comments and names stay in English.

## Rules of the job

- **Change no code while reviewing.** The review produces a report. Fixes
  come after, one lot at a time, each on the user's go-ahead.
- **Never commit** unless the user asks.
- **No finding without evidence**: each one names files with `path:line`,
  counts (how many copies, how many callers) and the rule of `AGENTS.md` it
  breaks, quoted by its section. Read the code at the place before writing
  the finding; an inventory hit alone is not a finding.
- **What the tool already says, say once.** `cargo xtask audit --all` checks
  the crate graph, names, `#[allow]`, globals, re-exports, file sizes,
  nesting, duplicates and clippy's measures. Report its counts in the
  header; spend the review on what it cannot judge.
- **Decisions stand.** An item an earlier review marked done, decided or
  « laissé tel quel, voulu » is not raised again unless the code changed
  since in a way that reopens it; then say what changed.

## Scope

The argument picks what is reviewed; the header of the report names it.

| Argument | Scope |
|---|---|
| none | the whole workspace |
| `depuis <commit>` | the files changed since that commit |
| `depuis la dernière revue` | the same, from the base commit of the latest review in `docs/revue-*.md` |
| one or more crate names (`ordrumbox-engine`, `engine`) | those crates only |
| `lot <n>` | carry out that lot of the latest review (section 4), no review |

The two can combine (`engine depuis a1b2c3d`). Anything else: ask.

In a partial scope (by commit or by crate):

- The files in scope are the ones read and inventoried: for a commit,
  `git diff --name-only <commit>..HEAD -- crates/` without the test files
  (`tests/`, `*_tests*`, `tests.rs`); for a crate, its `src/`.
- A rule that spans files is still checked against the whole workspace, from
  what is in scope: a name or a function defined in scope is looked for
  everywhere (`rg`), a duplicate may have its other copy outside, a field
  made wider in scope is checked against all its readers. A finding may
  then name a file out of scope.
- A finding of an earlier review that is still open and lies in scope is
  listed again only by its number and status (« toujours ouvert »,
  « aggravé : … »), not rewritten.
- The **Limite** of the header says what was not looked at: the other
  crates, or the files not changed.

## 1. Start

1. `git rev-parse --short HEAD` and `git status --short`: the base of the
   review, and whether the tree is clean (if not, say so and ask whether to
   review it as it is). For `depuis …`, check that the commit exists and
   list the files in scope with their changed line counts
   (`git diff --stat`); if none, say so and stop.
2. Read all of `AGENTS.md`. "Layout", "Structure: do and do not", "Code
   conventions", "Errors" and "Modern Rust" drive the inventory; "Audio
   thread" drives family R; the others ("Kits and samples", "Song mode",
   "UI layout", "Text font", "Files", "Snapshots", and the MCP rules of
   "Layout") are checked for conformity (see "Conformity" in section 2).
3. Read every earlier `docs/revue-*.md`: its findings, its decisions, its
   lots. Note what is still open.
4. `cargo xtask audit --all`, and `wc -l` over `crates/*/src`: lines per
   crate, the largest files.

## 2. Mechanical inventory

Leads, not findings. The inventory is split into parts, one Explore
subagent per part, all started in the same message so they run in
parallel. For the whole workspace, these parts (`ordrumbox-ui` alone is
too large for one, tests apart):

| Part | Files |
|---|---|
| core + dsp | `crates/ordrumbox-core/src`, `crates/ordrumbox-dsp/src` |
| logic | `crates/ordrumbox-logic/src` |
| engine | `crates/ordrumbox-engine/src` |
| ui — session, editing | of `crates/ordrumbox-ui/src`, with their folders: `session_grid*`, `session_roll*`, `session_lane*`, `session_zone*`, `session_edit*`, `session_panel*`, `session_track*`, `session_orbit*`, `session_chords*`, `session_drag*`, `session_song*`, `session_automation*`, `session_perform*`, `session_playback*` |
| ui — session, rest | the other `session*.rs` and `session_*/` (`session_mcp/`, `session_kit*`, `session_synth*`, files, menus…) |
| ui — frame | `view/`, `editors/`, `menu/`, `panel/`, `ui/`, `canvas/`, `theme/`, `font/`, `image/`, each with its `.rs` |
| ui — views | `piano_roll`, `song_view`, `orbit_view`, `stage_view`, `synth_*`, `breed_view`, `mixer`, `tries_view`, `sound_map`, `chord_view`, `demo_browser`, `kits`, each `.rs` with its folder |
| ui — rest | the other files of `crates/ordrumbox-ui/src` (`store/`, `mcp*`, `update.rs`…) |
| app + tools | `crates/ordrumbox-app/src`, `crates/ordrumbox-probe/src`, `crates/xtask/src` |

Test folders (`assign_tests/`, `session_scenarios/`, `tests/`) are not
inventoried. A part past about 15 000 lines of code is split again along
its folders. If the layout changed (a new crate, a moved folder), adapt
the table and say so in the header. In a partial scope, keep only the parts
with files in scope; fewer than about 3 000 lines in all, do the inventory
in this session without subagents.

Each subagent gets: its files, the list below, the sections of `AGENTS.md`
it applies, and the earlier findings already decided (not to raise again).
It reads code only where a lead needs it, edits nothing, and returns its
leads one per line, in this form, and nothing else:

```
<family A|B|N|E|S|R|C|T> | <path:line> | <rule of AGENTS.md, by section> | <what is there, with counts> | <cross-part: names to look for elsewhere, or ->
```

The cross-part column carries what one part cannot judge alone (a function
name also defined elsewhere, a field read from another crate, a synonym):
this session checks those across the workspace with `rg`, then reads the
code at every lead it keeps before writing it as a finding.

What to look for:

- **Decoupling** (A)
  - For each `impl Session` file: which fields of `Session` it touches.
    Files that touch many, methods that read only two or three fields
    ("depend on the narrowest thing").
  - Fields `pub`, `pub(crate)`, `pub(super)` read from another module
    ("do not reach into another module's fields").
  - Domain logic in `ordrumbox-ui` that needs no window, sound or file (it
    belongs in `core`, `logic` or `engine`).
  - A view that mutates the model instead of returning a command.
- **Reuse** (B)
  - Function names defined in more than one crate or module.
  - Conversions and constants recoded: dB ↔ gain, beats per measure, step
    ↔ tick, clamps, hit tests, layout rects (`rg` the literal: `20.0 *`,
    `log10`, `powf`, `/ 4`, `* 4`).
  - A helper that exists but is bypassed by inline copies.
  - A `bool` parameter where an `enum` exists or two functions would do.
- **Naming** (N)
  - The domain vocabulary across crates: one concept, one name (`rg -i`
    each term of "Code conventions" and its synonyms: `song`/`arrangement`,
    `step`/`slot`, `volume`/`gain`/`level`, `chance`/`probability`,
    `bar`/`measure`, `style`/`genre`).
  - Lengths and durations without their unit; counts without `_count`.
- **Errors and idioms** (E, "Errors", "Modern Rust")
  - A failure swallowed: `let _ =` on a `Result`, `.ok()` or
    `unwrap_or_default()` on I/O or parse, an error sent to `eprintln!`
    instead of an `Issue`, `status` or `Session::message`.
  - A clamp or fallback that silently changes what the user asked for.
  - Sentinels (`-1`, `u8::MAX`, `NaN`, `""`) standing for "none" instead
    of an `Option`; magic integers or `bool` pairs instead of an `enum`.
  - `as` where `From` or `try_from` says the intent; index loops where
    `zip`, `chunks_exact` or `windows` fit.
- **Simplicity** (S, "Reuse", last items; "Decoupling", traits; "Files")
  - Dead code: a `pub` or `pub(crate)` item with no caller outside its own
    tests (`rg` its name over the workspace), a helper kept only for a test,
    a variant or a parameter never used, a commented-out block. rustc does
    not flag an unused `pub` item of a library crate.
  - Abstractions out of habit: a wrapper that only forwards a call, a trait
    with one implementation and no seam, a generic with one instantiation,
    a builder or a struct for two values.
  - More moving parts than the behaviour needs: a state kept in two places
    and synced, a cache of something cheap, a conversion done then undone,
    an `Option` or a `Result` that can never be `None` or `Err`.
  - Redundant work: the same value computed twice in a function, a clone or
    a `collect` that a borrow or an iterator avoids, a sort or a lookup
    repeated in a loop.
  - Inherited compatibility: alternative key spellings (`|` in a
    `json_record!` table) that are neither a file of the web version nor a
    rename ("Files"), code that emulates the web version's behaviour or
    numbers ("Modern Rust"), a fallback for a format or a setting no
    release writes any more. Reading the web version's files stays: that
    is wanted.
  - Nesting that is within three levels but would read flatter with an
    early `return`, `let … else` or `?`.
- **Concurrency and real time** (R, "Audio thread"; "Layout" for the MCP
  link and the update check)
  - What the cpal callback reaches (`AudioSide`, `Engine::render`, the
    render paths of `ordrumbox-dsp`): an allocation (`Vec::new`, `push`,
    `collect`, `to_vec`, `format!`, `Box`, `String`), a blocking `lock`
    instead of `try_lock`, I/O, a panic path (`unwrap`, an unguarded
    division or index), a per-sample `match`, closure or `dyn` call, a
    coefficient (`exp`, `powf`, `tan`, dB to gain) computed per sample.
  - The last reference to an `Arc` (`Pass`, `SampleBank`) that can be
    dropped on the audio thread.
  - Values read together (pass, frame, frame count) published as separate
    atomics instead of one snapshot; an `Ordering` weaker than the reader
    needs.
  - Work on the UI thread that should be on its own thread (the update
    check, a socket), or MCP tool calls that run outside the UI thread.
  - Safe Rust rules out data races; look for logical races: a check then
    an act on shared state, two locks taken in different orders.
- **Conformity** (C, the other sections of `AGENTS.md`), each lead naming
  its section:
  - "Song mode": a track edit that does not go through `Editor::edit_track`.
  - "UI layout": a rect that depends on a state (sample or synth, playing,
    analysis running), a text of varying length without a fixed width.
  - "Files": a write that bypasses `store::write_atomic`, a file that
    cannot be parsed and is replaced by defaults.
  - "Text font": a symbol drawn from a literal instead of a constant of
    `font.rs`.
  - "Layout", MCP: a tool that generates, regenerates or randomizes notes
    missing from `GENERATION_TOOLS`; an edit tool of `session_mcp.rs` that
    only touches the library (it belongs in `ordrumbox-logic/src/tools.rs`).
  - "Snapshots", "Kits and samples": a fixture from the JS app, a
    tolerance loosened.
- **Size and seams** (T)
  - Files near or past 500 lines of code; for each, whether it holds two
    ideas (its first doc line needs "and", or its functions fall into two
    groups that do not call each other).
  - A cycle between modules of one crate (`use crate::a` in `b` and
    `use crate::b` in `a`, directly or through a third); the audit checks
    the crates, not the modules.

## 3. The report

Write `docs/revue-<YYYY>-<MM>.md` (the current month). If it exists, add a
new part to it, headed `# Revue du <YYYY-MM-DD>`, and **continue its
numbering**: findings go on from the highest number of their family in the
file (after N9 comes N10), lots from the highest lot (after lot 9 comes lot
10). A number is never reused within a file, so « voir B5 » or « Lot 3 »
always points to one place. Its shape:

1. **Title and header**: scope (whole, `depuis <commit>`, crates), base
   commit, size of the code in scope, the audit's counts,
   the method (what was inventoried, what was read), and the limit (what
   was not read line by line).
2. **Ce qui est sain**: what holds and should stay so, briefly.
3. **Findings**, numbered within each family (A1, B1, N1… in a new file;
   continued in an existing one, see above):
   - **A — Découplage**, **B — Réutilisation**, **N — Nommage**,
     **E — Erreurs et idiomes**, **S — Simplicité** (dead code, habitual
     abstractions, moving parts, redundant work, inherited compatibility),
     **R — Temps réel et concurrence** (the audio callback, shared state,
     threads), **C — Conformité** (the other sections of `AGENTS.md`, each
     finding naming its section), **T — Taille et coutures** (a file to
     split: where the seam is and what each part would hold; a cycle of
     modules);
   - a family that a review before this one did not have starts at 1 in
     the file (S1, R1, C1);
   - an R finding on a render path says how to check it: the audio
     snapshots (2e-5) and a time in release (`cargo test --release`,
     `ordrumbox-probe`);
   - a family with no finding is left out, not written empty;
   - each with a gravity: **(1)** structural, **(2)** a rule of `AGENTS.md`
     broken, **(3)** minor (reviews before 2026-12-21 wrote them (A), (B),
     (C): read them so, and do not rewrite them);
   - each says: what is there (with `path:line` and counts), the rule
     broken, the proposed fix, and its cost (files touched, risk to
     behaviour or snapshots).
4. **Ordre proposé**: lots, small and independent first; each lot one
   coherent change that keeps the tests green on its own.
5. **Règles d'audit possibles**: findings a tool could keep from coming
   back (a pattern on one line, a name), for `crates/xtask/src/audit/`.

Then stop and give the user a short summary in French: the number of
findings per family and gravity, the two or three that matter most, and the
first lot proposed. Offer the report as an artifact only if they ask.

## 4. Carrying out a lot

Only on the user's go-ahead (`lot <n>` as the argument is one), one lot at
a time:

1. Make the change. Follow `AGENTS.md` for everything touched (no internal
   `pub use`, visibility as narrow as works, file doc lines kept true).
2. Check, in this order (formatting first, so what is checked is what
   will be committed), and report the results as they are:
   ```bash
   cargo fmt --all
   cargo clippy --workspace --all-targets
   cargo xtask audit
   cargo test --workspace
   ```
   If the lot touches a render path (`ordrumbox-dsp`, `Engine::render`, or
   anything reached from the audio callback), also `cargo test --release
   --workspace`: the audio snapshots must stay within 2e-5, and the time is
   judged in release ("Audio thread" in `AGENTS.md`).
   A snapshot that changes is a change of behaviour: stop and ask, unless
   the lot meant it (then `DEVELOPMENT.md`, "Changes of behaviour").
3. Append to the report a section `## Lot <n> — fait (<what>)`: what
   changed, what was left on purpose and why, behaviour, checks. Mark the
   finding done in its own section and in the table of lots.
4. Do not commit. Tell the user the lot is ready, and what comes next.

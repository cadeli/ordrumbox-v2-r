---
name: release
description: "Ship a new release of orDrumbox v2, step by step on the user's go-ahead: a report on the interface's consistency, simplified changelog, user-facing changes of behaviour, docs (user manual, MCP guide, screenshots), version bump (`cargo xtask release`), full checks, a CI dry run and a manual test of the built program, then the tag, the GitHub release, and the update of www.ordrumbox.com (../www-ordrumbox). Started by the user only, with /release [version]."
disable-model-invocation: true
---

# Release

Ships `orDrumbox v2` version `<version>` (the argument; none: propose the next
minor and the next patch from `Cargo.toml` and ask). Reply to the user in
French; the files stay in English, as everywhere in both repositories.

## Rules of the job

- **Each step that leaves this computer is asked for, alone, in chat**, and
  waits for a clear yes: a push, a workflow run, the tag, an edit of the
  GitHub release, a download of the CI's files, the site's commit. An earlier
  yes covers only the step it was given for.
- **Nothing is written that the user has not seen**: the simplified changelog,
  the "New in" block of the manual and the site's texts are shown as drafts
  first.
- A failing check stops the release: say what failed, with its output, and
  propose the fix; never work around it (no `--no-verify`, no lowered
  tolerance, no skipped test).
- The names are the official ones: « orDrumbox v2 » is this program,
  « orDrumbox online » the web version (never « v2 »).
- Keep the user posted at each step in one line: where you are, what is next.

## 1. State

1. `git status --short`, `git branch --show-current`, `git describe --tags --abbrev=0`
   (the last release, `<last>`), `git log --oneline <last>..HEAD | wc -l`.
   The tree must be clean, on `main`, up to date with `origin/main`
   (`git fetch` then `git status -sb`). If not, say so and stop.
2. `gh auth status`. No CI is asked for here: it does not run on a push to
   `main`, and the dry run of step 5 checks the three systems before the tag.
   A release takes two runs, that one and the tag's.
3. Read `CHANGELOG.md`'s `## Unreleased` section (the release notes of GitHub
   are that whole section, `.github/workflows/ci.yml`, "Release notes").
4. Read `DEVELOPMENT.md`'s "Changes of behaviour" entries added since `<last>`
   (`git diff <last> -- DEVELOPMENT.md`). It holds sounds, files, kits, presets
   and snapshots only: for the interface, read what changed in the menus, keys and
   views (`git diff <last> -- crates/ordrumbox-ui/src/menu crates/ordrumbox-ui/src/shortcut_list.rs docs/user-manual.html`)
   and check that `## Unreleased` has it.

Report in a few lines: the version, the commit count, the size of the
section, the open points.

### Consistency report

Before anything is written, tell the user where the app contradicts itself, as
a user would meet it. Do it at every release, even a small one: the report is
never skipped, and « rien trouvé » is said with what was looked at.

1. **Look at every view**: `OUT=<work>/check .claude/skills/release/screenshots.sh <work>`
   (all the views, without touching `docs/`), each full picture `<work>/live-<view>.png`
   opened; then Try others, Breed and a dark scheme, by hand or by
   `ORDRUMBOX_VIEW` (`sounds`, `breed`).
2. **Compare**, first what changed since `<last>`, then the rest:

   | What | Where to read it |
   |---|---|
   | A thing has one name: label, tooltip, help line, menu, F1, messages, manual | `control_help.rs`, `view/mod.rs` (`*_HELP`), `menu/build.rs`, `shortcut_list.rs`, `editors/tables/data.rs` |
   | A value reads and is typed the same way everywhere (%, dB, Hz, pan) | `control.rs`, `ordrumbox-core/src/automation/target.rs`, the pictures |
   | A control keeps its colour, its lit state and its place from view to view | the pictures |
   | A gesture or a key does the same thing in each view, and Esc goes where the help line says | `shortcut_list.rs`, `session_scenarios/view_keys.rs` |
   | What can be made can be renamed, duplicated and deleted, from a menu, not by an MCP tool alone | `menu/build.rs`, the right-click menus, `mcp/catalog.rs` |
   | The manual names what is on the screen, and nothing that has gone | `docs/user-manual.html`, menu by menu |

   (The paths are those of `crates/ordrumbox-ui/src/` unless they say otherwise.)
3. **Check each finding in the code** before reporting it, and whether it is
   meant: the manual, `CHANGELOG.md`, `docs/revue-*.md` and the earlier
   reports. One the user chose to keep is not raised again.
4. **Report**, in French, in chat and in `docs/revue-coherence-<version>.md` (not
   committed: `docs/revue-*.md` is ignored): a numbered list, the most annoying
   for a user first, each with what is seen, where (`path:line`), and the fix
   proposed; then what was not looked at.
5. **Ask which to fix before the release.** Those chosen are fixed, tested and
   committed on the user's yes, with their line in `## Unreleased`, before step 2.
   The others are marked « laissé, voulu » or « plus tard » in the report: they do
   not stop the release, but are said again before the tag (step 6) and at the end.

## 2. Simplified changelog

1. Draft `### In short`, the first block of the `## Unreleased` section: five to
   eight bullets, one per area (Live play, Generation, Song panel, Grid, Synth,
   Kits and demos, MCP…), each one sentence a user understands without the
   manual. It is what GitHub shows first, and the source of the manual's "New in"
   block and the site's "Changes in" table.
2. Check that each "Changes of behaviour" entry a user would notice (a sound,
   a default, a key, a file read differently) has its line in the section
   (`### Changed`); an internal one (a refactor, a snapshot table) does not.
3. Show the draft and the lines you would add; write them once the user agrees.

## 3. Docs

1. `docs/user-manual.html`: rewrite its `New in <last>` block as `New in
   <version>` from `### In short`, with links to the manual's sections. For
   each item of `## Unreleased`, check that the manual describes it where a
   reader looks for it (a new key in the keys table, a new menu entry in its
   menu); list what is missing and propose the text.
2. `docs/mcp-guide.html`: the MCP tools added or changed since `<last>`
   (`git diff <last> -- crates/ordrumbox-ui/src/mcp crates/ordrumbox-logic/src/tools.rs`)
   are in its tables.
3. Screenshots: see "Screenshots" below. List the pictures that no longer match,
   and retake them on the user's yes.
4. `README.md` only if the install, a main key, a file or a folder of the user
   changed: it is the short way in, the manual holds the rest.

Show the changes before writing them.

### Screenshots

The pictures of `docs/images/screenshots/` are shown by `docs/screenshots.html`
(one section per picture, with a legend) and by `docs/user-manual.html` (one
figure per section, with a caption and an `alt`). The site copies all three
(step 7).

1. **Which are out of date.** `git log -1 --format=%ad -- docs/images/screenshots`
   against `git diff --stat <last> -- crates/ordrumbox-ui/src` and the
   `## Unreleased` section. Then look: open the current pictures next to a
   fresh capture (`OUT=<work>/check screenshots.sh <work> grid` takes one in
   a few seconds, below, without touching `docs/`);
   a changed header or track editor dates every full-window picture. Say which
   are out of date and why, in a table (picture, state shown, what changed).
2. **Retake them**, on the user's yes, with the script of this skill
   (macOS, a Retina display; a window shows for a moment per view):

   ```bash
   .claude/skills/release/screenshots.sh <scratchpad folder>/shots          # all
   .claude/skills/release/screenshots.sh <scratchpad folder>/shots mix song # some
   ```

   It builds the program and, per view, runs it in a data folder of its own
   (`$HOME` in the work folder, a copy of the starter library): the user's
   library and settings are never touched. A new data folder is a new
   installation, so the pictures are in its colour scheme, Cartoon. The program
   writes the picture itself (`ORDRUMBOX_SCREENSHOT`: its first frame, no
   message over it) and quits, so macOS asks for no permission; the script
   crops the pictures into `docs/images/screenshots/`. Its header says how
   each state is reached. What it shows:

   | View | Pictures | State |
   |---|---|---|
   | `grid` | `window-grid`, `header`, `live-bar`, `grid`, `note-editor`, `track-editor` | Funk Song Intro, kit matt, cursor on the first KICK step, track editor on FX, lane on VELOCITY |
   | `bands` | `lane-bands` | the lane on RETRIG, its two bands, on CHH (CHH moved first in the copy of the library, some of its hits repeated) |
   | `lfo` | `lfo-popup` | the popup of SNARE's volume and its LFO (SNARE moved first, an LFO on its volume and its pan) |
   | `gen` | `track-editor-gen` | Generate tab on PIANO (PIANO moved first in the copy of the library: the cursor starts on the first track) |
   | `roll` | `piano-roll` | piano roll on PIANO |
   | `orbit` | `orbit` | Orbit on Funk Song Intro |
   | `synth` | `synth-editor` | PIANO_CLAV, the preset PIANO plays |
   | `kit` | `kit-editor` | kit matt, KICK.wav selected, folder shown as `assets/kits/matt` |
   | `mix` | `mixer` | the mixer |
   | `stage` | `stage` | the stage, KICK selected |
   | `jam` | `jam` | JAM: the stage and its pads |
   | `song` | `song-panel` | Funk Song, song mode |

   Its crops are measured on the window it opens, 2560 × 1728 pixels; a
   capture of another size stops it. If the layout moved (a taller track
   editor, a new card), measure the rects again on `<work>/live-<view>.png` and
   update the script in the same change.
3. **Look at every picture** (resized, `sips -Z 1400`): no toast, no red
   startup band (a wrong `resume` key or view name), no path of the user's
   home, the whole part in the crop, nothing cut at an edge. Two runs on the
   same build give the same bytes: a picture that `git diff` shows changed
   while its view did not is a sign something else moved.
4. **A new part worth a picture** (a new bar, card or panel): add a crop or a
   view to the script, a section to `docs/screenshots.html` (renumber the
   sections and the contents list) and, if the manual shows it, a figure there.
5. **Adapt the texts to the pictures**, and to the program, not to the old
   texts. In `docs/screenshots.html`: each legend names what the picture
   shows, in its order, with the labels as drawn (read them on the picture);
   the `alt` and the caption say the state shown (track, tab, mode). In
   `docs/user-manual.html`: the captions and `alt`s of the figures, the
   window's layout drawing (`<pre class="layout">`, its lines the same
   width), and any table a picture contradicts. Where a text and the program
   disagree, read the code (its tests say what is meant) before choosing.
6. Check the page in the browser: every picture loads at its size
   (`document.images`, `naturalWidth`), the legends read right.

## 4. Version and checks

1. Commit what steps 2 and 3 wrote, on the user's yes (`docs: prepare <version>`),
   since `cargo xtask release` wants a clean tree.
2. `cargo xtask release <version> --dry-run`, then `cargo xtask release <version>`:
   it writes `Cargo.toml`, `Cargo.lock`, the docs' subtitles and the changelog's
   heading, and lists the lines that still name `<last>`. Read each: a "New in"
   block or a history (`0.1.4 and 0.1.5`) stays as it is; an example of today's
   version is updated.
3. The checks, all of them:

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets
   cargo xtask audit
   cargo test --workspace
   cargo test --workspace --release
   ```

   `THIRD-PARTY-LICENSES.txt`: if `Cargo.lock` changed beyond the version since
   `<last>` (`git diff <last> -- Cargo.lock`), regenerate it (`DEVELOPMENT.md`,
   "Licenses") and say whether it changed.
4. `git diff --stat`, then the commit `release <version>` on the user's yes.

## 5. CI dry run and manual test

1. On the user's yes: `git push origin main`, then `gh workflow run ci.yml --ref main`;
   `gh run watch` on it (in the background: it takes a while). Every job must be
   green, the Windows setup included.
2. On the user's yes, download the build of the user's system
   (`gh run download <id> -n <artifact> -D <scratchpad folder>`; the names are in
   `ci.yml`), give its path, and hand the user this checklist. It is theirs to
   run; wait for their answer.

   - the program starts, the window has no glitch, Help > About names a dev build
     of this commit (a dry run is not tagged);
   - File > Demos...: a song plays, its sound is right, stop and play again;
   - a pattern edited, undo and redo, saved, the program restarted: it is there;
   - File > Export: a WAV and a MIDI file, opened elsewhere;
   - a kit and a synth preset changed while playing;
   - the MCP link: a client connects (`docs/mcp-guide.html`), `listPatterns` answers;
   - Windows only: the setup installs over the previous version, and uninstalls.

   A problem found: fix it, commit, and start step 5 again.

## 6. Tag and GitHub release

1. Say in a line or two the inconsistencies left open (step 1, "Consistency report"),
   and check that step 5's fixes added none. Then ask, alone: « Je crée le tag `v<version>` et je le pousse ? C'est public et
   déclenche la release. » On yes: `git tag v<version>` and
   `git push origin v<version>`.
2. `gh run watch` on the tag's run, until the `GitHub release` job ends.
3. `gh release view v<version> --json name,isDraft,isPrerelease,assets`: five files
   (Windows zip and setup, Linux zip, macOS zip, `SHA256SUMS.txt`), not a draft nor a prerelease
   (the app's update check reads `releases/latest`, `ordrumbox-ui/src/update.rs`).
   `curl -s https://api.github.com/repos/cadeli/ordrumbox-v2-r/releases/latest`
   names `v<version>`.

## 7. The site

The site is `../www-ordrumbox` (`/Users/btk/dev/git_proj/www-ordrumbox`). Read its
`CLAUDE.md` and `README.md` first and follow them: English, informative and never
promotional, every claim matching the manual, `lastmod` in `sitemap.xml`.

1. Its tree must be clean (`git status --short`); an untracked `.claude/` is fine.
2. Copy `docs/user-manual.html`, `docs/mcp-guide.html` and `docs/screenshots.html`
   to `sources/download/docs/`, and `docs/images/screenshots/*.png` to
   `sources/public/download/docs/images/screenshots/`. Check first that the
   site's copies differ from the repository's `<last>` only by this release
   (`git show <last>:docs/<page>.html | diff - <site copy>`): a page edited on
   the site alone is shown to the user, not overwritten. A section added to
   `screenshots.html` joins its line in `sources/public/llms.txt`. The pages
   stay plain copies: at build, every page of `download/docs/` takes the
   site's form (`vite.config.js`, `docsPage`): its `<style>` is dropped, it
   gets `header.css` and `site.css`, the site's header and footer, and the
   class `docs` on its `<body>`. A class a page of the docs starts to use
   (a new block, a new legend) gets its rule in `site.css`'s "Documentation"
   section, as `.docs .<class>`, in the site's palette; a page copied
   elsewhere includes the site's partials and stylesheets itself.
3. If the full window was retaken, the site's own picture of it follows:
   `sources/public/assets/images/ordrumbox-v2-window.png` is a copy of
   `docs/images/screenshots/window-grid.png`, and
   `ordrumbox-v2-window-small.webp` its 960-pixel-wide version
   (`cwebp -q 82 -m 6 -resize 960 0 ordrumbox-v2-window.png -o ordrumbox-v2-window-small.webp`;
   `webpinfo` gives its height). Every page names the PNG
   (`rg -n ordrumbox-v2-window sources`), but only `sources/index.html` holds
   its sizes and texts: `og:image:width` / `og:image:height` (the PNG's),
   `og:image:alt`, and the figure's `<img>`, whose `srcset` names the PNG's
   width (`… ordrumbox-v2-window.png 2560w`), whose `width` / `height` are
   the webp's (they reserve its place: a wrong height is a layout shift), and
   whose `alt` says what the picture shows now.
4. Replace `<last>` with `<version>` where it names the current version, never in
   a history (the video page, "what's new in 0.1.4 and 0.1.5"):
   `rg -n '<last>' sources` lists them. Today: `sources/download/download.html`
   (title, descriptions, JSON-LD, links, file names, the release date),
   `sources/index.html` and `sources/features.html` (JSON-LD `softwareVersion`,
   `downloadUrl`, `releaseNotes`, the texts), `sources/faq.html` (version and date),
   `sources/public/llms.txt`.
5. The file sizes, from `gh release view v<version> --json assets`, in MB of
   10^6 bytes with one decimal (9 935 947 bytes is 9.9 MB).
6. `download.html`'s "Changes in <version>" table, from `### In short`: one row
   per area, "Compared with <last> (<its date>)". Show it before writing it.
7. `lastmod` of every page changed (`sources/public/sitemap.xml`), and the dates
   of `llms.txt`.
8. `npm run build`, then the preview (`.claude/launch.json`, `site-preview`):
   the download page and the home page read right, the links of the four files
   answer (`curl -sI -L <url>` gives 200), the home page's picture and the
   screenshots page's pictures load. The build checks every page itself
   (`vite.config.js`, `checkPages`) and fails, naming the page, when one lacks
   the site's header or footer, or the index's common CSS, or when a docs page
   keeps a style of its own or uses a class with no rule: a failure stops the
   release like any check (the fix is the page, or its `.docs` rule in
   `site.css`; never the check). Then look at the three docs pages in the
   preview: they read right in the site's look. The preview is the site's
   (`npx vite preview --port 4173 --strictPort` in its folder, in the
   background), stopped once checked.
9. `git diff --stat`, then the commit `release <version>` on the user's yes.
   The deployment of `dist/` is the user's: say it is ready.

## 8. End

Report: the tag, the release's URL, the site's commit, and what was left
(screenshots not retaken, a doc point open, the inconsistencies kept for later). The next `## Unreleased` section
is created by the first change that needs it, not now.

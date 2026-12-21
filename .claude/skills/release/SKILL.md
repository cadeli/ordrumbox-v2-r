---
name: release
description: Ship a new release of orDrumbox v2, step by step on the user's go-ahead: simplified changelog, user-facing changes of behaviour, docs (user manual, MCP guide, screenshots), version bump (`cargo xtask release`), full checks, a CI dry run and a manual test of the built program, then the tag, the GitHub release, and the update of www.ordrumbox.com (../www-ordrumbox). Use when the user asks to release, ship or publish a new version (« nouvelle release », « livrer la 0.2.0 »).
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
2. `gh auth status`, and `gh run list --branch main --limit 3`: the last CI of
   `main` must be green.
3. Read `CHANGELOG.md`'s `## Unreleased` section (the release notes of GitHub
   are that whole section, `.github/workflows/ci.yml`, "Release notes").
4. Read `DEVELOPMENT.md`'s "Changes of behaviour" entries added since `<last>`
   (`git diff <last> -- DEVELOPMENT.md`).

Report in a few lines: the version, the commit count, the size of the
section, the open points.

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
3. `docs/screenshots.html`: list the views changed since `<last>`
   (`git diff --stat <last> -- crates/ordrumbox-ui/src`): the pictures of
   `docs/images/screenshots/` that no longer match. Taking them is the user's
   choice (`ORDRUMBOX_SCREENSHOT=<file>.bmp cargo run -p ordrumbox-app` keeps the
   first frame); propose which ones.
4. `README.md` only if a key, a file or a folder of the user changed.

Show the changes before writing them.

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

1. Ask, alone: « Je crée le tag `v<version>` et je le pousse ? C'est public et
   déclenche la release. » On yes: `git tag v<version>` and
   `git push origin v<version>`.
2. `gh run watch` on the tag's run, until the `GitHub release` job ends.
3. `gh release view v<version> --json name,isDraft,isPrerelease,assets`: four files
   (Windows zip and setup, Linux zip, macOS zip), not a draft nor a prerelease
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
   `sources/public/download/docs/images/screenshots/`.
3. Replace `<last>` with `<version>` where it names the current version, never in
   a history (the video page, "what's new in 0.1.4 and 0.1.5"):
   `rg -n '<last>' sources` lists them. Today: `sources/download/download.html`
   (title, descriptions, JSON-LD, links, file names, the release date),
   `sources/index.html` and `sources/features.html` (JSON-LD `softwareVersion`,
   `downloadUrl`, `releaseNotes`, the texts), `sources/faq.html` (version and date),
   `sources/public/llms.txt`.
4. The file sizes, from `gh release view v<version> --json assets`, in MB of
   10^6 bytes with one decimal (9 935 947 bytes is 9.9 MB).
5. `download.html`'s "Changes in <version>" table, from `### In short`: one row
   per area, "Compared with <last> (<its date>)". Show it before writing it.
6. `lastmod` of every page changed (`sources/public/sitemap.xml`), and the dates
   of `llms.txt`.
7. `npm run build`, then the preview (`.claude/launch.json`, `site-preview`):
   the download page and the home page read right, the links of the four files
   answer (`curl -sI -L <url>` gives 200).
8. `git diff --stat`, then the commit `release <version>` on the user's yes.
   The deployment of `dist/` is the user's: say it is ready.

## 8. End

Report: the tag, the release's URL, the site's commit, and what was left
(screenshots not retaken, a doc point open). The next `## Unreleased` section
is created by the first change that needs it, not now.

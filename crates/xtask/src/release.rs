//! `cargo xtask release <version>`: prepares a release in the working tree.
//!
//! It checks that a release can start (a clean tree on `main`, a version above
//! the current one and not yet tagged, a non-empty `## Unreleased` section in
//! `CHANGELOG.md`), then writes the new version into `Cargo.toml`,
//! `Cargo.lock` and the subtitles of `docs/*.html`, and names the changelog's
//! section after it. It commits, tags and pushes nothing: it prints what is
//! left to do. Every file is computed before any is written.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What `cargo xtask release` takes.
pub const USAGE: &str = "usage: cargo xtask release <major.minor.patch> [--dry-run]";

/// The heading of the changelog's section for what is not released yet.
const UNRELEASED: &str = "## Unreleased";
/// The documents whose subtitle names the version (`— version 0.1.5`).
const VERSIONED_DOCS: [&str; 2] = ["docs/user-manual.html", "docs/screenshots.html"];
/// The files where a mention of the old version is shown, to be read by hand.
const MENTIONS_TO_READ: [&str; 4] =
    ["docs/user-manual.html", "docs/screenshots.html", "docs/mcp-guide.html", "README.md"];
/// The branch a release is tagged from.
const RELEASE_BRANCH: &str = "main";

/// A version `major.minor.patch`, as `Cargo.toml` and the tags write it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    /// Read `0.2.0`; a leading `v` is refused, since the tag adds it.
    fn parse(text: &str) -> Result<Self, String> {
        let parts: Vec<&str> = text.split('.').collect();
        let [major, minor, patch] = parts.as_slice() else {
            return Err(format!("{text}: a version is major.minor.patch, such as 0.2.0"));
        };
        let number = |part: &str| part.parse::<u32>().map_err(|e| format!("{text}: {part}: {e}"));
        Ok(Self { major: number(major)?, minor: number(minor)?, patch: number(patch)? })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A file to write, with its new text.
#[derive(Debug)]
struct Change {
    path: &'static str,
    text: String,
}

/// Prepare the release named by the arguments after `release`.
pub fn run(args: &[String]) -> io::Result<()> {
    let (version, dry_run) = parse_args(args).map_err(io::Error::other)?;
    let root = crate::audit::workspace_root()?;
    let read =
        |path: &str| std::fs::read_to_string(root.join(path)).map_err(|e| io::Error::other(format!("{path}: {e}")));

    let manifest = read("Cargo.toml")?;
    let current = workspace_version(&manifest).map_err(io::Error::other)?;
    if version <= current {
        return Err(io::Error::other(format!("{version} is not above the current version {current}")));
    }
    check_git(&root, version)?;

    let mut changes = vec![
        Change { path: "Cargo.toml", text: set_workspace_version(&manifest, version).map_err(io::Error::other)? },
        Change {
            path: "CHANGELOG.md",
            text: close_unreleased(&read("CHANGELOG.md")?, version).map_err(io::Error::other)?,
        },
    ];
    for path in VERSIONED_DOCS {
        let (text, count) = set_doc_version(&read(path)?, current, version);
        if count == 0 {
            return Err(io::Error::other(format!("{path}: no \"version {current}\" to change")));
        }
        changes.push(Change { path, text });
    }

    if dry_run {
        changes.iter().for_each(|c| println!("would write {}", c.path));
    } else {
        for change in &changes {
            std::fs::write(root.join(change.path), &change.text)
                .map_err(|e| io::Error::other(format!("{}: {e}", change.path)))?;
            println!("wrote {}", change.path);
        }
        cargo(&root, &["update", "--workspace", "--offline"])?;
        println!("wrote Cargo.lock");
    }
    report_mentions(&root, &changes, current)?;
    print_next_steps(version);
    Ok(())
}

/// The version and whether to write nothing.
fn parse_args(args: &[String]) -> Result<(Version, bool), String> {
    let mut version = None;
    let mut dry_run = false;
    for arg in args {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            option if option.starts_with('-') => return Err(format!("unknown option {option}\n{USAGE}")),
            text if version.is_none() => version = Some(Version::parse(text)?),
            extra => return Err(format!("one version only, not {extra}\n{USAGE}")),
        }
    }
    let version = version.ok_or_else(|| USAGE.to_string())?;
    Ok((version, dry_run))
}

/// The line `version = "…"` of `[workspace.package]`, its index and value.
fn workspace_version_line(manifest: &str) -> Result<(usize, &str), String> {
    let mut in_package = false;
    for (index, line) in manifest.lines().enumerate() {
        if line.starts_with('[') {
            in_package = line.trim() == "[workspace.package]";
        } else if in_package
            && let Some(value) = line.strip_prefix("version = \"").and_then(|rest| rest.strip_suffix('"'))
        {
            return Ok((index, value));
        }
    }
    Err("Cargo.toml: no version in [workspace.package]".into())
}

/// The version of `[workspace.package]`.
fn workspace_version(manifest: &str) -> Result<Version, String> {
    Version::parse(workspace_version_line(manifest)?.1)
}

/// `manifest` with `version` in `[workspace.package]`.
fn set_workspace_version(manifest: &str, version: Version) -> Result<String, String> {
    let (target, _) = workspace_version_line(manifest)?;
    let new_line = format!("version = \"{version}\"");
    let lines: Vec<&str> =
        manifest.lines().enumerate().map(|(index, line)| if index == target { &new_line } else { line }).collect();
    Ok(lines.join("\n") + if manifest.ends_with('\n') { "\n" } else { "" })
}

/// `changelog` with its `## Unreleased` section named `## <version>`; refused
/// when there is no such section, when it is empty, or when the version
/// already has one.
fn close_unreleased(changelog: &str, version: Version) -> Result<String, String> {
    let heading = format!("## {version}");
    if changelog.lines().any(|line| line.trim_end() == heading) {
        return Err(format!("CHANGELOG.md already has a section {heading}"));
    }
    let Some(start) = changelog.lines().position(|line| line.trim_end() == UNRELEASED) else {
        return Err(format!("CHANGELOG.md has no section {UNRELEASED}"));
    };
    let has_content = changelog
        .lines()
        .skip(start + 1)
        .take_while(|line| !line.starts_with("## "))
        .any(|line| !line.trim().is_empty());
    if !has_content {
        return Err(format!("CHANGELOG.md: {UNRELEASED} is empty, nothing to release"));
    }
    Ok(changelog.replacen(UNRELEASED, &heading, 1))
}

/// `doc` with every `version <current>` written `version <new>`, and how many.
fn set_doc_version(doc: &str, current: Version, new: Version) -> (String, usize) {
    let old = format!("version {current}");
    (doc.replace(&old, &format!("version {new}")), doc.matches(&old).count())
}

/// Refuse a tree with changes, a branch other than `RELEASE_BRANCH`, or a tag
/// that already exists.
fn check_git(root: &Path, version: Version) -> io::Result<()> {
    if !git(root, &["status", "--porcelain"])?.trim().is_empty() {
        return Err(io::Error::other("the working tree has changes: commit or stash them first"));
    }
    let branch = git(root, &["branch", "--show-current"])?;
    if branch.trim() != RELEASE_BRANCH {
        return Err(io::Error::other(format!("on branch {}, not {RELEASE_BRANCH}", branch.trim())));
    }
    let tag = format!("v{version}");
    if !git(root, &["tag", "--list", &tag])?.trim().is_empty() {
        return Err(io::Error::other(format!("the tag {tag} already exists")));
    }
    Ok(())
}

/// Print the lines of `MENTIONS_TO_READ` that still name `current` once
/// `changes` are made: a "new in" block or an example, which only a reader
/// can update.
fn report_mentions(root: &Path, changes: &[Change], current: Version) -> io::Result<()> {
    let old = current.to_string();
    let mut found = Vec::new();
    for path in MENTIONS_TO_READ {
        let text = match changes.iter().find(|c| c.path == path) {
            Some(change) => change.text.clone(),
            None => std::fs::read_to_string(root.join(path)).map_err(|e| io::Error::other(format!("{path}: {e}")))?,
        };
        let lines = text.lines().enumerate().filter(|(_, line)| line.contains(&old));
        found.extend(lines.map(|(index, line)| format!("  {path}:{}  {}", index + 1, line.trim())));
    }
    if !found.is_empty() {
        println!("\nstill naming {current}, to read:");
        found.iter().for_each(|line| println!("{line}"));
    }
    Ok(())
}

/// What is left to do by hand.
fn print_next_steps(version: Version) {
    println!(
        "\nnext:\n  cargo fmt --all --check && cargo clippy --workspace --all-targets && cargo xtask audit \
         && cargo test --workspace\n  git commit -am \"release {version}\"\n  git tag v{version}\n  \
         git push origin {RELEASE_BRANCH} v{version}"
    );
}

/// The output of `git <args>` in `root`; a failure is an error.
fn git(root: &Path, args: &[&str]) -> io::Result<String> {
    run_tool(root, Path::new("git"), args)
}

/// Run `cargo <args>` in `root`; a failure is an error.
fn cargo(root: &Path, args: &[&str]) -> io::Result<String> {
    let cargo = std::env::var_os("CARGO").map_or_else(|| PathBuf::from("cargo"), PathBuf::from);
    run_tool(root, &cargo, args)
}

/// The standard output of `program <args>` in `root`, or its error output.
fn run_tool(root: &Path, program: &Path, args: &[&str]) -> io::Result<String> {
    let output = Command::new(program).current_dir(root).args(args).output()?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let shown = format!("{} {}", program.display(), args.join(" "));
    Err(io::Error::other(format!("{shown}: {}", String::from_utf8_lossy(&output.stderr).trim())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn versions_parse_and_order() {
        assert_eq!(v("0.10.2").to_string(), "0.10.2");
        assert!(v("0.2.0") > v("0.1.15"));
        assert!(Version::parse("v0.2.0").is_err());
        assert!(Version::parse("0.2").is_err());
        assert!(Version::parse("0.2.0.1").is_err());
    }

    #[test]
    fn the_workspace_version_is_the_one_changed() {
        let manifest =
            "[package]\nversion = \"9.9.9\"\n\n[workspace.package]\nversion = \"0.1.5\"\nedition = \"2024\"\n";
        assert_eq!(workspace_version(manifest).unwrap(), v("0.1.5"));
        let bumped = set_workspace_version(manifest, v("0.2.0")).unwrap();
        assert_eq!(bumped, manifest.replace("\"0.1.5\"", "\"0.2.0\""));
    }

    #[test]
    fn the_unreleased_section_takes_the_version() {
        let changelog = "# Changelog\n\n## Unreleased\n\n- a change\n\n## 0.1.5\n\n- older\n";
        let closed = close_unreleased(changelog, v("0.2.0")).unwrap();
        assert_eq!(closed, changelog.replace("## Unreleased", "## 0.2.0"));
        assert!(close_unreleased(&closed, v("0.2.0")).is_err());
        assert!(close_unreleased("## Unreleased\n\n## 0.1.5\n- older\n", v("0.2.0")).is_err());
        assert!(close_unreleased("## 0.1.5\n- older\n", v("0.2.0")).is_err());
    }

    #[test]
    fn only_the_version_phrase_changes_in_the_docs() {
        let doc = "— version 0.1.5</p>\n<strong>New in 0.1.5</strong>";
        let (text, count) = set_doc_version(doc, v("0.1.5"), v("0.2.0"));
        assert_eq!(count, 1);
        assert_eq!(text, "— version 0.2.0</p>\n<strong>New in 0.1.5</strong>");
    }

    #[test]
    fn the_arguments_are_one_version_and_options() {
        let args = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(parse_args(&args(&["0.2.0", "--dry-run"])).unwrap(), (v("0.2.0"), true));
        assert!(parse_args(&args(&[])).is_err());
        assert!(parse_args(&args(&["0.2.0", "0.3.0"])).is_err());
        assert!(parse_args(&args(&["--force", "0.2.0"])).is_err());
    }
}

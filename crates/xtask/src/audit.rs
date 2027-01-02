//! `cargo xtask audit [--strict] [--all] [--no-clippy]`: the rules of
//! AGENTS.md that a tool can check, over every crate.
//!
//! An *error* is a rule that holds today and must keep holding (the crate
//! graph, the cycles of modules, the size of `Session`, the names, `#[allow]`); it fails the audit. A *warning* is a
//! measure with known exceptions (a file or function that is too long, deep
//! nesting, duplicated code); it fails only with `--strict`. A file that
//! is exempt from a rule on purpose carries the line
//! `// audit: allow(<rule>): <why>` (the rule is the name the report gives).

mod clippy;
mod duplicates;
mod graph;
mod module_cycles;
mod rules;
mod session_size;
mod sources;

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// How much a finding matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Error,
    Warning,
}

/// One thing the audit found, where, and what to do about it.
#[derive(Debug)]
struct Finding {
    level: Level,
    rule: &'static str,
    place: String,
    message: String,
}

impl Finding {
    fn new(level: Level, rule: &'static str, place: impl Into<String>, message: impl Into<String>) -> Self {
        Self { level, rule, place: place.into(), message: message.into() }
    }
}

/// The options of `audit`.
const OPTIONS: [&str; 3] = ["--strict", "--all", "--no-clippy"];
/// What `cargo xtask` says when it is given what it does not take.
pub const USAGE: &str = "usage: cargo xtask audit [--strict] [--all] [--no-clippy]";

/// How many findings of a rule the report lists, without `--all`.
const LISTED_COUNT: usize = 8;

/// Run the audit with the arguments after `audit`.
pub fn run(args: &[String]) -> io::Result<()> {
    if let Some(unknown) = args.iter().find(|a| !OPTIONS.contains(&a.as_str())) {
        return Err(io::Error::other(format!("unknown option {unknown}\n{USAGE}")));
    }
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let (strict, all) = (has("--strict"), has("--all"));
    let root = workspace_root()?;
    let files = sources::load(&root)?;

    let mut findings = graph::check(&root)?;
    findings.extend(module_cycles::check(&files));
    findings.extend(rules::check(&files));
    findings.extend(sources::size_findings(&files));
    findings.extend(session_size::check(&files));
    findings.extend(duplicates::check(&files));
    if !has("--no-clippy") {
        findings.extend(clippy::check(&root)?);
    }

    findings.retain(|f| !exempt(&files, f));
    report(&findings, all);
    let failed = findings.iter().any(|f| f.level == Level::Error || (strict && f.level == Level::Warning));
    if failed { Err(io::Error::other("the audit found problems")) } else { Ok(()) }
}

/// Whether the file of `finding` carries an `audit: allow(<rule>)` line; for
/// a finding across files (`a.rs + b.rs`, a duplicate), each of them.
fn exempt(files: &[sources::Source], finding: &Finding) -> bool {
    let marker = format!("audit: allow({})", finding.rule);
    let allows = |path: &str| {
        files
            .iter()
            .any(|f| f.path == path && f.lines.iter().any(|l| l.trim_start().starts_with("//") && l.contains(&marker)))
    };
    finding.place.split(" + ").all(|place| allows(place.split_once(':').map_or(place, |(path, _)| path)))
}

/// The folder that holds the workspace's `Cargo.toml`, from the current one
/// up. Only a folder with no `Cargo.toml` is passed over: one that cannot be
/// read is an error.
pub(crate) fn workspace_root() -> io::Result<PathBuf> {
    let mut dir = std::env::current_dir()?;
    loop {
        let path = dir.join("Cargo.toml");
        match std::fs::read_to_string(&path) {
            Ok(manifest) if manifest.contains("[workspace]") => return Ok(dir),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(io::Error::other(format!("{}: {e}", path.display()))),
        }
        if !dir.pop() {
            return Err(io::Error::other("no workspace found above the current folder"));
        }
    }
}

/// `path` as the report shows it: from the workspace root, its parts joined
/// by `/` on every system, since the rules match on that separator.
fn shown(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<_> = relative.components().map(|part| part.as_os_str().to_string_lossy()).collect();
    parts.join("/")
}

/// Print the findings by rule, then the totals.
fn report(findings: &[Finding], all: bool) {
    let mut by_rule: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for finding in findings {
        by_rule.entry(finding.rule).or_default().push(finding);
    }
    for (rule, list) in &by_rule {
        let label = if list.iter().any(|f| f.level == Level::Error) { "ERROR" } else { "warn " };
        println!("\n[{label}] {rule}: {}", list.len());
        for finding in list.iter().take(if all { usize::MAX } else { LISTED_COUNT }) {
            println!("  {}  {}", finding.place, finding.message);
        }
        if !all && list.len() > LISTED_COUNT {
            println!("  … {} more (--all lists them)", list.len() - LISTED_COUNT);
        }
    }
    let count = |level| findings.iter().filter(|f| f.level == level).count();
    println!("\naudit: {} error(s), {} warning(s)", count(Level::Error), count(Level::Warning));
}

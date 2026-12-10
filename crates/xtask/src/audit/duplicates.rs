//! Blocks of code that appear twice: AGENTS.md ("Reuse") wants a rule that
//! repeats extracted at its second copy.

use std::collections::{BTreeMap, HashMap};

use super::sources::Source;
use super::{Finding, Level};

/// Consecutive lines of code that make a block.
const BLOCK_LINES: usize = 6;
/// A block shorter than this (in characters) is boilerplate, not a rule.
const BLOCK_CHARS: usize = 150;
/// Lines that carry nothing by themselves.
const CLOSERS: [&str; 6] = ["}", "{", "});", "},", "),", "];"];

/// The pairs of files (or the one file) that share blocks of code.
pub(super) fn check(files: &[Source]) -> Vec<Finding> {
    let mut seen: HashMap<String, Vec<(&str, usize)>> = HashMap::new();
    for file in files {
        let lines = compared_lines(file.code());
        for window in lines.windows(BLOCK_LINES) {
            let block: Vec<&str> = window.iter().map(|(_, l)| l.as_str()).collect();
            if block.iter().map(|l| l.len()).sum::<usize>() >= BLOCK_CHARS {
                seen.entry(block.join("\n")).or_default().push((&file.path, window[0].0));
            }
        }
    }
    rank(&seen)
}

/// The lines of `code` worth comparing, numbered from 1 and with their
/// spacing collapsed: no blank line, comment, lone closer or import. Two
/// files that import the same modules share no rule.
fn compared_lines(code: &[String]) -> Vec<(usize, String)> {
    let mut in_import = false;
    let mut kept = Vec::new();
    for (i, line) in code.iter().enumerate() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if in_import || is_import(&line) {
            in_import = !line.ends_with(';');
            continue;
        }
        if !line.is_empty() && !line.starts_with("//") && !CLOSERS.contains(&line.as_str()) {
            kept.push((i + 1, line));
        }
    }
    kept
}

/// Whether `line` starts a `use` declaration, of any visibility.
fn is_import(line: &str) -> bool {
    let rest = line
        .strip_prefix("pub ")
        .or_else(|| line.strip_prefix("pub(").and_then(|r| r.split_once(") ")).map(|(_, r)| r))
        .unwrap_or(line);
    rest.starts_with("use ")
}

/// One finding per set of files that share blocks, the most shared first.
fn rank(seen: &HashMap<String, Vec<(&str, usize)>>) -> Vec<Finding> {
    let mut shared: BTreeMap<Vec<&str>, (usize, (&str, usize))> = BTreeMap::new();
    for places in seen.values().filter(|p| p.len() > 1) {
        let mut paths: Vec<&str> = places.iter().map(|(path, _)| *path).collect();
        paths.sort_unstable();
        paths.dedup();
        let entry = shared.entry(paths).or_insert((0, places[0]));
        entry.0 += 1;
    }
    let mut ranked: Vec<_> = shared.into_iter().collect();
    ranked.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    ranked
        .into_iter()
        .map(|(paths, (count, (path, line)))| {
            let message = format!("{count} shared block(s) of {BLOCK_LINES} lines (one at {path}:{line})");
            Finding::new(Level::Warning, "duplicates", paths.join(" + "), message)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_are_not_compared() {
        for line in ["use a::b;", "pub use a::b;", "pub(crate) use a::{b, c};", "use crate::{"] {
            assert!(is_import(line), "{line}");
        }
        for line in ["let user = 1;", "pub fn use_it() {", "pub(crate) struct UseCase;"] {
            assert!(!is_import(line), "{line}");
        }
        let code = ["use std::io;", "use crate::{", "    a,", "    b,", "};", "", "fn f() {", "    g();"];
        let kept = compared_lines(&code.map(str::to_owned));
        assert_eq!(kept, [(7, "fn f() {".to_owned()), (8, "g();".to_owned())]);
    }
}

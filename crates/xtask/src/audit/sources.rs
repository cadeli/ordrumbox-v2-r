//! The production sources of every crate, and the size of each file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{Finding, Level, shown};

/// A file of more code lines than this is a warning.
const FILE_LINE_COUNT: usize = 500;
/// A file of more code lines than this must be split before it grows.
const MAX_FILE_LINE_COUNT: usize = 800;

/// One source file of a crate's `src/`, tests apart.
#[derive(Debug)]
pub(super) struct Source {
    /// The path from the workspace's root.
    pub(super) path: String,
    pub(super) crate_name: String,
    pub(super) lines: Vec<String>,
    /// The lines without the tests: those of each item marked `#[cfg(test)]`
    /// blank, so that a line keeps its number.
    code: Vec<String>,
}

impl Source {
    /// The file at `path` of the crate `crate_name`, which holds `text`.
    pub(super) fn new(path: String, crate_name: &str, text: &str) -> Self {
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let code = without_tests(&lines);
        Self { path, crate_name: crate_name.to_owned(), lines, code }
    }

    /// The lines of code, tests blanked.
    pub fn code(&self) -> &[String] {
        &self.code
    }

    /// The lines of code: not blank, not a comment.
    fn code_line_count(&self) -> usize {
        let is_code = |l: &&String| !l.trim().is_empty() && !l.trim_start().starts_with("//");
        self.code().iter().filter(is_code).count()
    }
}

/// Every `.rs` file under `crates/*/src`, without tests, examples and the
/// literal tables.
pub(super) fn load(root: &Path) -> io::Result<Vec<Source>> {
    let mut found = Vec::new();
    for dir in sorted_entries(&root.join("crates"))? {
        let name = file_name(&dir)?.to_owned();
        let src = dir.join("src");
        if src.is_dir() {
            collect(root, &src, &name, &mut found)?;
        }
    }
    Ok(found)
}

/// The paths in `dir`, sorted, so that the report keeps its order on every
/// system.
pub(super) fn sorted_entries(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>()?;
    entries.sort();
    Ok(entries)
}

/// The sources under `dir`, a folder of the crate `crate_name`, added to
/// `found`; test folders and files are left out.
fn collect(root: &Path, dir: &Path, crate_name: &str, found: &mut Vec<Source>) -> io::Result<()> {
    for path in sorted_entries(dir)? {
        let name = file_name(&path)?;
        if path.is_dir() {
            if !name.ends_with("_tests") && name != "tests" {
                collect(root, &path, crate_name, found)?;
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && name != "data.rs" && !name.ends_with("_tests.rs") {
            found.push(Source::new(shown(root, &path), crate_name, &fs::read_to_string(&path)?));
        }
    }
    Ok(())
}

/// `lines` with each item marked `#[cfg(test)]` blanked, from the attribute
/// to the item's end: a `mod tests` (after a `#[path]` or not), a helper
/// function, an `impl`. Read from the indentation, which rustfmt fixes: the
/// item ends at its first line if that ends it, else at the next line as
/// indented as the attribute that closes a block or ends in `;`.
pub(super) fn without_tests(lines: &[String]) -> Vec<String> {
    let mut code = lines.to_vec();
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim() == "#[cfg(test)]" {
            let end = test_item_end(lines, index);
            code[index..=end].iter_mut().for_each(String::clear);
            index = end;
        }
        index += 1;
    }
    code
}

/// The last line of the item that the `#[cfg(test)]` at `start` marks (the
/// last line of `lines` when it does not end).
fn test_item_end(lines: &[String], start: usize) -> usize {
    let indent = indent_of(&lines[start]);
    let first = (start + 1..lines.len()).find(|&i| !lines[i].trim_start().starts_with("#[")).unwrap_or(lines.len());
    let ends = |i: usize| {
        let text = lines[i].trim();
        if i == first {
            return text.ends_with(';') || text.ends_with('}');
        }
        indent_of(&lines[i]) == indent && (text.starts_with('}') || text.ends_with(';'))
    };
    (first..lines.len()).find(|&i| ends(i)).unwrap_or(lines.len().saturating_sub(1))
}

/// How many leading spaces `line` has.
fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The last part of `path`, refused when it is not UTF-8: the audit would
/// otherwise skip the file without saying so.
pub(super) fn file_name(path: &Path) -> io::Result<&str> {
    let name = path.file_name().ok_or_else(|| io::Error::other(format!("{}: no file name", path.display())))?;
    name.to_str().ok_or_else(|| io::Error::other(format!("{}: a file name that is not UTF-8", path.display())))
}

/// The files that are too long.
pub(super) fn size_findings(files: &[Source]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for file in files {
        let count = file.code_line_count();
        if count > MAX_FILE_LINE_COUNT {
            let message = format!("{count} lines of code: split it before adding to it (limit {MAX_FILE_LINE_COUNT})");
            findings.push(Finding::new(Level::Error, "file size", file.path.clone(), message));
        } else if count > FILE_LINE_COUNT {
            let message = format!("{count} lines of code (about {FILE_LINE_COUNT} is the size)");
            findings.push(Finding::new(Level::Warning, "file size", file.path.clone(), message));
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::without_tests;

    fn blanked(lines: &[&str]) -> Vec<String> {
        without_tests(&lines.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn only_the_items_marked_for_tests_are_blanked() {
        let code = blanked(&[
            "fn a() {}",
            "#[cfg(test)]",
            "fn helper() -> u8 {",
            "    1",
            "}",
            "fn b() {}",
            "#[cfg(test)]",
            "#[path = \"x_tests.rs\"]",
            "mod tests;",
            "fn c() {}",
            "#[cfg(test)]",
            "mod tests {",
            "    fn d() {}",
            "}",
        ]);
        let kept: Vec<&str> = code.iter().map(String::as_str).filter(|l| !l.is_empty()).collect();
        assert_eq!(kept, ["fn a() {}", "fn b() {}", "fn c() {}"]);
        assert_eq!(code.len(), 14);
    }

    #[test]
    fn an_item_inside_an_impl_ends_at_its_own_indentation() {
        let code = blanked(&[
            "impl A {",
            "    #[cfg(test)]",
            "    fn pending(&self) -> bool {",
            "        true",
            "    }",
            "",
            "    fn b(&self) {}",
            "}",
        ]);
        assert_eq!(code[6], "    fn b(&self) {}");
        assert_eq!(code[7], "}");
        assert!(code[1..5].iter().all(String::is_empty));
    }
}

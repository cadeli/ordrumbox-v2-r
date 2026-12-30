//! The rules of AGENTS.md that a line of code can break: names (of files
//! too), `#[allow]`, globals, re-exports that alias another module,
//! references to the web version's sources, and the depth of nesting (a
//! heuristic from the indentation).
// audit: allow(js reference): this file holds the rule, and names what it looks for.

use super::sources::Source;
use super::{Finding, Level};

/// Names AGENTS.md ("Naming") bans, as a whole identifier.
const BANNED_NAMES: [&str; 8] = ["mgr", "ctx", "tmp", "util", "utils", "helper", "helpers", "misc"];

/// An `if`, `match` or loop deeper than this many levels is a warning.
const MAX_NESTING: usize = 3;

/// Every rule, over the code of `files`.
pub(super) fn check(files: &[Source]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for file in files {
        file_name(file, &mut findings);
        for (index, line) in file.lines.iter().enumerate() {
            if is_js_reference(line) {
                let place = format!("{}:{}", file.path, index + 1);
                let message = "the web version's JS is no reference: say why in this code's own terms";
                findings.push(Finding::new(Level::Error, "js reference", place, message));
            }
        }
        let code = strip_lines(file.code());
        for (index, line) in code.iter().enumerate() {
            let place = format!("{}:{}", file.path, index + 1);
            names(file, line, &place, &mut findings);
            attributes(line, &place, &mut findings);
        }
        re_exports(file, &code, &mut findings);
        nesting(&file.path, &code, &mut findings);
    }
    findings
}

/// A `pub use` outside `lib.rs` that gives a second home to something of
/// another module or crate. A parent re-exporting its own parts (`mod draw;`
/// then `pub use draw::draw;`, a folder module's public surface) and a
/// `macro_rules!` made importable by path are fine. `code` is the file's
/// code, stripped.
fn re_exports(file: &Source, code: &[String], findings: &mut Vec<Finding>) {
    if file.path.ends_with("/lib.rs") {
        return;
    }
    let declared = |keyword: &str| -> Vec<String> {
        let names = code.iter().filter_map(|line| {
            let line = line.trim_start();
            let line = line.strip_prefix("pub ").or_else(|| line.strip_prefix("pub(crate) ")).unwrap_or(line);
            let line = line.strip_prefix("pub(super) ").unwrap_or(line);
            line.strip_prefix(keyword).and_then(|rest| identifiers(rest).next()).map(str::to_owned)
        });
        names.collect()
    };
    let (modules, macros) = (declared("mod "), declared("macro_rules! "));
    for (index, line) in code.iter().enumerate() {
        let Some(path) = re_exported_path(line) else { continue };
        let mut segments = path.trim_start_matches("::").split("::").map(str::trim);
        let first = match segments.next() {
            Some("self") => segments.next().unwrap_or_default(),
            first => first.unwrap_or_default(),
        };
        let first = first.trim_matches(|c: char| c == '{' || c == ';' || c.is_whitespace());
        if modules.iter().chain(&macros).any(|name| name == first) {
            continue;
        }
        let place = format!("{}:{}", file.path, index + 1);
        let message = format!("`{}`: one thing, one home; import it from where it is", shorten(line.trim()));
        findings.push(Finding::new(Level::Error, "re-export", place, message));
    }
}

/// The path of a `pub use` (any visibility but private) on `line`.
fn re_exported_path(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("pub")?;
    let rest = match rest.strip_prefix('(') {
        Some(inside) => &inside[inside.find(')')? + 1..],
        None => rest,
    };
    rest.trim_start().strip_prefix("use ")
}

/// A file named after a word that says nothing (`helpers.rs`, `misc_*.rs`).
fn file_name(file: &Source, findings: &mut Vec<Finding>) {
    let stem = file.path.rsplit('/').next().unwrap_or_default().trim_end_matches(".rs");
    if let Some(word) = stem.split('_').find(|part| BANNED_NAMES.contains(part)) {
        let message = format!("`{word}` in a file name says nothing: name the file after what it holds");
        findings.push(Finding::new(Level::Error, "naming", file.path.clone(), message));
    }
}

/// A line that cites a JS source file or the JS app.
fn is_js_reference(line: &str) -> bool {
    let cites_file = [".js`", ".js)", ".js ", ".js,", ".js.", ".js:", ".mjs"].iter().any(|end| line.contains(end))
        || line.trim_end().ends_with(".js");
    cites_file || identifiers(line).any(|word| word == "JS")
}

/// A string literal left open at the end of a line, so that the next line
/// starts inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpenString {
    None,
    Plain,
    /// A raw string of this many `#`.
    Raw(usize),
}

/// The lines of `lines` without their comments and the inside of their
/// string literals, raw ones (`r#"…"#`) too; a literal that spans lines
/// (a usage text) blanks the lines it covers.
pub(super) fn strip_lines(lines: &[String]) -> Vec<String> {
    let mut open = OpenString::None;
    lines.iter().map(|line| strip(line, &mut open)).collect()
}

/// `line` without its comment and the inside of its string literals, from
/// inside the literal `open` when the line before left one open; `open` is
/// the literal this line leaves open.
fn strip(line: &str, open: &mut OpenString) -> String {
    let mut out = String::with_capacity(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    if let OpenString::Raw(hashes) = *open {
        let Some(end) = raw_string_end(&chars, 0, hashes) else { return out };
        *open = OpenString::None;
        i = end + 1;
    }
    while i < chars.len() {
        let c = chars[i];
        if *open == OpenString::Plain {
            match c {
                '\\' => i += 1,
                '"' => *open = OpenString::None,
                _ => {}
            }
        } else if let Some(hashes) = raw_string_hashes(&chars, i) {
            // Past the closing quote and its hashes; a raw string still open
            // at the end of the line goes on on the next one.
            let Some(end) = raw_string_end(&chars, i + hashes + 2, hashes) else {
                *open = OpenString::Raw(hashes);
                break;
            };
            i = end;
        } else if c == '\'' && chars.get(i + 1) == Some(&'"') && chars.get(i + 2) == Some(&'\'') {
            i += 2;
        } else if c == '"' {
            *open = OpenString::Plain;
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// The number of `#` of a raw string literal that opens at `i` (`r"`,
/// `r#"`, `br##"`…), `None` if none does.
fn raw_string_hashes(chars: &[char], i: usize) -> Option<usize> {
    let is_word = |c: &char| c.is_alphanumeric() || *c == '_';
    let before = i.checked_sub(1).and_then(|b| chars.get(b));
    let after_byte_prefix = before == Some(&'b') && !i.checked_sub(2).and_then(|b| chars.get(b)).is_some_and(is_word);
    if chars.get(i) != Some(&'r') || (before.is_some_and(is_word) && !after_byte_prefix) {
        return None;
    }
    let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
    (chars.get(i + 1 + hashes) == Some(&'"')).then_some(hashes)
}

/// The index of the last `#` (or of the quote) that closes a raw string of
/// `hashes` hashes, searched from `from`.
fn raw_string_end(chars: &[char], from: usize, hashes: usize) -> Option<usize> {
    (from..chars.len())
        .find(|&q| chars[q] == '"' && chars.get(q + 1..q + 1 + hashes).is_some_and(|h| h.iter().all(|&c| c == '#')))
        .map(|q| q + hashes)
}

/// The identifiers of `code`.
fn identifiers(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| w.starts_with(|c: char| c.is_alphabetic() || c == '_'))
}

/// The names of one stripped line of code that AGENTS.md ("Naming", "Code
/// conventions") bans.
fn names(file: &Source, code: &str, place: &str, findings: &mut Vec<Finding>) {
    let mut push = |message: String| findings.push(Finding::new(Level::Error, "naming", place, message));
    let words: Vec<&str> = identifiers(code).collect();
    for (i, word) in words.iter().enumerate() {
        if word.starts_with("nb_") || word.starts_with("num_") {
            push(format!("`{word}`: a number of things ends in `_count`"));
        } else if word.ends_with("_idx") {
            push(format!("`{word}`: an index ends in `_index`"));
        } else if i > 0 && words[i - 1] == "fn" && word.starts_with("get_") && *word != "get_mut" {
            push(format!("`{word}`: an accessor is named after its field, with no `get_`"));
        } else if BANNED_NAMES.contains(word) && !code.contains(&format!("{word}::")) {
            push(format!("`{word}`: a name that says nothing"));
        } else if file.crate_name != "ordrumbox-ui" && word.split('_').any(|part| part == "bar" || part == "bars") {
            push(format!("`{word}`: a measure is a measure, never a bar (UI chrome only)"));
        }
    }
}

/// A bare `#[allow]` or a global that changes, on one stripped line.
fn attributes(code: &str, place: &str, findings: &mut Vec<Finding>) {
    let mut push = |rule: &'static str, message: &str| findings.push(Finding::new(Level::Error, rule, place, message));
    if code.contains("#[allow(") || code.contains("#![allow(") {
        push("allow", "use `#[expect(lint, reason = \"…\")]`, never a bare `#[allow]`");
    }
    if code.contains("static mut ") || code.contains("thread_local!") {
        push("globals", "no `static mut` or `thread_local`: pass the parameter");
    } else if is_mutable_static(code) {
        push("globals", "no `static` that changes (lock, atomic, cell): pass the parameter");
    }
}

/// Types that let a `static` change after it is made.
const INTERIOR_MUTABILITY: [&str; 8] =
    ["Mutex", "RwLock", "OnceLock", "OnceCell", "LazyLock", "LazyCell", "Cell", "RefCell"];

/// A `static` item whose type can change: a lock, a cell or an atomic.
fn is_mutable_static(code: &str) -> bool {
    let text = code.trim_start();
    let text = text.strip_prefix("pub").map_or(text, |rest| rest.trim_start_matches(|c| c != ' ').trim_start());
    let Some((_, kind)) = text.strip_prefix("static ").and_then(|rest| rest.split_once(':')) else { return false };
    identifiers(kind).any(|word| INTERIOR_MUTABILITY.contains(&word) || word.starts_with("Atomic"))
}

/// Lines that open an `if`, a `match` or a loop deeper than [`MAX_NESTING`]
/// levels. Read from the indentation, which rustfmt fixes: a block ends at
/// the next line that is no deeper than the line that opened it. `code` is
/// the stripped code of the file at `path`.
fn nesting(path: &str, code: &[String], findings: &mut Vec<Finding>) {
    let mut open: Vec<usize> = Vec::new();
    for (index, code) in code.iter().enumerate() {
        let text = code.trim();
        if text.is_empty() {
            continue;
        }
        let indent = code.len() - code.trim_start().len();
        while open.last().is_some_and(|&top| top >= indent) {
            open.pop();
        }
        if is_function(text) {
            open.clear();
        }
        let is_else = text.starts_with("} else");
        if is_else || opens_block(text) {
            if open.len() >= MAX_NESTING && !is_else {
                let message =
                    format!("`{}` is nested {} levels deep (limit {MAX_NESTING})", shorten(text), open.len() + 1);
                findings.push(Finding::new(Level::Warning, "nesting", format!("{path}:{}", index + 1), message));
            }
            open.push(indent);
        }
    }
}

/// A line that opens a function, where the depth starts again.
fn is_function(text: &str) -> bool {
    let text = text.strip_prefix("pub").map_or(text, |rest| rest.trim_start_matches(|c| c != ' ').trim_start());
    ["fn ", "const fn ", "async fn ", "unsafe fn "].iter().any(|p| text.starts_with(p))
}

/// Keywords that open a block whose depth counts.
const BLOCK_KEYWORDS: [&str; 5] = ["if ", "match ", "for ", "while ", "loop {"];

/// A line that opens an `if`, a `match` or a loop: at its start, or as the
/// value of a `let` (`let x = match …`) or of a match arm (`… => if …`).
fn opens_block(text: &str) -> bool {
    let starts_block = |part: &str| BLOCK_KEYWORDS.iter().any(|k| part.trim_start().starts_with(k));
    starts_block(text) || [" = ", "=> "].iter().any(|separator| text.split(separator).skip(1).any(starts_block))
}

/// The start of `text`, for a message.
fn shorten(text: &str) -> String {
    text.chars().take(40).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One line, stripped as the first of a file.
    fn stripped(line: &str) -> String {
        strip(line, &mut OpenString::None)
    }

    #[test]
    fn strings_and_comments_are_stripped() {
        assert_eq!(stripped(r#"let a = "x // y"; // z"#), "let a = ; ");
        assert_eq!(stripped(r#"let c = '"'; f(c)"#), "let c = ; f(c)");
    }

    #[test]
    fn a_raw_string_hides_its_quotes_and_slashes() {
        assert_eq!(stripped(r###"let j = r#"{"a":"http://x"}"#; let nb_x = 1;"###), "let j = ; let nb_x = 1;");
        assert_eq!(stripped(r#"let b = br"//"; g()"#), "let b = b; g()");
        assert_eq!(stripped(r##"let o = r#"open"##), "let o = ");
        // `r` ending a word opens nothing.
        assert_eq!(stripped(r#"for"x""#), "for");
    }

    #[test]
    fn a_string_over_several_lines_is_no_code() {
        let lines =
            ["const USAGE: &str = \"usage:", "  let nb_x = tmp;", "\"; let a = 1;", "let r = r#\"a", "b\"# ; f()"];
        let code = strip_lines(&lines.map(str::to_owned));
        assert_eq!(code, ["const USAGE: &str = ", "", "; let a = 1;", "let r = ", " ; f()"]);
    }

    #[test]
    fn blocks_open_at_the_start_and_as_a_value() {
        for line in ["if a {", "match x {", "loop {", "let x = match y {", "Some(v) => if v {", "x = for_each"] {
            assert_eq!(opens_block(line), !line.ends_with("for_each"), "{line}");
        }
        assert!(!opens_block("let loop_steps = 4;"));
        assert!(!opens_block("if_else(a);"));
    }

    #[test]
    fn a_match_as_a_value_counts_in_the_depth() {
        let lines = [
            "fn f() {",
            "    for a in b {",
            "        if c {",
            "            let d = match e {",
            "                F => if g {",
            "                    h();",
        ];
        let mut findings = Vec::new();
        nesting("a.rs", &lines.map(str::to_owned), &mut findings);
        let places: Vec<&str> = findings.iter().map(|f| f.place.as_str()).collect();
        assert_eq!(places, ["a.rs:5"]);
    }
}

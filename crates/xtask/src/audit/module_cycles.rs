//! Cycles between the modules of a crate, which AGENTS.md ("Decoupling")
//! refuses and rustc accepts: modules that use each other, directly or
//! through others. A module is one that `lib.rs` (or `main.rs`) declares, with
//! all its files. What it uses is read from its paths (`crate::…`, and
//! `super::…` where it climbs to the root), a name that the root re-exports
//! counting for its module; a path a macro writes is not seen.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::rules::strip_lines;
use super::sources::Source;
use super::{Finding, Level};

/// The cycles that were there before this rule, by crate: they may only
/// shrink. A cycle cut leaves the list; none is added to it.
const KNOWN: [(&str, &[&str]); 4] = [
    (
        "ordrumbox-core",
        &[
            "automation",
            "groove",
            "hit",
            "note",
            "pattern",
            "pattern_engine",
            "song",
            "sub_events",
            "switch",
            "tags",
            "track",
            "variation",
        ],
    ),
    ("ordrumbox-engine", &["kit", "renamed_samples"]),
    ("ordrumbox-engine", &["midi", "pass"]),
    ("ordrumbox-logic", &["compose", "generate"]),
];

/// Where each module uses each other one first (`path:line`), by user then used.
type Uses = BTreeMap<String, BTreeMap<String, String>>;

/// The cycles of every crate that are not [`KNOWN`], and the known ones that shrank.
pub(super) fn check(files: &[Source]) -> Vec<Finding> {
    let mut crates: BTreeMap<&str, Vec<&Source>> = BTreeMap::new();
    for file in files {
        crates.entry(&file.crate_name).or_default().push(file);
    }
    let findings = crates.into_iter().flat_map(|(name, files)| {
        let known: Vec<&[&str]> = KNOWN.iter().filter(|(of, _)| *of == name).map(|(_, modules)| *modules).collect();
        crate_findings(name, &uses(&files), &known)
    });
    findings.collect()
}

/// The findings of the crate `name`, whose modules use each other as `uses`
/// says and whose `known` cycles are let through.
fn crate_findings(name: &str, uses: &Uses, known: &[&[&str]]) -> Vec<Finding> {
    let cycles = cycles(uses);
    let is_within = |cycle: &BTreeSet<&str>, known: &[&str]| cycle.iter().all(|module| known.contains(module));
    let mut findings = Vec::new();
    for cycle in &cycles {
        if known.iter().any(|known| is_within(cycle, known)) {
            continue;
        }
        let added = cycle.iter().filter(|module| !known.iter().any(|known| known.contains(module)));
        let Some(path) = added.filter_map(|module| shortest_cycle(uses, module)).min_by_key(Vec::len) else { continue };
        findings.push(cycle_finding(uses, &path, cycle.len()));
    }
    for known in known {
        if !cycles.iter().any(|cycle| cycle.len() == known.len() && is_within(cycle, known)) {
            let message = format!("the known cycle of {} is not whole any more: shorten `KNOWN`", known.join(", "));
            findings.push(Finding::new(Level::Error, RULE, format!("crates/{name}"), message));
        }
    }
    findings
}

/// The rule's name in the report.
const RULE: &str = "module cycle";

/// The finding of the cycle along `path` (its first module again at its end),
/// one of a knot of `count` modules.
fn cycle_finding(uses: &Uses, path: &[&str], count: usize) -> Finding {
    let steps: Vec<(&str, &str)> = path.windows(2).map(|pair| (pair[1], uses[pair[0]][pair[1]].as_str())).collect();
    let shown: String = steps.iter().map(|(used, place)| format!(" -> {used} ({place})")).collect();
    let message = format!("{}{shown}, {count} modules in all: move what they share to a module of its own", path[0]);
    Finding::new(Level::Error, RULE, steps[0].1, message)
}

/// The sets of modules that reach each other, of two modules or more.
fn cycles(uses: &Uses) -> Vec<BTreeSet<&str>> {
    let reached: BTreeMap<&str, BTreeSet<&str>> = uses.keys().map(|m| (m.as_str(), reached_from(uses, m))).collect();
    let mut found: Vec<BTreeSet<&str>> = Vec::new();
    for (&module, others) in &reached {
        if others.contains(module) && !found.iter().any(|cycle| cycle.contains(module)) {
            let is_mutual = |other: &&str| reached.get(other).is_some_and(|back| back.contains(module));
            found.push(others.iter().copied().filter(is_mutual).collect());
        }
    }
    found
}

/// The modules `module` uses, directly or through others: itself too when it is in a cycle.
fn reached_from<'a>(uses: &'a Uses, module: &str) -> BTreeSet<&'a str> {
    let mut reached = BTreeSet::new();
    let mut waiting: Vec<&str> = used_by(uses, module).collect();
    while let Some(next) = waiting.pop() {
        if reached.insert(next) {
            waiting.extend(used_by(uses, next));
        }
    }
    reached
}

/// The modules `module` uses directly.
fn used_by<'a>(uses: &'a Uses, module: &str) -> impl Iterator<Item = &'a str> + use<'a> {
    uses.get(module).into_iter().flat_map(|used| used.keys().map(String::as_str))
}

/// The shortest way from `module` back to itself, both ends included.
fn shortest_cycle<'a>(uses: &'a Uses, module: &'a str) -> Option<Vec<&'a str>> {
    let mut paths = VecDeque::from([vec![module]]);
    let mut seen = BTreeSet::new();
    while let Some(path) = paths.pop_front() {
        for next in used_by(uses, path[path.len() - 1]) {
            let longer = [path.as_slice(), &[next]].concat();
            if next == module {
                return Some(longer);
            }
            if seen.insert(next) {
                paths.push_back(longer);
            }
        }
    }
    None
}

/// What the modules of the crate made of `files` use of each other.
fn uses(files: &[&Source]) -> Uses {
    let root = Root::new(files);
    let mut uses = Uses::new();
    for file in files {
        let Some(module) = root.module_of(file) else { continue };
        for (line, path) in paths(&strip_lines(file.code())) {
            let Some(name) = name_at_root(&path, depth(file)) else { continue };
            if let Some(used) = root.home(name).filter(|used| *used != module) {
                let place = || format!("{}:{line}", file.path);
                uses.entry(module.to_owned()).or_default().entry(used.to_owned()).or_insert_with(place);
            }
        }
    }
    uses
}

/// What the root of a crate (`lib.rs`, `main.rs`) says of its modules.
#[derive(Debug, Default)]
struct Root {
    modules: BTreeSet<String>,
    /// The module of each name the root re-exports.
    re_exported: BTreeMap<String, String>,
    /// The file that declares each file named by a `#[path]`, both without `.rs`, from `src/`.
    declared_by: BTreeMap<String, String>,
}

impl Root {
    fn new(files: &[&Source]) -> Self {
        let mut root = Self::default();
        for file in files {
            let from_src = from_src(file);
            for named in file.code().iter().filter_map(|line| line.trim().strip_prefix("#[path = \"")) {
                let named = named.trim_end_matches("\"]").trim_end_matches(".rs");
                let folder = from_src.rsplit_once('/').map_or(String::new(), |(folder, _)| format!("{folder}/"));
                root.declared_by.insert(format!("{folder}{named}"), from_src.to_owned());
            }
            if !is_root(file) {
                continue;
            }
            let code = strip_lines(file.code());
            root.modules.extend(code.iter().filter_map(|line| declared_module(line)).map(str::to_owned));
            for (_, path) in paths(&code) {
                let mut names = path.iter().filter(|name| *name != "crate");
                if let (Some(module), Some(name)) = (names.next(), path.last()) {
                    root.re_exported.insert(name.clone(), module.clone());
                }
            }
        }
        root
    }

    /// The module `file` is a part of: none for the root itself, and for what only the tests build.
    fn module_of(&self, file: &Source) -> Option<&str> {
        let mut path = from_src(file);
        // Each step climbs to the file that declares this one, or whose folder holds it.
        for _ in 0..=self.declared_by.len() {
            let first = path.split('/').next().unwrap_or_default();
            if let Some(module) = self.modules.get(first) {
                return Some(module);
            }
            path = self.declared_by.get(path).or_else(|| self.declared_by.get(first))?;
        }
        None
    }

    /// The module that holds `name`, used from the root: itself, or the one it is re-exported from.
    fn home(&self, name: &str) -> Option<&str> {
        self.modules.get(name).or_else(|| self.modules.get(self.re_exported.get(name)?)).map(String::as_str)
    }
}

/// The module that `line` declares in a file of its own (`mod name;`).
fn declared_module(line: &str) -> Option<&str> {
    let (before, name) = line.trim().strip_suffix(';')?.split_once("mod ")?;
    (before.is_empty() || before.starts_with("pub")).then_some(name)
}

/// The path of `file` from its crate's `src/`, without `.rs` or `/mod.rs`.
fn from_src(file: &Source) -> &str {
    let path = file.path.split_once("/src/").map_or(file.path.as_str(), |(_, path)| path);
    let path = path.trim_end_matches(".rs");
    path.strip_suffix("/mod").unwrap_or(path)
}

fn is_root(file: &Source) -> bool {
    matches!(from_src(file), "lib" | "main")
}

/// How many modules `file` is under the root: one for a module of the root.
fn depth(file: &Source) -> usize {
    from_src(file).split('/').count()
}

/// The name that `path`, in a file `depth` modules under the root, takes at
/// the root: after `crate`, or after as many `super` as it is deep.
fn name_at_root(path: &[String], depth: usize) -> Option<&str> {
    let climbed = path.iter().take_while(|name| *name == "super").count();
    let start = if path.first().is_some_and(|name| name == "crate") { 1 } else { climbed };
    (start == 1 && climbed == 0 || climbed == depth).then(|| path.get(start).map(String::as_str))?
}

/// The paths of the stripped `code` with their line (from 1): those of a
/// group (`a::{b, c::d}`) one by one, and a name renamed (`as`) under its own.
fn paths(code: &[String]) -> Vec<(usize, Vec<String>)> {
    let mut found = Vec::new();
    // The path being read, and the paths that the open groups start from.
    let mut path: Vec<String> = Vec::new();
    let mut groups: Vec<Vec<String>> = Vec::new();
    // Whether what came last is a `::`, which the next name goes on.
    let mut goes_on = false;
    let lines = code.iter().zip(1..);
    for (token, line) in lines.flat_map(|(text, line)| tokens(text).map(move |token| (token, line))) {
        match token {
            "::" => goes_on = true,
            "{" => {
                // A block, unless a `::` opens it: its paths start afresh.
                let start = if goes_on { std::mem::take(&mut path) } else { Vec::new() };
                groups.push(start);
                goes_on = false;
            }
            "}" => {
                groups.pop();
                goes_on = false;
            }
            name if name.starts_with(|c: char| c.is_alphabetic() || c == '_') => {
                if !goes_on {
                    path = groups.last().cloned().unwrap_or_default();
                }
                path.push(name.to_owned());
                goes_on = false;
                if path.len() > 1 {
                    found.push((line, path.clone()));
                }
            }
            _ => goes_on = false,
        }
    }
    found
}

/// The names of `line`, its `::`, and each of its other characters but the spaces.
fn tokens(line: &str) -> impl Iterator<Item = &str> {
    let mut rest = line.trim_start();
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let length = if is_word(first) {
            rest.find(|c| !is_word(c)).unwrap_or(rest.len())
        } else if rest.starts_with("::") {
            2
        } else {
            first.len_utf8()
        };
        let (token, after) = rest.split_at(length);
        rest = after.trim_start();
        Some(token)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The findings of a crate `demo` made of `files` (a path from `src/`, its
    /// text), whose `known` cycles are let through: their messages.
    fn found(files: &[(&str, &str)], known: &[&[&str]]) -> Vec<String> {
        let files: Vec<Source> =
            files.iter().map(|(path, text)| Source::new(format!("crates/demo/src/{path}"), "demo", text)).collect();
        let findings = crate_findings("demo", &uses(&files.iter().collect::<Vec<_>>()), known);
        findings.into_iter().map(|finding| finding.message).collect()
    }

    const ROOT: (&str, &str) = ("lib.rs", "mod a;\nmod b;\nmod c;\npub use b::{Beat, draw as paint};\n");

    #[test]
    fn modules_that_use_each_other_are_a_cycle_shown_with_its_places() {
        let files = [
            ROOT,
            ("a.rs", "use crate::b::X;"),
            ("b.rs", "mod draw;"),
            ("b/draw.rs", "\nuse crate::{\n    c::{Y, Z},\n};"),
            ("c.rs", "fn f() { crate::a::g(); }"),
        ];
        let [message] = &found(&files, &[])[..] else { panic!("one cycle") };
        let path = "a -> b (crates/demo/src/a.rs:1) -> c (crates/demo/src/b/draw.rs:3) -> a (crates/demo/src/c.rs:1)";
        assert!(message.starts_with(path), "{message}");
    }

    #[test]
    fn every_way_to_name_a_module_counts() {
        let uses_b = [
            "use crate::Beat;",
            "use crate::paint;",
            "use crate::{c, b};",
            "use super::b::X;",
            "fn f(x: crate::b::X) {}",
            "pub(crate) use crate::b as d;",
        ];
        for line in uses_b {
            assert_eq!(found(&[ROOT, ("a.rs", line), ("b.rs", "use crate::a;")], &[]).len(), 1, "{line}");
        }
        assert_eq!(found(&[ROOT, ("a/x.rs", "use super::super::b;"), ("b.rs", "use crate::a;")], &[]).len(), 1);
    }

    #[test]
    fn what_is_not_a_use_of_a_module_of_the_root_does_not_count() {
        let others = [
            "// crate::b",
            "const S: &str = \"crate::b\";",
            "use std::b;",
            "use crate::a::b;",
            "#[cfg(test)]\nuse crate::b;",
            "struct S { b: u8 }",
        ];
        for line in others {
            assert_eq!(found(&[ROOT, ("a.rs", line), ("b.rs", "use crate::a;")], &[]), [""; 0], "{line}");
        }
        // Its own part, not the module of the same name.
        assert_eq!(found(&[ROOT, ("a/x.rs", "use super::b;"), ("b.rs", "use crate::a;")], &[]), [""; 0]);
    }

    #[test]
    fn a_file_named_by_a_path_is_part_of_the_module_that_declares_it() {
        let files = [
            ROOT,
            ("a.rs", "#[path = \"a_files.rs\"]\nmod a_files;"),
            ("a_files.rs", "#[path = \"a_files/list.rs\"]\nmod list;"),
            ("a_files/list.rs", "use crate::b;"),
            ("b.rs", "use crate::a;"),
        ];
        assert_eq!(found(&files, &[]).len(), 1);
    }

    #[test]
    fn a_known_cycle_may_shrink_and_not_grow() {
        let pair = [ROOT, ("a.rs", "use crate::b;"), ("b.rs", "use crate::a;")];
        assert_eq!(found(&pair, &[&["a", "b"]]), [""; 0]);
        let shorten = found(&pair, &[&["a", "b", "c"]]);
        assert!(shorten.len() == 1 && shorten[0].contains("shorten `KNOWN`"), "{shorten:?}");
        let grown = [pair[0], pair[1], ("b.rs", "use crate::{a, c};"), ("c.rs", "use crate::b;")];
        let grown = found(&grown, &[&["a", "b"]]);
        assert!(grown[0].starts_with("c -> b"), "the module that joined it: {grown:?}");
    }
}

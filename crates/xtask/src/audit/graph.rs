//! The crates' dependencies against the table of AGENTS.md, "Layout":
//! they only point down, and each crate takes only the third-party crates
//! that its role allows.

use std::fs;
use std::io;
use std::path::Path;

use super::{Finding, Level};

/// A crate, the workspace crates it may depend on, and the third-party
/// crates it may depend on (by the name of its `Cargo.toml`).
struct Allowed {
    name: &'static str,
    internal: &'static [&'static str],
    external: &'static [&'static str],
}

const ALLOWED: [Allowed; 10] = [
    Allowed { name: "ordrumbox-core", internal: &[], external: &[] },
    Allowed { name: "ordrumbox-dsp", internal: &[], external: &[] },
    Allowed { name: "ordrumbox-logic", internal: &["ordrumbox-core"], external: &[] },
    Allowed { name: "ordrumbox-engine", internal: &["ordrumbox-core", "ordrumbox-dsp"], external: &[] },
    Allowed {
        name: "ordrumbox-probe",
        internal: &["ordrumbox-core", "ordrumbox-dsp", "ordrumbox-engine"],
        external: &[],
    },
    Allowed {
        name: "ordrumbox-system",
        internal: &["ordrumbox-core", "ordrumbox-dsp", "ordrumbox-logic", "ordrumbox-engine"],
        external: &[],
    },
    Allowed {
        name: "ordrumbox-ui",
        internal: &["ordrumbox-core", "ordrumbox-dsp", "ordrumbox-logic", "ordrumbox-engine", "ordrumbox-system"],
        external: &["fontdue"],
    },
    Allowed {
        name: "ordrumbox-app",
        internal: &["ordrumbox-core", "ordrumbox-engine", "ordrumbox-system", "ordrumbox-ui"],
        external: &["winit", "softbuffer", "cpal", "midir", "rfd"],
    },
    Allowed { name: "ordrumbox-test-support", internal: &[], external: &[] },
    Allowed { name: "xtask", internal: &[], external: &[] },
];

/// The `[dependencies]` of every crate that is in the table, and every crate
/// of `crates/` that is not.
pub(super) fn check(root: &Path) -> io::Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for dir in super::sources::sorted_entries(&root.join("crates"))? {
        let manifest = dir.join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        let folder = super::sources::file_name(&dir)?;
        let place = format!("crates/{folder}/Cargo.toml");
        let Some(allowed) = ALLOWED.iter().find(|a| a.name == folder) else {
            let message = "a crate that AGENTS.md's table does not list: add it there and to the audit";
            findings.push(Finding::new(Level::Error, "crate graph", place, message));
            continue;
        };
        for dependency in dependencies(&fs::read_to_string(&manifest)?) {
            let permitted = if dependency.starts_with("ordrumbox-") {
                allowed.internal.contains(&dependency.as_str())
            } else {
                allowed.external.contains(&dependency.as_str())
            };
            if !permitted {
                let message = format!("{} may not depend on {dependency}", allowed.name);
                findings.push(Finding::new(Level::Error, "crate graph", place.clone(), message));
            }
        }
    }
    Ok(findings)
}

/// The names under the `[dependencies]` tables of a manifest (target-specific
/// ones too; dev and build dependencies do not ship), and those declared as
/// a table of their own (`[dependencies.foo]`).
fn dependencies(manifest: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut in_dependencies = false;
    for line in manifest.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[') {
            in_dependencies = false;
            match dependency_header(header.trim_end_matches(']')) {
                Some(DependencyHeader::Table) => in_dependencies = true,
                Some(DependencyHeader::One(name)) => names.push(name.to_owned()),
                None => {}
            }
        } else if in_dependencies && !line.is_empty() && !line.starts_with('#') {
            let end = line.find(|c: char| c == '=' || c == '.' || c.is_whitespace()).unwrap_or(line.len());
            names.push(line[..end].trim_matches('"').to_owned());
        }
    }
    names
}

/// What a manifest's table header declares of the shipped dependencies.
#[derive(Debug, PartialEq)]
enum DependencyHeader<'a> {
    /// `[dependencies]`: one dependency per line below.
    Table,
    /// `[dependencies.foo]`: the dependency `foo`, its keys below.
    One(&'a str),
}

/// `header` (without its brackets) as a [`DependencyHeader`], the
/// `target.<cfg>.` prefix aside; `None` for any other table.
fn dependency_header(header: &str) -> Option<DependencyHeader<'_>> {
    let rest = match header.strip_prefix("target.") {
        Some(target) => target.rsplit_once(".dependencies").map(|(_, rest)| rest)?,
        None => header.strip_prefix("dependencies")?,
    };
    if rest.is_empty() {
        return Some(DependencyHeader::Table);
    }
    let name = rest.strip_prefix('.')?.trim().trim_matches('"');
    Some(DependencyHeader::One(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_declare_a_dependency_is_read() {
        let manifest = r#"
[package]
name = "x"

[dependencies]
fontdue = "0.9"
ordrumbox-core.workspace = true

[dependencies.winit]
version = "0.30"

[target.'cfg(windows)'.dependencies]
windows = "0.58"

[target.'cfg(unix)'.dependencies."libc"]
version = "0.2"

[dev-dependencies]
proptest = "1"

[dev-dependencies.criterion]
version = "0.5"

[target.'cfg(unix)'.build-dependencies.cc]
version = "1"
"#;
        assert_eq!(dependencies(manifest), ["fontdue", "ordrumbox-core", "winit", "windows", "libc"]);
    }
}

//! The size of the UI's `Session`, frozen: every module of `session.rs`
//! reaches all of its fields, so a new subject gets a module of the crate
//! instead (`roll_state.rs`), and the limits here only go down.

use super::sources::Source;
use super::{Finding, Level};

/// The file that declares `Session` and its modules.
const SESSION_FILE: &str = "crates/ordrumbox-ui/src/session.rs";
/// The `impl Session` blocks there are, tests apart.
const MAX_IMPL_COUNT: usize = 122;
/// The modules `session.rs` declares, tests apart.
const MAX_MODULE_COUNT: usize = 128;

/// The two counts over `files`, against their limits.
pub(super) fn check(files: &[Source]) -> Vec<Finding> {
    let ui = files.iter().filter(|f| f.crate_name == "ordrumbox-ui");
    let impls = ui.map(|f| count(f, "impl Session {")).sum();
    let modules = files.iter().filter(|f| f.path == SESSION_FILE).map(|f| count(f, "mod ")).sum();
    let counts =
        [("`impl Session` blocks", impls, MAX_IMPL_COUNT), ("modules of `session.rs`", modules, MAX_MODULE_COUNT)];
    counts.into_iter().filter_map(|(what, count, limit)| finding(what, count, limit)).collect()
}

/// How many lines of the code of `file` start with `start`.
fn count(file: &Source, start: &str) -> usize {
    file.code().iter().filter(|line| line.starts_with(start)).count()
}

/// What to say of `count` things called `what`, `limit` at most.
fn finding(what: &str, count: usize, limit: usize) -> Option<Finding> {
    let (level, advice) = match count.cmp(&limit) {
        std::cmp::Ordering::Equal => return None,
        std::cmp::Ordering::Greater => {
            (Level::Error, "put the new subject in a module of the crate, given what it needs")
        }
        std::cmp::Ordering::Less => (Level::Warning, "lower the limit in `audit/session_size.rs`"),
    };
    Some(Finding::new(level, "session size", SESSION_FILE, format!("{count} {what} (limit {limit}): {advice}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_is_an_error_and_a_limit_left_high_a_warning() {
        assert!(finding("blocks", 3, 3).is_none());
        assert_eq!(finding("blocks", 4, 3).map(|f| f.level), Some(Level::Error));
        assert_eq!(finding("blocks", 2, 3).map(|f| f.level), Some(Level::Warning));
    }

    #[test]
    fn only_the_code_apart_from_the_tests_counts() {
        let text = "impl Session {\n}\n#[cfg(test)]\nimpl Session {\n}\n";
        let file = Source::new(SESSION_FILE.into(), "ordrumbox-ui", text);
        assert_eq!(count(&file, "impl Session {"), 1);
    }
}

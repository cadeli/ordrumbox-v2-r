//! The size of the UI's `Session`, frozen: every module of `session.rs`
//! reaches all of its fields, so a new subject gets a module of the crate
//! instead (`roll_state.rs`), and the limits here only go down. So does the
//! knot its modules are in: the rule of `module_cycles.rs` takes `session`
//! whole, as it is one module of the crate.

use super::module_cycles::knotted_use_count;
use super::sources::Source;
use super::{Finding, Level};

/// The file that declares `Session` and its modules.
const SESSION_FILE: &str = "crates/ordrumbox-ui/src/session.rs";
/// The `impl Session` blocks there are, tests apart.
const MAX_IMPL_COUNT: usize = 122;
/// The modules `session.rs` declares, tests apart.
const MAX_MODULE_COUNT: usize = 128;
/// The times one of those modules names another that reaches it back. The
/// methods of `Session` they call on each other are not seen.
const MAX_KNOTTED_USE_COUNT: usize = 59;

/// What to do instead of a new module or a new block.
const NEW_SUBJECT: &str = "put the new subject in a module of the crate, given what it needs";
/// What to do instead of a use that closes or tightens a cycle.
const SHARED: &str = "move what the two modules share to a module of its own";

/// The three counts over `files`, against their limits.
pub(super) fn check(files: &[Source]) -> Vec<Finding> {
    let ui: Vec<&Source> = files.iter().filter(|f| f.crate_name == "ordrumbox-ui").collect();
    let impls = ui.iter().map(|f| count(f, "impl Session {")).sum();
    let modules = files.iter().filter(|f| f.path == SESSION_FILE).map(|f| count(f, "mod ")).sum();
    let knotted = knotted_use_count(&ui, "session");
    let counts = [
        ("`impl Session` blocks", impls, MAX_IMPL_COUNT, NEW_SUBJECT),
        ("modules of `session.rs`", modules, MAX_MODULE_COUNT, NEW_SUBJECT),
        ("uses in the cycles of `session.rs`'s modules", knotted, MAX_KNOTTED_USE_COUNT, SHARED),
    ];
    counts.into_iter().filter_map(|(what, count, limit, advice)| finding(what, count, limit, advice)).collect()
}

/// How many lines of the code of `file` start with `start`.
fn count(file: &Source, start: &str) -> usize {
    file.code().iter().filter(|line| line.starts_with(start)).count()
}

/// What to say of `count` things called `what`, `limit` at most: `advice` when there are more.
fn finding(what: &str, count: usize, limit: usize, advice: &str) -> Option<Finding> {
    let (level, advice) = match count.cmp(&limit) {
        std::cmp::Ordering::Equal => return None,
        std::cmp::Ordering::Greater => (Level::Error, advice),
        std::cmp::Ordering::Less => (Level::Warning, "lower the limit in `audit/session_size.rs`"),
    };
    Some(Finding::new(level, "session size", SESSION_FILE, format!("{count} {what} (limit {limit}): {advice}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_is_an_error_and_a_limit_left_high_a_warning() {
        assert!(finding("blocks", 3, 3, "").is_none());
        assert_eq!(finding("blocks", 4, 3, "").map(|f| f.level), Some(Level::Error));
        assert_eq!(finding("blocks", 2, 3, "").map(|f| f.level), Some(Level::Warning));
    }

    #[test]
    fn only_the_code_apart_from_the_tests_counts() {
        let text = "impl Session {\n}\n#[cfg(test)]\nimpl Session {\n}\n";
        let file = Source::new(SESSION_FILE.into(), "ordrumbox-ui", text);
        assert_eq!(count(&file, "impl Session {"), 1);
    }
}

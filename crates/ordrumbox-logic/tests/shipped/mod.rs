//! The data files of `assets/data/` the tests read, each read as the app
//! reads it, without an issue.

#![allow(
    dead_code,
    clippy::panic,
    reason = "a test helper: each test file uses a part of it, and a failed read fails the test"
)]

use ordrumbox_core::json::{self, Value};
use ordrumbox_core::{Scales, Styles};

/// File `name` of `assets/data/`, parsed.
pub fn data(name: &str) -> Value {
    let path = format!("{}/../../assets/data/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    json::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The shipped scales.
pub fn scales() -> Scales {
    let (scales, issues) = Scales::from_json(&data("scales.json"));
    assert!(issues.is_empty(), "{issues:#?}");
    scales
}

/// The shipped styles.
pub fn styles() -> Styles {
    let (styles, issues) = Styles::from_json(&data("styles.json"));
    assert_eq!(issues, [], "styles.json reads without an issue");
    styles
}

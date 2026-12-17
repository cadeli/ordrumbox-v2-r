//! What the MCP tests share: the library a session starts with, how long a
//! bridge may take, starting `ordrumbox --mcp` as a client does, and
//! reading a tool's answer.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use ordrumbox_core::json::Value;

/// The library the session starts with: held in memory, never saved.
pub const LIBRARY: &str = r#"{"patterns":[{"name":"rock","bpm":100,"tracks":[{"name":"KICK","notes":[{"beat":0}]}]}]}"#;
/// How long the bridge may take for the whole exchange: generous, as a
/// loaded machine may start and schedule it slowly.
pub const DEADLINE: Duration = Duration::from_secs(60);

/// The bridge, started as a client starts it, finding the window by the
/// file next to the library of `dir`; its input and output piped.
pub fn start_bridge(dir: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_ordrumbox"))
        .arg("--mcp")
        .env("ORDRUMBOX_LIBRARY", dir.join("library.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

/// The text of tool answer `answer`, and whether it is an error.
pub fn tool_text(answer: &Value) -> (String, bool) {
    let result = answer.get("result").unwrap_or_else(|| panic!("no result in {answer}"));
    let text = result.get("content").and_then(Value::as_array).and_then(|c| c.first()?.get("text")?.as_str());
    (text.unwrap().to_owned(), result.get("isError").and_then(Value::as_bool).unwrap())
}

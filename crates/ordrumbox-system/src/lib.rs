//! What orDrumbox asks of the computer it runs on, without a window or a
//! widget: the user's files, the assets and the kits read and written, other
//! programs run, the update check, the reports of a failure, and the MCP link
//! with its protocol. The UI calls it; it knows nothing of the UI.

pub mod assets;
mod background;
pub mod crash_log;
pub mod kits;
pub mod mcp;
pub mod mcp_link;
pub mod process;
pub mod single_instance;
pub mod startup_error;
pub mod store;
pub mod update;
pub mod user_data;
pub mod version;
mod waker;

pub use waker::Waker;

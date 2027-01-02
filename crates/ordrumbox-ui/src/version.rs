//! This program's build, as the title, the About box and the reports of a
//! failure give it.

/// This build, as the user is shown it: the version alone for a release, else
/// followed by `dev`, the commit (`+dirty` with local changes) and its date
/// (`build.rs`).
pub const BUILD: &str = concat!(env!("CARGO_PKG_VERSION"), env!("ORDRUMBOX_BUILD"));

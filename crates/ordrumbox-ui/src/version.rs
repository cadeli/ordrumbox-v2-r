//! This program's version and build, as the update check, the MCP link and
//! the About box give them.

/// This program's version.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// This build, as the user is shown it: the version alone for a release, else
/// followed by `dev`, the commit (`+dirty` with local changes) and its date
/// (`build.rs`).
pub const BUILD: &str = concat!(env!("CARGO_PKG_VERSION"), env!("ORDRUMBOX_BUILD"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_starts_with_the_version() {
        assert!(BUILD.starts_with(CURRENT));
    }
}

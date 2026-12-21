//! `cargo xtask`: the checks of AGENTS.md (`audit`) and the preparation of a
//! release (`release`).

use std::io;

mod audit;
mod release;

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((command, rest)) if command == "audit" => audit::run(rest),
        Some((command, rest)) if command == "release" => release::run(rest),
        _ => Err(io::Error::other(format!("{}\n{}", audit::USAGE, release::USAGE))),
    }
}

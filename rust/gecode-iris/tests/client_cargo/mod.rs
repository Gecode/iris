//! Cargo for the crates that tests write outside the workspace.
use std::{path::Path, process::Command};

/// The Cargo that runs the test. The generated crates have one target directory
/// between them, so the first builds `gecode-iris` and its dependencies and
/// the others reuse them. Every such crate needs a package name and binary
/// names of its own.
pub fn cargo() -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("client-target");
    command.env("CARGO_TARGET_DIR", target);
    command
}

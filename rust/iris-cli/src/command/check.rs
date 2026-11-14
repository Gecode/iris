use super::diagnostics::{ErrorOutput, Failure};
use crate::{CheckFailure, CheckedSpec, check_spec, format_name};
use clap::Args;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub struct Arguments {
    spec: PathBuf,
    #[command(flatten)]
    errors: ErrorOutput,
}
pub fn run(arguments: Arguments) -> u8 {
    match check(&arguments.spec) {
        Ok(report) => {
            println!("{report}");
            0
        }
        Err(failure) => arguments.errors.report(failure),
    }
}
/// Checks the reader spec at `path` and returns the line that reports success.
fn check(path: &Path) -> Result<String, Failure> {
    let (checked, _) = load_spec(path)?;
    let suffix = format_name(&checked.parsed)
        .filter(|n| !n.is_empty())
        .map_or_else(String::new, |n| format!(" (format {n})"));
    Ok(format!("{}: ok{suffix}", path.to_string_lossy()))
}
/// Reads the reader spec at `path` and checks it, returning the checked spec
/// and its source.
pub(super) fn load_spec(path: &Path) -> Result<(CheckedSpec, Vec<u8>), Failure> {
    let origin = path.to_string_lossy();
    let source =
        std::fs::read(path).map_err(|error| Failure::other(format!("{origin}: {error}")))?;
    match check_spec(&source, &origin) {
        Ok(checked) => Ok((checked, source)),
        Err(CheckFailure::Language(error)) => Err(Failure::spec(&error, &source)),
        Err(error) => Err(Failure::other(format!("{origin}: {error}"))),
    }
}

use super::{
    diagnostics::{ErrorOutput, Failure},
    operand::Stdin,
};
use crate::{CheckFailure, CheckedSpec, check_spec, format_name};
use clap::Args;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub struct Arguments {
    /// The reader spec; - reads standard input.
    spec: PathBuf,
    #[command(flatten)]
    stdin: Stdin,
    #[command(flatten)]
    errors: ErrorOutput,
}
pub fn run(arguments: Arguments) -> u8 {
    if let Err(status) = arguments
        .stdin
        .check_operands("check", [arguments.spec.as_path()])
    {
        return status;
    }
    match check(&arguments.spec, &arguments.stdin) {
        Ok(report) => {
            println!("{report}");
            0
        }
        Err(failure) => arguments.errors.report(failure),
    }
}
/// Checks the reader spec at `path` and returns the line that reports success.
fn check(path: &Path, stdin: &Stdin) -> Result<String, Failure> {
    let (checked, _) = load_spec(path, stdin)?;
    let suffix = format_name(&checked.parsed)
        .filter(|n| !n.is_empty())
        .map_or_else(String::new, |n| format!(" (format {n})"));
    Ok(format!("{}: ok{suffix}", stdin.name(path)))
}
/// Reads the reader spec at `path`, or standard input for `-`, and checks it,
/// returning the checked spec and its source.
pub(super) fn load_spec(path: &Path, stdin: &Stdin) -> Result<(CheckedSpec, Vec<u8>), Failure> {
    let origin = stdin.name(path);
    let source = stdin.read(path)?;
    match check_spec(&source, &origin) {
        Ok(checked) => Ok((checked, source)),
        Err(CheckFailure::Language(error)) => Err(Failure::spec(&error, &source)),
        Err(error) => Err(Failure::other(format!("{origin}: {error}"))),
    }
}

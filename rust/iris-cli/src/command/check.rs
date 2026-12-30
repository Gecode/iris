use super::{
    diagnostics::{ErrorOutput, Failure, SpecTexts, write_output},
    operand::Sources,
};
use crate::{CheckFailure, CheckedSpec, check_spec_with_libraries, format_name};
use clap::Args;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub struct Arguments {
    /// The reader spec; - reads standard input.
    spec: PathBuf,
    #[command(flatten)]
    sources: Sources,
    #[command(flatten)]
    errors: ErrorOutput,
}
pub fn run(arguments: Arguments) -> u8 {
    if let Err(status) = arguments
        .sources
        .check_operands("check", [arguments.spec.as_path()])
    {
        return status;
    }
    match check(&arguments.spec, &arguments.sources) {
        Ok(report) => write_output("check", format!("{report}\n").as_bytes()),
        Err(failure) => arguments.errors.report(failure),
    }
}
/// Checks the reader spec at `path` and returns the line that reports success.
fn check(path: &Path, sources: &Sources) -> Result<String, Failure> {
    let (checked, _) = load_spec(path, sources)?;
    let suffix = format_name(&checked.parsed)
        .filter(|n| !n.is_empty())
        .map_or_else(String::new, |n| format!(" (format {n})"));
    Ok(format!("{}: ok{suffix}", sources.name(path)))
}
/// Reads the libraries and the reader spec at `path`, or standard input for
/// `-`, and checks the spec with the libraries, returning the checked spec
/// and its source.
pub(super) fn load_spec(path: &Path, sources: &Sources) -> Result<(CheckedSpec, Vec<u8>), Failure> {
    let libraries = sources.libraries()?;
    let origin = sources.name(path);
    let source = sources.read(path)?;
    match check_spec_with_libraries(&source, &origin, &libraries) {
        Ok(checked) => Ok((checked, source)),
        Err(CheckFailure::Language(error)) => Err(Failure::of_spec(
            &error,
            SpecTexts {
                spec: &source,
                libraries: &libraries,
            },
        )),
        // The stop's location names the file.
        Err(CheckFailure::Stop(error)) => Err(Failure::resource(error)),
        Err(error) => Err(Failure::resource(format!("{origin}: {error}"))),
    }
}

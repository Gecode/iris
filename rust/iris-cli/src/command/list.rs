use super::{
    diagnostics::{ErrorOutput, Failure},
    operand::Stdin,
    read::{parse_spec, with_input},
};
use clap::Args;
use gecode_iris_core::{Catalog, InstanceKey};
use std::{
    io::{self, Write},
    path::PathBuf,
};

#[derive(Args)]
pub struct Arguments {
    /// The reader spec; - reads standard input.
    spec: PathBuf,
    /// The input files; - reads standard input.
    #[arg(required = true, num_args = 1..)]
    input: Vec<PathBuf>,
    #[command(flatten)]
    params: super::read::Parameters,
    #[command(flatten)]
    stdin: Stdin,
    /// Render catalog data as dzn instead of the instance listing.
    #[arg(long)]
    dzn: bool,
    #[command(flatten)]
    errors: ErrorOutput,
}
pub fn run(arguments: Arguments) -> u8 {
    let operands = std::iter::once(&arguments.spec).chain(&arguments.input);
    if let Err(status) = arguments
        .stdin
        .check_operands("list", operands.map(PathBuf::as_path))
    {
        return status;
    }
    match list(&arguments) {
        Ok(()) => 0,
        Err(failure) => arguments.errors.report(failure),
    }
}
fn list(arguments: &Arguments) -> Result<(), Failure> {
    if arguments.dzn {
        return Err(Failure::other(
            "catalog dzn has no form in the Specification yet; its command line is task v1-065",
        ));
    }
    let stdin = &arguments.stdin;
    let (source, spec) = parse_spec(&arguments.spec, stdin)?;
    let params = arguments.params.params();
    let mut out = io::stdout().lock();
    for input in &arguments.input {
        let catalog = with_input(&source, input, stdin, |bytes, origin| {
            spec.catalog(bytes, origin, &params)
        })?;
        write_catalog(&mut out, &stdin.name(input), &catalog)?;
    }
    Ok(())
}
/// Prints the instance count, then one line for each instance with a key or
/// a rejection: its zero-based index, its key and its rejection message.
fn write_catalog(out: &mut impl Write, path: &str, catalog: &Catalog) -> io::Result<()> {
    let count = catalog.len();
    writeln!(
        out,
        "{path}: {count} instance{}",
        if count == 1 { "" } else { "s" }
    )?;
    for entry in catalog.entries() {
        if entry.key().is_none() && entry.rejection().is_none() {
            continue;
        }
        write!(out, "  {}", entry.index())?;
        match entry.key() {
            Some(InstanceKey::Int(key)) => write!(out, " {key}")?,
            Some(InstanceKey::String(key)) => write!(out, " {key}")?,
            None => {}
        }
        if let Some(rejection) = entry.rejection() {
            write!(out, " (rejected: {})", rejection.message())?;
        }
        writeln!(out)?;
    }
    Ok(())
}

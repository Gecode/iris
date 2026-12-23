//! `iris list`: the catalog of each input's instances.
use super::{
    diagnostics::{ErrorOutput, Failure},
    operand::Sources,
    read::{Limits, LoadedSpec, Parameters},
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
    params: Parameters,
    #[command(flatten)]
    sources: Sources,
    #[command(flatten)]
    limits: Limits,
    /// Print the canonical catalog document of each input, one per line,
    /// instead of the listing.
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    errors: ErrorOutput,
}
pub fn run(arguments: Arguments) -> u8 {
    let operands = std::iter::once(&arguments.spec).chain(&arguments.input);
    if let Err(status) = arguments
        .sources
        .check_operands("list", operands.map(PathBuf::as_path))
    {
        return status;
    }
    let params = match arguments.params.params("list") {
        Ok(params) => params,
        Err(status) => return status,
    };
    match list(&arguments, &params) {
        Ok(document) => match io::stdout().lock().write_all(&document) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("iris list: {error}");
                1
            }
        },
        Err(failure) => arguments.errors.report(failure),
    }
}
/// The listing or catalog documents of every input, once all are read.
fn list(arguments: &Arguments, params: &gecode_iris_core::Params) -> Result<Vec<u8>, Failure> {
    let sources = &arguments.sources;
    let loaded = LoadedSpec::load(&arguments.spec, sources, &arguments.limits)?;
    let mut document = vec![];
    for input in &arguments.input {
        let catalog = loaded.with_input(input, sources, |spec, bytes, origin, options| {
            spec.catalog_with_options(bytes, origin, params, options)
        })?;
        if arguments.json {
            catalog.write_json(&mut document)?;
        } else {
            write_catalog(&mut document, &sources.name(input), &catalog)?;
        }
    }
    Ok(document)
}
/// Prints the instance count, then one line for each instance with a key or
/// a rejection: its zero-based index, its key and its rejection message. A
/// string key is quoted and escaped as the summary shows strings, so it
/// differs from an int key and from a rejection, and a message is escaped.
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
            Some(InstanceKey::String(key)) => write!(out, " {key:?}")?,
            None => {}
        }
        if let Some(rejection) = entry.rejection() {
            write!(out, " (rejected: ")?;
            for character in rejection.message().chars() {
                if character.is_control() {
                    write!(out, "{}", character.escape_default())?;
                } else {
                    write!(out, "{character}")?;
                }
            }
            write!(out, ")")?;
        }
        writeln!(out)?;
    }
    Ok(())
}

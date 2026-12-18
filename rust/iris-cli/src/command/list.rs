use super::{
    diagnostics::{ErrorOutput, Failure},
    operand::Stdin,
    read::{parse_spec, with_input},
};
use clap::Args;
use gecode_iris_core::Data;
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
    let stdin = &arguments.stdin;
    let (source, spec) = parse_spec(&arguments.spec, stdin)?;
    let params = arguments.params.params();
    let mut out = io::stdout().lock();
    for input in &arguments.input {
        let catalog = with_input(&source, input, stdin, |bytes, origin| {
            spec.catalog(bytes, origin, &params)
        })?;
        if arguments.dzn {
            catalog.write_dzn(&mut out)?;
        } else {
            write_catalog(&mut out, &stdin.name(input), &catalog)?;
        }
    }
    Ok(())
}
fn write_catalog(out: &mut impl Write, path: &str, catalog: &Data) -> io::Result<()> {
    let entries = catalog.flat_entries().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "record catalog listing is unavailable",
        )
    })?;
    let count = catalog.int("instances").expect("catalog count");
    writeln!(
        out,
        "{path}: {count} instance{}",
        if count == 1 { "" } else { "s" }
    )?;
    let names = entries.iter().any(|e| e.name() == "name");
    let failed = entries.iter().any(|e| e.name() == "failed");
    if !names && !failed {
        return Ok(());
    }
    for index in 0..count as usize {
        let message = if failed {
            catalog
                .value("failed", &[index])
                .expect("catalog failure")
                .as_str()
                .expect("string")
        } else {
            ""
        };
        if !names && message.is_empty() {
            continue;
        }
        write!(out, "  {}", index + 1)?;
        if names {
            write!(
                out,
                " {}",
                catalog
                    .value("name", &[index])
                    .expect("catalog name")
                    .as_str()
                    .expect("string")
            )?;
        }
        if !message.is_empty() {
            write!(out, " (failed: {message})")?;
        }
        writeln!(out)?;
    }
    Ok(())
}

use super::{
    diagnostics::{ErrorOutput, Failure},
    operand::Stdin,
};
use clap::Args;
use gecode_iris_core::{Params, Spec};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Args)]
#[group(id = "output", multiple = false, args = ["summary", "json", "dzn"])]
pub struct Arguments {
    /// The reader spec; - reads standard input.
    spec: PathBuf,
    /// The input files; - reads standard input.
    #[arg(required = true, num_args = 1..)]
    input: Vec<PathBuf>,
    #[command(flatten)]
    params: Parameters,
    #[command(flatten)]
    stdin: Stdin,
    /// Print names, types, scalar values, and array shapes (the default).
    #[arg(long)]
    summary: bool,
    /// Print plain record JSON.
    #[arg(long)]
    json: bool,
    /// Print MiniZinc data (unavailable in this 1.0 draft).
    #[arg(long)]
    dzn: bool,
    #[command(flatten)]
    errors: ErrorOutput,
}
/// The work budget of one read, which bounds the time a hostile input can take.
const MAX_WORK: u64 = 10_000_000;
pub fn run(arguments: Arguments) -> u8 {
    let operands = std::iter::once(&arguments.spec).chain(&arguments.input);
    if let Err(status) = arguments
        .stdin
        .check_operands("read", operands.map(PathBuf::as_path))
    {
        return status;
    }
    match read(&arguments) {
        Ok(document) => match io::stdout().lock().write_all(&document) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("iris read: {error}");
                1
            }
        },
        Err(failure) => arguments.errors.report(failure),
    }
}
#[derive(Args)]
pub(super) struct Parameters {
    /// Supply an exact string value; repeated keys replace earlier values.
    #[arg(long = "param", value_name = "NAME=VALUE", value_parser = assignment)]
    values: Vec<(String, String)>,
}
fn assignment(text: &str) -> Result<(String, String), String> {
    let (name, value) = text.split_once('=').ok_or("expected NAME=VALUE")?;
    if name.is_empty() {
        return Err("parameter name must not be empty".into());
    }
    Ok((name.into(), value.into()))
}
impl Parameters {
    pub(super) fn params(&self) -> Params {
        let mut params = Params::new();
        for (name, value) in &self.values {
            params.set(name, value);
        }
        params
    }
}
/// The bytes of the reader spec operand `path`, and the spec they hold.
pub(super) fn parse_spec(path: &Path, stdin: &Stdin) -> Result<(Vec<u8>, Spec), Failure> {
    let source = stdin.read(path)?;
    let spec = Spec::parse(&source, &stdin.name(path))
        .map_err(|failure| Failure::with_spec(failure, &source))?;
    Ok((source, spec))
}
/// Applies `operation` to the bytes and name of the input operand `path`, and
/// shows its failure with the excerpt of the reader spec that `spec_source`
/// holds.
pub(super) fn with_input<T>(
    spec_source: &[u8],
    path: &Path,
    stdin: &Stdin,
    operation: impl FnOnce(&[u8], &str) -> Result<T, gecode_iris_core::Failure>,
) -> Result<T, Failure> {
    let bytes = stdin.read(path)?;
    operation(&bytes, &stdin.name(path)).map_err(|failure| Failure::with_spec(failure, spec_source))
}
fn read(arguments: &Arguments) -> Result<Vec<u8>, Failure> {
    let stdin = &arguments.stdin;
    let (source, spec) = parse_spec(&arguments.spec, stdin)?;
    let params = arguments.params.params();
    let format = if arguments.json || arguments.dzn {
        None
    } else {
        spec.format_name().filter(|name| !name.is_empty())
    };
    let options = gecode_iris_core::ReadOptions {
        max_work: Some(MAX_WORK),
        cancellation: None,
    };
    let mut document = vec![];
    for input in &arguments.input {
        let data = with_input(&source, input, stdin, |bytes, origin| {
            spec.read_with_options(bytes, origin, &params, &options)
        })?;
        if arguments.dzn {
            // Rendering continues the read's work budget.
            let dzn = data
                .to_dzn_with_options(&options)
                .map_err(|failure| Failure::with_spec(failure, &source))?;
            document.extend_from_slice(dzn.as_bytes());
        } else if arguments.json {
            let record = data.record().expect("prepared reader returns record data");
            serde_json::to_writer(&mut document, &record.to_json())?;
            document.push(b'\n');
        } else {
            gecode_iris_core::summary::write_summary(
                &mut document,
                &stdin.name(input),
                format.as_deref(),
                &data,
            )?;
        }
    }
    Ok(document)
}

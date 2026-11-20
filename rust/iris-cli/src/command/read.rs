use super::diagnostics::{ErrorOutput, Failure};
use clap::Args;
use gecode_iris_core::{Params, Spec};
use std::{
    io::{self, Write},
    path::PathBuf,
};

#[derive(Args)]
#[group(id = "output", multiple = false, args = ["summary", "json", "dzn"])]
pub struct Arguments {
    spec: PathBuf,
    #[arg(required = true, num_args = 1..)]
    input: Vec<PathBuf>,
    #[command(flatten)]
    params: Parameters,
    /// Print names, types, scalar values, and array shapes (the default).
    #[arg(long)]
    summary: bool,
    /// Print canonical JSON.
    #[arg(long)]
    json: bool,
    /// Print MiniZinc data using the Specification's exact dzn spelling.
    #[arg(long)]
    dzn: bool,
    #[command(flatten)]
    errors: ErrorOutput,
}
pub fn run(arguments: Arguments) -> u8 {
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
fn read(arguments: &Arguments) -> Result<Vec<u8>, Failure> {
    let source = std::fs::read(&arguments.spec)
        .map_err(|e| Failure::other(format!("{}: {e}", arguments.spec.display())))?;
    let in_spec = |failure| Failure::with_spec(failure, &source);
    let spec = Spec::parse(&source, &arguments.spec.to_string_lossy()).map_err(in_spec)?;
    let params = arguments.params.params();
    let format = if arguments.json || arguments.dzn {
        None
    } else {
        spec.format_name().filter(|name| !name.is_empty())
    };
    let mut document = vec![];
    for input in &arguments.input {
        let data = spec.read_path(input, &params).map_err(in_spec)?;
        if arguments.dzn {
            data.write_dzn(&mut document)?;
        } else if arguments.json {
            document.extend(data.to_json()?);
        } else {
            gecode_iris_core::summary::write_summary(
                &mut document,
                &input.to_string_lossy(),
                format.as_deref(),
                &data,
            )?;
        }
    }
    Ok(document)
}

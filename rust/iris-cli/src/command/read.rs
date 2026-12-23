//! `iris read`: read inputs through a reader spec, and the parts of reading
//! that `iris list` shares: parameters, the work limit and the prepared spec.
use super::{
    diagnostics::{ErrorOutput, Failure, SpecTexts, usage_error},
    operand::Sources,
};
use clap::Args;
use gecode_iris_core::{
    Data, HostError, InstanceKey, Instances, Library, Params, ReadOptions, Selector, Spec,
    record::Schema,
};
use std::{
    collections::HashSet,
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
    selection: Selection,
    #[command(flatten)]
    params: Parameters,
    #[command(flatten)]
    sources: Sources,
    #[command(flatten)]
    limits: Limits,
    /// Print names, types, scalar values, and array shapes (the default).
    #[arg(long)]
    summary: bool,
    /// Print plain record JSON, one document per input; with --all, an array
    /// of records.
    #[arg(long)]
    json: bool,
    /// Print MiniZinc data of the instance read.
    #[arg(long, conflicts_with = "all")]
    dzn: bool,
    #[command(flatten)]
    errors: ErrorOutput,
}
pub fn run(arguments: Arguments) -> u8 {
    let operands = std::iter::once(&arguments.spec).chain(&arguments.input);
    if let Err(status) = arguments
        .sources
        .check_operands("read", operands.map(PathBuf::as_path))
    {
        return status;
    }
    let params = match arguments.params.params("read") {
        Ok(params) => params,
        Err(status) => return status,
    };
    match read(&arguments, &params) {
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

/// Which instances of each input a read returns: by default the only one.
#[derive(Args)]
#[group(multiple = false)]
struct Selection {
    /// Read the instance at the zero-based index N of each input.
    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u64).range(..=i64::MAX.unsigned_abs()),
    )]
    index: Option<u64>,
    /// Read the instance whose key is K in each input. K is an int when the
    /// declared key is an int and K spells one, and a string otherwise.
    #[arg(long, value_name = "K", allow_hyphen_values = true)]
    key: Option<String>,
    /// Read every instance of each input.
    #[arg(long)]
    all: bool,
}
impl Selection {
    /// The selector of `--index` or `--key`, with the key typed by the key
    /// that `spec` declares.
    fn selector(&self, spec: &Spec) -> Option<Selector> {
        if let Some(index) = self.index {
            return Some(Selector::Index(index));
        }
        let key = self.key.as_ref()?;
        let int = match spec.key_schema().map(Schema::required) {
            Some(Schema::Int) => key.parse().ok(),
            _ => None,
        };
        Some(Selector::Key(int.map_or_else(
            || InstanceKey::String(key.clone()),
            InstanceKey::Int,
        )))
    }
}

#[derive(Args)]
pub(super) struct Parameters {
    /// Supply an exact string value; each name may be given once.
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
    /// The parameters in the order given. A name given twice is a usage
    /// error of `iris COMMAND`, which prints it and returns its status.
    pub(super) fn params(&self, command: &str) -> Result<Params, u8> {
        let mut names = HashSet::new();
        let mut params = Params::new();
        for (name, value) in &self.values {
            if !names.insert(name) {
                return Err(usage_error(
                    command,
                    format_args!("the parameter '{name}' is given more than once"),
                ));
            }
            params.set(name, value);
        }
        Ok(params)
    }
}

/// The default of `--max-work`, the budget of the language server and the
/// conformance driver.
const DEFAULT_MAX_WORK: u64 = 10_000_000;

/// The finite work limit of `read` and `list`.
#[derive(Args)]
pub(super) struct Limits {
    /// Stop the operation on an input after UNITS units of work, which covers
    /// parameters, every instance, and the catalog or dzn output.
    #[arg(
        long = "max-work",
        value_name = "UNITS",
        default_value_t = DEFAULT_MAX_WORK,
        value_parser = clap::value_parser!(u64).range(1..),
    )]
    max_work: u64,
}

/// A reader spec ready to read inputs, with the texts its failures are shown
/// against and the work limit of each operation.
pub(super) struct LoadedSpec {
    spec: Spec,
    source: Vec<u8>,
    libraries: Vec<Library>,
    options: ReadOptions,
}
impl LoadedSpec {
    /// Reads the libraries and the reader spec operand `path`, and prepares
    /// the spec with the libraries.
    pub(super) fn load(path: &Path, sources: &Sources, limits: &Limits) -> Result<Self, Failure> {
        let libraries = sources.libraries()?;
        let source = sources.read(path)?;
        let origin = sources.name(path);
        let texts = SpecTexts {
            spec: &source,
            libraries: &libraries,
        };
        let spec = Spec::parse_with_libraries(&source, &origin, &libraries).map_err(|failure| {
            match failure {
                // Preparation stops only where the spec nests deeper than
                // this implementation follows; the check locates the stop.
                gecode_iris_core::Failure::Host(HostError::ResourceLimit) => {
                    match crate::check_spec_with_libraries(&source, &origin, &libraries) {
                        Err(crate::CheckFailure::Stop(error)) => Failure::other(error),
                        _ => Failure::of_operation(failure, texts, &origin),
                    }
                }
                failure => Failure::of_operation(failure, texts, &origin),
            }
        })?;
        Ok(Self {
            spec,
            source,
            libraries,
            options: ReadOptions {
                max_work: Some(limits.max_work),
                cancellation: None,
            },
        })
    }
    pub(super) fn spec(&self) -> &Spec {
        &self.spec
    }
    /// Applies `operation` to the bytes and name of the input operand `path`
    /// under the work limit, and shows its failure.
    pub(super) fn with_input<T>(
        &self,
        path: &Path,
        sources: &Sources,
        operation: impl FnOnce(&Spec, &[u8], &str, &ReadOptions) -> Result<T, gecode_iris_core::Failure>,
    ) -> Result<T, Failure> {
        let bytes = sources.read(path)?;
        let name = sources.name(path);
        operation(&self.spec, &bytes, &name, &self.options)
            .map_err(|failure| self.failure(failure, &name))
    }
    /// The failure of an operation on the input named `subject`. A stop at
    /// the work limit is no language error: it prints as text and names the
    /// option that raises the limit.
    fn failure(&self, failure: gecode_iris_core::Failure, subject: &str) -> Failure {
        if let gecode_iris_core::Failure::Host(HostError::ResourceLimit) = failure {
            let units = self.options.max_work.unwrap_or_default();
            let plural = if units == 1 { "" } else { "s" };
            return Failure::other(format!(
                "{subject}: stopped at the work limit of {units} unit{plural} \
                 (raise it with --max-work)"
            ));
        }
        let texts = SpecTexts {
            spec: &self.source,
            libraries: &self.libraries,
        };
        Failure::of_operation(failure, texts, subject)
    }
}

/// How `read` writes each input's result.
#[derive(Clone, Copy)]
enum Output<'a> {
    /// A summary under a header with the input's name and the spec's format.
    Summary {
        format: Option<&'a str>,
    },
    Json,
    Dzn,
}

fn read(arguments: &Arguments, params: &Params) -> Result<Vec<u8>, Failure> {
    let sources = &arguments.sources;
    let loaded = LoadedSpec::load(&arguments.spec, sources, &arguments.limits)?;
    let format = loaded.spec().format_name().filter(|name| !name.is_empty());
    let output = if arguments.json {
        Output::Json
    } else if arguments.dzn {
        Output::Dzn
    } else {
        Output::Summary {
            format: format.as_deref(),
        }
    };
    let selector = arguments.selection.selector(loaded.spec());
    let mut document = vec![];
    for input in &arguments.input {
        let name = sources.name(input);
        if arguments.selection.all {
            let instances = loaded.with_input(input, sources, |spec, bytes, origin, options| {
                spec.read_all_with_options(bytes, origin, params, options)
            })?;
            write_instances(&mut document, &name, output, &instances)?;
            continue;
        }
        let data = loaded.with_input(
            input,
            sources,
            |spec, bytes, origin, options| match &selector {
                Some(selector) => spec.read_instance(bytes, origin, params, selector, options),
                None => spec.read_with_options(bytes, origin, params, options),
            },
        )?;
        match output {
            Output::Summary { format } => {
                gecode_iris_core::summary::write_summary(&mut document, &name, format, &data)?;
            }
            Output::Json => {
                serde_json::to_writer(&mut document, &plain_json(&data))?;
                document.push(b'\n');
            }
            Output::Dzn => {
                // Rendering continues the read's work budget.
                let dzn = data
                    .to_dzn_with_options(&loaded.options)
                    .map_err(|failure| loaded.failure(failure, &name))?;
                document.extend_from_slice(dzn.as_bytes());
            }
        }
    }
    Ok(document)
}

/// Writes every instance of the input named `name`: a JSON array of plain
/// records on one line, or the instance count followed by each instance's
/// summary. An array of records has no dzn form.
fn write_instances(
    out: &mut Vec<u8>,
    name: &str,
    output: Output<'_>,
    instances: &Instances,
) -> Result<(), Failure> {
    match output {
        Output::Json => {
            let records: Vec<_> = instances.iter().map(plain_json).collect();
            serde_json::to_writer(&mut *out, &records)?;
            out.push(b'\n');
        }
        Output::Summary { format } => {
            write!(out, "{name}")?;
            if let Some(format) = format {
                write!(out, " [{format}]")?;
            }
            let count = instances.len();
            writeln!(
                out,
                ": {count} instance{}",
                if count == 1 { "" } else { "s" }
            )?;
            for (index, data) in instances.iter().enumerate() {
                let label = format!("{name} instance {index}");
                gecode_iris_core::summary::write_summary(out, &label, None, data)?;
            }
        }
        Output::Dzn => unreachable!("clap rejects --all with --dzn"),
    }
    Ok(())
}

/// The plain record JSON of one read.
fn plain_json(data: &Data) -> serde_json::Value {
    data.record()
        .expect("a prepared reader returns record data")
        .to_json()
}

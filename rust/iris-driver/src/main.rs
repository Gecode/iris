use gecode_iris_cli::{CheckFailure, check_spec_with_libraries, protocol};
use gecode_iris_core::{
    Error, Failure as ReadFailure, HostError, LanguageVersion, Library, Params, ReadOptions,
    Selector, Spec,
};
use std::{
    ffi::OsString,
    io::{self, Write},
    panic,
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
};

enum Operation {
    Parse,
    Read { input: PathBuf },
    ReadAll { input: PathBuf },
    Catalog { input: PathBuf },
    Dzn { input: PathBuf },
}
struct Request {
    unsupported_version: bool,
    operation: Operation,
    spec: PathBuf,
    /// The host libraries, in registration order.
    libraries: Vec<PathBuf>,
    params: Params,
    selector: Option<Selector>,
}
/// Why the driver gives no outcome.
enum Failure {
    /// A request that breaks the protocol or that the driver declines.
    Misuse(String),
    /// A resource stop or an I/O failure of the host, which the driver
    /// reports in a stop document (spec/1.0/errors.md).
    Stop { kind: StopKind, message: String },
    /// A failure to write the answer itself.
    Output(String),
}
enum StopKind {
    Resource,
    Io,
}
impl Failure {
    fn file(path: &Path, error: &io::Error) -> Self {
        Self::Stop {
            kind: StopKind::Io,
            message: format!("{}: {error}", path.display()),
        }
    }
    fn host(error: &HostError) -> Self {
        Self::Stop {
            kind: match error {
                HostError::Io(_) | HostError::File { .. } => StopKind::Io,
                _ => StopKind::Resource,
            },
            message: error.to_string(),
        }
    }
    fn output(error: impl std::fmt::Display) -> Self {
        Self::Output(error.to_string())
    }
}
fn parse_request() -> Result<Request, String> {
    let mut args = std::env::args_os().skip(1);
    let operation = args
        .next()
        .ok_or("expected parse, read, read_all, catalog, or dzn")?;
    if !["parse", "read", "read_all", "catalog", "dzn"].contains(&operation.to_str().unwrap_or(""))
    {
        return Err("only parse, read, read_all, catalog, and dzn operations are supported".into());
    }
    let spec = required_path(&mut args, "a reader-spec path")?;
    let operation = if operation == "read" {
        Operation::Read {
            input: required_path(&mut args, "an input path")?,
        }
    } else if operation == "read_all" {
        Operation::ReadAll {
            input: required_path(&mut args, "an input path")?,
        }
    } else if operation == "catalog" {
        Operation::Catalog {
            input: required_path(&mut args, "an input path")?,
        }
    } else if operation == "dzn" {
        Operation::Dzn {
            input: required_path(&mut args, "an input path")?,
        }
    } else {
        Operation::Parse
    };
    let mut version_seen = false;
    let mut unsupported_version = false;
    let mut params_seen = false;
    let mut format_seen = false;
    let mut selector_seen = false;
    let mut params = Params::new();
    let mut libraries = Vec::new();
    let mut selector = None;
    let selects = matches!(operation, Operation::Read { .. } | Operation::Dzn { .. });
    while let Some(option) = args.next() {
        let option = option.to_str().ok_or("options must be Unicode")?;
        if option == "--library" {
            libraries.push(PathBuf::from(
                args.next().ok_or("missing value for --library")?,
            ));
            continue;
        }
        let seen = match option {
            "--version" => &mut version_seen,
            "--params" => &mut params_seen,
            "--format" if matches!(operation, Operation::Catalog { .. }) => &mut format_seen,
            "--selector" if selects => &mut selector_seen,
            _ => return Err(format!("unexpected argument {option}")),
        };
        if *seen {
            return Err(format!("duplicate option {option}"));
        }
        *seen = true;
        let value: OsString = args
            .next()
            .ok_or_else(|| format!("missing value for {option}"))?;
        let value = value.to_str().ok_or("option values must be Unicode")?;
        match option {
            "--format" => match value {
                "json" => {}
                "dzn" => {
                    return Err(
                        "catalog data has no dzn form in Iris 1.0 (spec/1.0/data.md)".into(),
                    );
                }
                _ => return Err("expected catalog format json".into()),
            },
            "--version" => {
                unsupported_version = value.parse::<LanguageVersion>().is_err();
            }
            "--params" => {
                if matches!(operation, Operation::Parse) {
                    protocol::validate_parse_params(value)
                        .map_err(|e| format!("invalid parse params: {e}"))?;
                } else {
                    params = protocol::parse_params(value)
                        .map_err(|e| format!("invalid params: {e}"))?;
                }
            }
            "--selector" => {
                selector = Some(
                    protocol::parse_selector(value)
                        .map_err(|e| format!("invalid selector: {e}"))?,
                );
            }
            _ => {}
        }
    }
    Ok(Request {
        unsupported_version,
        operation,
        spec,
        libraries,
        params,
        selector,
    })
}
fn required_path(
    args: &mut impl Iterator<Item = OsString>,
    description: &str,
) -> Result<PathBuf, String> {
    args.next()
        .filter(|p| !p.to_string_lossy().starts_with("--"))
        .map(PathBuf::from)
        .ok_or_else(|| format!("operation requires {description}"))
}
/// The libraries of `request`, parsed in order, or the first failure.
fn libraries(request: &Request) -> Result<Result<Vec<Library>, Error>, Failure> {
    let mut libraries = Vec::new();
    for path in &request.libraries {
        let bytes = std::fs::read(path).map_err(|error| Failure::file(path, &error))?;
        match Library::parse(&bytes, &path.to_string_lossy()) {
            Ok(library) => libraries.push(library),
            Err(error) => return Ok(Err(error.into())),
        }
    }
    Ok(Ok(libraries))
}
fn read_document(
    request: &Request,
    bytes: &[u8],
    libraries: &[Library],
) -> Result<(u8, Vec<u8>), Failure> {
    let input = match &request.operation {
        Operation::Read { input }
        | Operation::ReadAll { input }
        | Operation::Catalog { input }
        | Operation::Dzn { input } => input,
        Operation::Parse => unreachable!("read dispatch"),
    };
    let options = ReadOptions::default().max_work(10_000_000);
    let origin = request.spec.to_string_lossy();
    let document = Spec::parse_with_libraries(bytes, &origin, libraries).and_then(|spec| {
        let bytes = std::fs::read(input).map_err(|error| HostError::File {
            path: input.clone(),
            error,
        })?;
        let origin = input.to_string_lossy();
        let params = &request.params;
        Ok(match (&request.operation, &request.selector) {
            (Operation::Catalog { .. }, _) => spec
                .catalog_with_options(&bytes, &origin, params, &options)?
                .to_json(),
            (Operation::ReadAll { .. }, _) => spec
                .read_all_with_options(&bytes, &origin, params, &options)?
                .to_json(),
            (operation, selector) => {
                let data = match selector {
                    Some(selector) => {
                        spec.read_instance(&bytes, &origin, params, selector, &options)?
                    }
                    None => spec.read_with_options(&bytes, &origin, params, &options)?,
                };
                if matches!(operation, Operation::Dzn { .. }) {
                    Ok(data.to_dzn_with_options(&options)?.into_bytes())
                } else {
                    data.to_json()
                }
            }
        })
    });
    match document {
        Ok(json) => Ok((0, json.map_err(Failure::output)?)),
        Err(ReadFailure::Language(error)) => Ok((1, error.to_json().map_err(Failure::output)?)),
        Err(ReadFailure::Host(error)) => Err(Failure::host(&error)),
        Err(error) => Err(Failure::Output(error.to_string())),
    }
}
fn run() -> Result<u8, Failure> {
    let request = parse_request().map_err(Failure::Misuse)?;
    if request.unsupported_version {
        io::stdout().lock().write_all(b"{\"iris\":\"1.0\",\"code\":\"E-CALL-VERSION\",\"class\":\"caller\",\"message\":\"unsupported language version\",\"spec_span\":null,\"input_span\":null,\"path\":null,\"instance\":null,\"context\":[]}\n").map_err(Failure::output)?;
        return Ok(1);
    }
    let bytes =
        std::fs::read(&request.spec).map_err(|error| Failure::file(&request.spec, &error))?;
    let libraries = match libraries(&request)? {
        Ok(libraries) => libraries,
        Err(error) => {
            let document = error.to_json().map_err(Failure::output)?;
            return write_document(1, &document);
        }
    };
    let (status, document) = match request.operation {
        Operation::Parse => {
            match check_spec_with_libraries(&bytes, &request.spec.to_string_lossy(), &libraries) {
                Ok(_) => (0, protocol::parse_success()),
                Err(CheckFailure::Language(error)) => {
                    (1, protocol::error_json(&error).map_err(Failure::output)?)
                }
                Err(error) => {
                    return Err(Failure::Stop {
                        kind: StopKind::Resource,
                        message: error.to_string(),
                    });
                }
            }
        }
        Operation::Read { .. }
        | Operation::ReadAll { .. }
        | Operation::Catalog { .. }
        | Operation::Dzn { .. } => read_document(&request, &bytes, &libraries)?,
    };
    write_document(status, &document)
}
fn write_document(status: u8, document: &[u8]) -> Result<u8, Failure> {
    io::stdout()
        .lock()
        .write_all(document)
        .map_err(Failure::output)?;
    Ok(status)
}
/// The document of a stop, which is neither a success nor a language error.
fn write_stop(kind: &StopKind, message: &str) -> io::Result<()> {
    let kind = match kind {
        StopKind::Resource => "resource",
        StopKind::Io => "io",
    };
    let document = serde_json::json!({
        "iris": "1.0",
        "stop": {"kind": kind, "message": message},
    });
    writeln!(io::stdout().lock(), "{document}")
}
/// The stack of the thread that runs an operation, which holds the deepest
/// reader spec that the reader accepts: a debug build does not fit the 1 MiB
/// that the main thread has on Windows.
const STACK_BYTES: usize = 8 << 20;

/// The result of `run` on a thread with a stack of [`STACK_BYTES`].
fn run_on_large_stack() -> Result<u8, Failure> {
    let builder = thread::Builder::new().stack_size(STACK_BYTES);
    let thread = builder.spawn(run).map_err(|error| Failure::Stop {
        kind: StopKind::Resource,
        message: format!("cannot start a thread: {error}"),
    })?;
    thread
        .join()
        .unwrap_or_else(|payload| panic::resume_unwind(payload))
}
fn main() -> ExitCode {
    let (status, message) = match run_on_large_stack() {
        Ok(status) => return ExitCode::from(status),
        Err(Failure::Misuse(message)) => (2, message),
        Err(Failure::Output(message)) => (3, message),
        Err(Failure::Stop { kind, message }) => {
            if let Err(error) = write_stop(&kind, &message) {
                print_diagnostic(&error.to_string());
            }
            (3, message)
        }
    };
    print_diagnostic(&message);
    ExitCode::from(status)
}
/// Prints `message` on standard error. A diagnostic that cannot be written
/// is lost; the exit status still tells the outcome.
fn print_diagnostic(message: &str) {
    let _ = writeln!(io::stderr().lock(), "iris-driver: {message}");
}

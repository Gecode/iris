use gecode_iris_cli::{CheckFailure, check_spec, protocol};
use gecode_iris_core::{Failure, HostError, LanguageVersion, Params, ReadOptions, Selector, Spec};
use std::{
    ffi::OsString,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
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
    params: Params,
    selector: Option<Selector>,
    dzn: bool,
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
    let mut selector = None;
    let selects = matches!(operation, Operation::Read { .. } | Operation::Dzn { .. });
    let mut dzn = matches!(operation, Operation::Dzn { .. });
    while let Some(option) = args.next() {
        let option = option.to_str().ok_or("options must be Unicode")?;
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
            "--format" => {
                dzn = match value {
                    "json" => false,
                    "dzn" => true,
                    _ => return Err("expected catalog format json or dzn".into()),
                };
            }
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
        params,
        selector,
        dzn,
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
fn read_document(request: &Request, bytes: &[u8]) -> Result<(u8, Vec<u8>), (u8, String)> {
    if matches!(request.operation, Operation::Dzn { .. }) || request.dzn {
        return Err((2, "dzn export is not implemented yet (v1-027)".into()));
    }
    let input = match &request.operation {
        Operation::Read { input }
        | Operation::ReadAll { input }
        | Operation::Catalog { input }
        | Operation::Dzn { input } => input,
        Operation::Parse => unreachable!("read dispatch"),
    };
    let options = ReadOptions {
        max_work: Some(10_000_000),
        cancellation: None,
    };
    let document = Spec::parse(bytes, &request.spec.to_string_lossy()).and_then(|spec| {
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
            (_, Some(selector)) => spec
                .read_instance(&bytes, &origin, params, selector, &options)?
                .to_json(),
            (_, None) => spec
                .read_with_options(&bytes, &origin, params, &options)?
                .to_json(),
        })
    });
    match document {
        Ok(json) => Ok((0, json.map_err(|e| (3, e.to_string()))?)),
        Err(Failure::Language(error)) => Ok((1, error.to_json().map_err(|e| (3, e.to_string()))?)),
        Err(Failure::Host(error)) => Err((3, error.to_string())),
        Err(Failure::Unsupported(error)) => Err((2, error.to_string())),
        Err(error) => Err((3, error.to_string())),
    }
}
fn run() -> Result<u8, (u8, String)> {
    let request = parse_request().map_err(|e| (2, e))?;
    if request.unsupported_version {
        io::stdout().lock().write_all(b"{\"iris\":\"1.0\",\"code\":\"E-CALL-VERSION\",\"class\":\"caller\",\"message\":\"unsupported language version\",\"spec_span\":null,\"input_span\":null,\"path\":null,\"instance\":null,\"context\":[]}\n").map_err(|e| (3, e.to_string()))?;
        return Ok(1);
    }
    let bytes = std::fs::read(&request.spec)
        .map_err(|e| (3, format!("{}: {e}", request.spec.display())))?;
    let (status, document) = match request.operation {
        Operation::Parse => match check_spec(&bytes, &request.spec.to_string_lossy()) {
            Ok(_) => (0, protocol::parse_success()),
            Err(CheckFailure::Language(error)) => (
                1,
                protocol::error_json(&error).map_err(|e| (3, e.to_string()))?,
            ),
            Err(error) => return Err((3, error.to_string())),
        },
        Operation::Read { .. }
        | Operation::ReadAll { .. }
        | Operation::Catalog { .. }
        | Operation::Dzn { .. } => read_document(&request, &bytes)?,
    };
    io::stdout()
        .lock()
        .write_all(&document)
        .map_err(|e| (3, e.to_string()))?;
    Ok(status)
}
fn main() -> ExitCode {
    match run() {
        Ok(status) => ExitCode::from(status),
        Err((status, message)) => {
            eprintln!("iris-driver: {message}");
            ExitCode::from(status)
        }
    }
}

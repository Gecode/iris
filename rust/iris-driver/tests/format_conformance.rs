//! Formatting keeps a reader spec's meaning (PLAN.md §8.12). For every draft
//! case and format library case whose spec formats, the formatted spec at each tested width is
//! idempotent and gives the case the same outcome: the same data, instances,
//! catalog or dzn, or an error with the same code, path and input span. Spec spans
//! move, so they are not compared, in a catalog's rejections either. The corpus grows by itself: a case joins it when the Rust reader
//! passes it. Every case outside `conformance/gaps/rust.json` must be compared,
//! unless the formatter refuses its syntax errors and it expects a source
//! error. Once that manifest is empty, every case is compared or refused.
use gecode_iris_cli::{CheckFailure, check_spec_with_libraries, protocol};
use gecode_iris_conformance::{
    case::{self, Case, Operation},
    gaps,
};
use gecode_iris_core::{Failure, InstanceKey, Library, Params, ReadOptions, Selector, Spec};
use gecode_iris_syntax::{FormatError, FormatOptions, LanguageVersion, format};
use std::{ops::Range, path::PathBuf};

const WIDTHS: [usize; 3] = [40, 80, 100];

/// What a case observes of its spec, independent of where the spec's text is.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// A parse accepted the spec.
    Checked,
    /// A read, a read of every instance or a catalog produced this document.
    Read(serde_json::Value),
    /// A dzn export produced this text.
    Dzn(String),
    Rejected {
        code: String,
        path: serde_json::Value,
        input_bytes: Option<Range<usize>>,
    },
    /// The reader or this test cannot run the request yet.
    Unsupported(String),
}

#[test]
fn formatting_preserves_every_case_outcome_at_every_width() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let manifest = gaps::Manifest::load(&repo.join("conformance/gaps/rust.json")).unwrap();
    let roots = [repo.join("conformance/cases/1.0"), repo.join("formats")];
    let paths = case::discover_for_version(&roots, "1.0", None).unwrap();
    let mut compared = 0;
    let mut refused = 0;
    let mut uncovered = Vec::new();
    for path in &paths {
        let case = Case::load(path, "1.0").unwrap();
        let name = path
            .canonicalize()
            .unwrap()
            .strip_prefix(&repo)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let supported = !manifest.cases.contains_key(&name);
        let source = std::fs::read(&case.spec).unwrap();
        let formatted: Vec<_> = WIDTHS
            .iter()
            .map(|&width| format_spec(&source, width))
            .collect();
        if let Err(error) = &formatted[0] {
            assert!(
                matches!(error, FormatError::Syntax(_) | FormatError::Source(_)),
                "{name}: {error}"
            );
            // The formatter refuses only text that no operation accepts, so
            // the case must expect a source error.
            let code = case.expected.error_code().unwrap_or("");
            if supported && !(code.starts_with("E-SOURCE-") || code == "E-SPEC-UTF8") {
                uncovered.push(format!(
                    "{name}: refused a spec whose case expects {:?}",
                    case.expected.error_code()
                ));
            }
            refused += 1;
            continue;
        }
        let before = outcome(&case, &source);
        if let Outcome::Unsupported(reason) = &before {
            if supported {
                uncovered.push(format!("{name}: {reason}"));
            }
            continue;
        }
        for (width, output) in WIDTHS.iter().zip(formatted) {
            let output = output.unwrap();
            assert_eq!(
                format_spec(output.as_bytes(), *width).unwrap(),
                output,
                "{name} is not idempotent at width {width}"
            );
            assert_eq!(
                outcome(&case, output.as_bytes()),
                before,
                "{name} at width {width}:\n{output}"
            );
        }
        compared += 1;
    }
    let unsupported = paths.len() - compared - refused;
    println!(
        "format conformance: cases={}, compared={compared}, refused for syntax errors={refused}, \
         unsupported={unsupported}, width checks={}",
        paths.len(),
        compared * WIDTHS.len()
    );
    assert!(
        uncovered.is_empty(),
        "supported cases this test cannot compare:\n{}",
        uncovered.join("\n")
    );
    // With no development gap left, every case is compared or refused.
    if manifest.cases.is_empty() {
        assert_eq!(unsupported, 0, "cases neither compared nor refused");
    }
}

fn format_spec(source: &[u8], line_width: usize) -> Result<String, FormatError> {
    format(
        source,
        "reader",
        LanguageVersion::SUPPORTED,
        FormatOptions { line_width },
    )
}

fn outcome(case: &Case, spec: &[u8]) -> Outcome {
    let mut libraries = Vec::new();
    for path in &case.libraries {
        let declaration = std::fs::read(path).unwrap();
        match Library::parse(&declaration, &path.to_string_lossy()) {
            Ok(library) => libraries.push(library),
            Err(error) => {
                return Outcome::Rejected {
                    code: error.code.as_str().into(),
                    path: serde_json::Value::Null,
                    input_bytes: None,
                };
            }
        }
    }
    match case.operation {
        Operation::Parse => match check_spec_with_libraries(spec, "reader", &libraries) {
            Ok(_) => Outcome::Checked,
            Err(CheckFailure::Language(error)) => Outcome::Rejected {
                code: error.code.as_str().into(),
                path: serde_json::Value::Null,
                input_bytes: None,
            },
            Err(error) => Outcome::Unsupported(error.to_string()),
        },
        Operation::Read | Operation::ReadAll | Operation::Catalog | Operation::Dzn => {
            read(case, spec, &libraries)
        }
    }
}

fn read(case: &Case, spec: &[u8], libraries: &[Library]) -> Outcome {
    let params = case.params.as_deref().map_or_else(Params::new, |text| {
        protocol::parse_params(text).expect("case params are valid")
    });
    let input = std::fs::read(case.input.as_ref().expect("a read case has input")).unwrap();
    let selector = case.selector.as_ref().map(|selector| match selector {
        case::Selector::Index(index) => {
            Selector::Index(u64::try_from(*index).expect("case indices are nonnegative"))
        }
        case::Selector::KeyInt(key) => Selector::Key(InstanceKey::Int(*key)),
        case::Selector::KeyString(key) => Selector::Key(InstanceKey::String(key.clone())),
    });
    let options = ReadOptions::default();
    let document = Spec::parse_with_libraries(spec, "reader", libraries).and_then(|spec| {
        let data = match (&case.operation, &selector) {
            (Operation::ReadAll, _) => {
                return Ok(Outcome::Read(json(
                    spec.read_all(&input, "input", &params)?.to_json(),
                )));
            }
            (Operation::Catalog, _) => {
                return Ok(Outcome::Read(json(catalog_without_spec_spans(
                    &spec, &input, &params,
                )?)));
            }
            (_, Some(selector)) => {
                spec.read_instance(&input, "input", &params, selector, &options)?
            }
            (_, None) => spec.read(&input, "input", &params)?,
        };
        Ok(match case.operation {
            Operation::Dzn => Outcome::Dzn(data.to_dzn()?),
            _ => Outcome::Read(json(data.to_json())),
        })
    });
    match document {
        Ok(outcome) => outcome,
        Err(Failure::Language(error)) => {
            let json: serde_json::Value =
                serde_json::from_slice(&error.to_json().unwrap()).unwrap();
            Outcome::Rejected {
                code: error.code.as_str().into(),
                path: json["path"].clone(),
                input_bytes: error.input_span().map(|span| span.bytes.clone()),
            }
        }
        Err(failure) => Outcome::Unsupported(format!("{failure:?}")),
    }
}

/// The catalog document with the spec span of each rejection removed, since
/// formatting moves spec spans.
fn catalog_without_spec_spans(
    spec: &Spec,
    input: &[u8],
    params: &Params,
) -> Result<Result<Vec<u8>, serde_json::Error>, Failure> {
    let mut document: serde_json::Value =
        serde_json::from_slice(&spec.catalog(input, "input", params)?.to_json().unwrap()).unwrap();
    for entry in document["catalog"].as_array_mut().unwrap() {
        if let Some(rejection) = entry["rejection"].as_object_mut() {
            rejection.remove("spec_span");
        }
    }
    Ok(serde_json::to_vec(&document))
}

fn json(document: Result<Vec<u8>, serde_json::Error>) -> serde_json::Value {
    serde_json::from_slice(&document.unwrap()).unwrap()
}

//! Formatting keeps a reader spec's meaning (PLAN.md §8.12). For every draft
//! case whose spec formats, the formatted spec at each tested width is
//! idempotent and gives the case the same outcome: the same data, or an error
//! with the same code, path and input span. Spec spans move, so they are not
//! compared. The corpus grows by itself: a case joins it when the Rust reader
//! passes it. Every case outside `conformance/gaps/rust.json` must be compared,
//! unless it expects an error and the formatter refuses its syntax errors.
use gecode_iris_cli::{CheckFailure, check_spec, protocol};
use gecode_iris_conformance::{
    canonical,
    case::{self, Case, Operation},
    gaps,
};
use gecode_iris_core::{Failure, Params, Spec};
use gecode_iris_syntax::{FormatError, FormatOptions, LanguageVersion, format};
use std::{ops::Range, path::PathBuf};

const WIDTHS: [usize; 3] = [40, 80, 100];

/// What a case observes of its spec, independent of where the spec's text is.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// A parse accepted the spec.
    Checked,
    /// A read produced this data.
    Read(serde_json::Value),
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
    let paths =
        case::discover_for_version(&[repo.join("conformance/cases/1.0")], "1.0", None).unwrap();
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
            if supported
                && !matches!(
                    case.expected,
                    canonical::Outcome::DraftError(_) | canonical::Outcome::Error(_)
                )
            {
                uncovered.push(format!("{name}: refused a spec that reads"));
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
    println!(
        "format conformance: cases={}, compared={compared}, refused for syntax errors={refused}, \
         unsupported={}, width checks={}",
        paths.len(),
        paths.len() - compared - refused,
        compared * WIDTHS.len()
    );
    assert!(
        uncovered.is_empty(),
        "supported cases this test cannot compare:\n{}",
        uncovered.join("\n")
    );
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
    if !case.libraries.is_empty() || case.selector.is_some() {
        return Outcome::Unsupported("libraries and selectors".into());
    }
    match case.operation {
        Operation::Parse => match check_spec(spec, "reader") {
            Ok(_) => Outcome::Checked,
            Err(CheckFailure::Language(error)) => Outcome::Rejected {
                code: error.code.as_str().into(),
                path: serde_json::Value::Null,
                input_bytes: None,
            },
            Err(error) => Outcome::Unsupported(error.to_string()),
        },
        Operation::Read => read(case, spec),
        other => Outcome::Unsupported(format!("operation {}", other.as_str())),
    }
}

fn read(case: &Case, spec: &[u8]) -> Outcome {
    let params = case.params.as_deref().map_or_else(Params::new, |text| {
        protocol::parse_params(text).expect("case params are valid")
    });
    let input = std::fs::read(case.input.as_ref().expect("a read case has input")).unwrap();
    match Spec::parse(spec, "reader").and_then(|spec| spec.read(&input, "input", &params)) {
        Ok(data) => Outcome::Read(serde_json::from_slice(&data.to_json().unwrap()).unwrap()),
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

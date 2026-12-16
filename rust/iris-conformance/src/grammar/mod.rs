//! Independent recognition of case reader specs using their version's formal grammar.
mod ebnf;
mod recognize;
mod source;

use std::fmt::Write;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::canonical::Outcome;
use crate::case::{self, Case};
use ebnf::Grammar;
pub(crate) use recognize::TreeEvent;
use recognize::{Failure, Recognizer};
pub(crate) use source::{Token, TokenKind};

// A copy of spec/0.1/grammar.ebnf; tests/embedded.rs keeps it in step.
const GRAMMAR: &str = include_str!("../../embedded/0.1/grammar.ebnf");

#[derive(Debug, Default)]
pub struct GrammarReport {
    pub total: usize,
    pub valid: usize,
    pub invalid: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub failures: Vec<String>,
}

impl GrammarReport {
    pub fn exit_code(&self) -> u8 {
        u8::from(!self.failures.is_empty())
    }

    pub fn render(&self) -> String {
        let mut output = String::new();
        for failure in &self.failures {
            writeln!(output, "FAIL {failure}").unwrap();
        }
        writeln!(
            output,
            "Grammar summary: total={} valid={} invalid={} accepted={} rejected={} fail={}",
            self.total,
            self.valid,
            self.invalid,
            self.accepted,
            self.rejected,
            self.failures.len()
        )
        .unwrap();
        output
    }
}

/// Check case roots without invoking an implementation or a driver. Empty roots
/// select the build-time checkout's conformance cases and format cases.
pub fn check_grammar(roots: &[PathBuf]) -> Result<GrammarReport, String> {
    check_grammar_for_version(roots, "0.1", None)
}

/// Select a suite by language version. Iris 0.1 uses the embedded EBNF unless
/// `specification` supplies a directory with grammar.ebnf. Iris 1.0 uses
/// grammar.lark from that directory, or spec/VERSION in the build-time checkout.
pub fn check_grammar_for_version(
    roots: &[PathBuf],
    version: &str,
    specification: Option<&Path>,
) -> Result<GrammarReport, String> {
    case::validate_version(version)?;
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let defaults;
    let roots = if roots.is_empty() {
        defaults = if version == "0.1" {
            vec![
                repository.join("conformance/cases/0.1"),
                repository.join("formats"),
            ]
        } else {
            vec![repository.join("conformance/cases").join(version)]
        };
        &defaults
    } else {
        roots
    };
    let cases = case::discover_for_version(roots, version, None)?
        .iter()
        .map(|path| Case::load(path, version))
        .collect::<Result<Vec<_>, _>>()?;
    let results = if version == "0.1" {
        recognize_ebnf(&cases, specification)?
    } else {
        let default = repository.join("spec").join(version);
        recognize_lark(&cases, specification.unwrap_or(&default))?
    };
    let mut report = GrammarReport::default();
    for (case, rejection) in cases.into_iter().zip(results) {
        let should_accept = expects_acceptance(&case.expected, version);
        let accepted = rejection.is_none();
        report.total += 1;
        if should_accept {
            report.valid += 1;
        } else {
            report.invalid += 1;
        }
        if accepted {
            report.accepted += 1;
        } else {
            report.rejected += 1;
        }
        if accepted != should_accept {
            let code = case.expected.error_code().unwrap_or("success");
            let details = match rejection {
                Some(rejection) => {
                    format!("expected acceptance ({code}); {rejection}")
                }
                None => format!(
                    "expected rejection ({code}); reader spec was accepted despite its grammar-negative expected code"
                ),
            };
            report
                .failures
                .push(format!("{}: {details}", case.display_path));
        }
    }
    Ok(report)
}

fn recognize_ebnf(
    cases: &[Case],
    specification: Option<&Path>,
) -> Result<Vec<Option<String>>, String> {
    let source = match specification {
        Some(directory) => {
            let path = directory.join("grammar.ebnf");
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?
        }
        None => GRAMMAR.into(),
    };
    let grammar = Grammar::parse(&source)?;
    cases
        .iter()
        .map(|case| {
            let bytes = fs::read(&case.spec)
                .map_err(|error| format!("{}: {error}", case.spec.display()))?;
            match Recognizer::recognize(&grammar, &bytes) {
                Ok(()) => Ok(None),
                Err(Failure::Rejected(rejection)) => Ok(Some(rejection.to_string())),
                Err(Failure::Configuration(message)) => Err(message),
                Err(Failure::Mismatch) => {
                    unreachable!("recognition reports mismatches as rejections")
                }
            }
        })
        .collect()
}

fn recognize_lark(cases: &[Case], specification: &Path) -> Result<Vec<Option<String>>, String> {
    let grammar = specification.join("grammar.lark");
    if !grammar.is_file() {
        return Err(format!("{}: grammar file not found", grammar.display()));
    }
    #[derive(serde::Serialize)]
    struct Source<'a> {
        spec: &'a Path,
        libraries: &'a [PathBuf],
        library_syntax_error: bool,
    }
    let sources: Vec<_> = cases
        .iter()
        .map(|case| Source {
            spec: &case.spec,
            libraries: &case.libraries,
            library_syntax_error: case.expected.error_code() == Some("E-LIBRARY-SYNTAX"),
        })
        .collect();
    let request = serde_json::to_vec(&sources).map_err(|error| error.to_string())?;
    let mut child = Command::new("uv")
        .args([
            "run",
            "--with",
            "lark==1.3.1",
            "python",
            "-c",
            include_str!("lark_check.py"),
        ])
        .arg(&grammar)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("draft grammar check requires uv: {error}"))?;
    let written = child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(&request);
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "{}: Lark check failed: {}",
            grammar.display(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    written.map_err(|error| error.to_string())?;
    let results: Vec<Option<String>> = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("invalid Lark check output: {error}"))?;
    if results.len() != cases.len() {
        return Err("Lark check returned the wrong number of results".into());
    }
    Ok(results)
}

/// The concrete syntax of `bytes`, from the recognizer `check_grammar` uses, or
/// why the embedded grammar rejects them.
pub(crate) fn syntax_tree(bytes: &[u8]) -> Result<Vec<TreeEvent<'static>>, String> {
    static EMBEDDED: OnceLock<Result<Grammar, String>> = OnceLock::new();
    let grammar = EMBEDDED
        .get_or_init(|| Grammar::parse(GRAMMAR))
        .as_ref()
        .map_err(Clone::clone)?;
    Recognizer::tree(grammar, bytes).map_err(|failure| match failure {
        Failure::Rejected(rejection) => rejection.to_string(),
        Failure::Configuration(message) => message,
        Failure::Mismatch => unreachable!("recognition reports a mismatch as a rejection"),
    })
}

#[cfg(test)]
pub(crate) fn embedded_rule_names() -> Vec<String> {
    Grammar::parse(GRAMMAR)
        .expect("the embedded grammar parses")
        .rule_names()
        .map(String::from)
        .collect()
}

fn expects_acceptance(outcome: &Outcome, version: &str) -> bool {
    if version == "1.0" {
        return !matches!(
            outcome.error_code(),
            Some("E-SPEC-UTF8" | "E-SOURCE-CHARACTER" | "E-SOURCE-STRING" | "E-SOURCE-SYNTAX")
        );
    }
    // Error ownership: Specification errors.md §§11.4/11.6 and appendix A.5.
    // New registry codes must be assessed here; E-SPEC- also covers semantics.
    !matches!(outcome, Outcome::Error(error) if matches!(error.code.as_str(),
        "E-SPEC-UTF8" | "E-SPEC-CHARACTER" | "E-SPEC-STRING" | "E-SPEC-NUMBER" |
        "E-SPEC-SYNTAX" | "E-SPEC-PLACEMENT" | "E-SPEC-PATTERN" |
        "E-SPEC-UNKNOWN-TYPE" | "E-SPEC-NESTING"))
}

#[cfg(test)]
mod tests;

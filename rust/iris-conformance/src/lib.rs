//! A standalone conformance runner; it has no implementation-crate dependency.
//!
//! This is an implementation crate of the Iris tools, published for them.
//! It is outside the API contract of `gecode-iris`, which callers use:
//! its items can change in any release.
pub mod canonical;
pub mod case;
mod check_messages;
pub mod compare;
pub mod conversion;
pub mod counts;
pub mod differential;
pub mod driver;
pub mod examples;
pub mod gaps;
pub mod grammar;
pub mod ledger;
mod process;
pub mod report;

use std::num::NonZero;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use canonical::{Outcome, OutcomeKind};
use case::{Case, KnownFailureOutcome};
use counts::CountedCase;
pub use counts::Counts;
use driver::{DriverCommand, DriverOutput};
pub use report::{CaseResult, CaseStatus, DriverFailureKind, RunReport};

#[derive(Debug)]
pub struct RunOptions {
    pub driver: String,
    pub driver_id: Option<String>,
    pub roots: Vec<PathBuf>,
    pub filter: Option<String>,
    /// Literal path substrings of selected cases to report as skipped instead of running.
    pub skip: Vec<String>,
    pub version: String,
    pub timeout: Duration,
}

#[derive(Debug)]
pub struct RunError(pub String);

impl std::fmt::Display for RunError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}
impl std::error::Error for RunError {}

/// A run's report and its counts by operation and area.
#[derive(Debug)]
pub struct CountedRun {
    pub report: RunReport,
    pub counts: Counts,
}

pub fn run(options: &RunOptions) -> Result<RunReport, RunError> {
    run_with_counts(options).map(|run| run.report)
}

pub fn run_with_counts(options: &RunOptions) -> Result<CountedRun, RunError> {
    validate_options(options).map_err(RunError)?;
    let command = DriverCommand::parse(&options.driver).map_err(RunError)?;
    let (paths, suite_version) =
        case::discover_suite(&options.roots, &options.version, options.filter.as_deref())
            .map_err(RunError)?;
    // The counts name each case by its path below its root.
    let roots: Vec<PathBuf> = options
        .roots
        .iter()
        .map(|root| {
            root.canonicalize()
                .map_err(|error| RunError(format!("{}: {error}", root.display())))
        })
        .collect::<Result<_, _>>()?;
    let cases: Vec<Case> = paths
        .iter()
        .map(|path| Case::load(path, &options.version))
        .collect::<Result<_, _>>()
        .map_err(RunError)?;
    let skips = skip_flags(&cases, &options.skip).map_err(RunError)?;
    let mut report = RunReport::default();
    let mut counted = Vec::new();
    let results = run_cases(&command, &cases, &skips, options);
    for (case, result) in cases.iter().zip(results) {
        let status = result.as_ref().map(|result| result.status);
        match result {
            Some(result) => report.cases.push(result),
            None => report.skipped.push(case.display_path.clone()),
        }
        counted.push(CountedCase {
            path: case.path.clone(),
            operation: case.operation,
            status,
        });
    }
    let counts = Counts::new(
        &options.version,
        &suite_version,
        options.driver_id.as_deref(),
        &roots,
        &counted,
    );
    Ok(CountedRun { report, counts })
}

/// Whether each case's path contains one of the `--skip` patterns. A pattern
/// that matches no case is an error, so that stale skips are removed.
fn skip_flags(cases: &[Case], patterns: &[String]) -> Result<Vec<bool>, String> {
    let matches = |case: &Case, pattern: &String| case.display_path.contains(pattern.as_str());
    if let Some(unused) = patterns
        .iter()
        .find(|pattern| !cases.iter().any(|case| matches(case, pattern)))
    {
        return Err(format!("skip pattern {unused:?} matches no selected case"));
    }
    Ok(cases
        .iter()
        .map(|case| patterns.iter().any(|pattern| matches(case, pattern)))
        .collect())
}

/// Run the cases that are not skipped, as many at once as the machine has
/// processors, and return their results in the order of `cases`. Each case has
/// a driver process of its own.
fn run_cases(
    command: &DriverCommand,
    cases: &[Case],
    skips: &[bool],
    options: &RunOptions,
) -> Vec<Option<CaseResult>> {
    let processors = thread::available_parallelism().map_or(1, NonZero::get);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut results = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(case) = cases.get(index) else {
                return results;
            };
            if !skips[index] {
                results.push((index, run_case(command, case, options)));
            }
        }
    };
    let mut ordered: Vec<Option<CaseResult>> = Vec::new();
    ordered.resize_with(cases.len(), || None);
    thread::scope(|scope| {
        let workers: Vec<_> = (0..processors.min(cases.len()))
            .map(|_| scope.spawn(work))
            .collect();
        for worker in workers {
            for (index, result) in worker.join().expect("a case does not panic") {
                ordered[index] = Some(result);
            }
        }
    });
    ordered
}

fn run_case(command: &DriverCommand, case: &Case, options: &RunOptions) -> CaseResult {
    let known = options
        .driver_id
        .as_ref()
        .and_then(|id| case.known_failures.iter().find(|known| &known.driver == id));
    let result = command.invoke(case, &options.version, options.timeout);
    let mut driver_failure = None;
    let (status, details) = match (result, known) {
        (Ok(output), Some(known))
            if matches!(known.expected, KnownFailureOutcome::Unrepresentable)
                && output.status.code() == Some(3)
                && output.stdout.is_empty()
                && output.stderr
                    == b"iris-gecode-driver: cannot serialize non-UTF-8 reference string\n" =>
        {
            (
                CaseStatus::Unrepresentable,
                vec![report::known_failure_details(known)],
            )
        }
        (Ok(output), _) => match decode_output(case, &output, &options.version) {
            Ok(actual) => {
                let (status, mut details) = report::classify(&case.expected, known, &actual);
                if matches!(status, CaseStatus::Fail | CaseStatus::UnexpectedPass)
                    && !output.stderr.is_empty()
                {
                    details.push(format!("stderr: {}", report::excerpt(&output.stderr)));
                }
                (status, details)
            }
            Err((kind, error)) => {
                driver_failure = Some(kind);
                (
                    CaseStatus::Fail,
                    vec![format!(
                        "{}: {error}; {}; stdout: {}; stderr: {}",
                        case.operation.as_str(),
                        output.status,
                        report::excerpt(&output.stdout),
                        report::excerpt(&output.stderr)
                    )],
                )
            }
        },
        (Err(error), _) => {
            driver_failure = Some(DriverFailureKind::Invocation);
            (
                CaseStatus::Fail,
                vec![format!(
                    "{}: {}; stdout: {}; stderr: {}",
                    case.operation.as_str(),
                    error.message,
                    report::excerpt(&error.stdout),
                    report::excerpt(&error.stderr)
                )],
            )
        }
    };
    CaseResult {
        path: case.display_path.clone(),
        status,
        details,
        driver_failure,
    }
}

fn validate_options(options: &RunOptions) -> Result<(), String> {
    if options.timeout.is_zero() {
        return Err("timeout must be positive".into());
    }
    if options
        .driver_id
        .as_ref()
        .is_some_and(|id| id.trim().is_empty())
    {
        return Err("driver ID must be nonempty".into());
    }
    Ok(())
}

/// The outcome of a driver's answer, or how the driver failed.
fn decode_output(
    case: &Case,
    output: &DriverOutput,
    version: &str,
) -> Result<Outcome, (DriverFailureKind, String)> {
    let kind = match output.status.code() {
        Some(0) => case.success_kind(),
        Some(1) => OutcomeKind::Error,
        Some(2) => return Err((DriverFailureKind::Misuse, "driver misuse (exit 2)".into())),
        Some(3) => return Err(decode_stop(&output.stdout, version)),
        Some(code) => {
            return Err((
                DriverFailureKind::Exit,
                format!("unsupported driver exit {code}"),
            ));
        }
        None => {
            return Err((
                DriverFailureKind::Exit,
                "driver terminated by signal".into(),
            ));
        }
    };
    Outcome::decode(kind, &output.stdout, version).map_err(|error| {
        (
            DriverFailureKind::Protocol,
            format!("invalid {kind:?} output: {error}"),
        )
    })
}

/// How a driver that exits with 3 failed. In 1.0 it writes a stop document
/// for a resource stop or an I/O failure, and nothing for a failure of the
/// adapter itself. No case expects a stop, so each of these fails its case.
fn decode_stop(stdout: &[u8], version: &str) -> (DriverFailureKind, String) {
    if version != "1.0" || stdout.is_empty() {
        return (
            DriverFailureKind::Host,
            "host/adapter failure (exit 3)".into(),
        );
    }
    match canonical::draft::decode_stop(stdout) {
        Ok((kind, message)) => (
            DriverFailureKind::Host,
            format!("{kind} stop (exit 3): {message}"),
        ),
        Err(error) => (
            DriverFailureKind::Protocol,
            format!("invalid stop output: {error}"),
        ),
    }
}

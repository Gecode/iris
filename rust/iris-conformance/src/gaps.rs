//! Development accounting of unfinished cases against a gaps manifest.
//!
//! A manifest in `conformance/gaps/` names every case that one driver does
//! not pass yet, by its repository-relative path, with a reason, the task
//! that owns the missing behavior and whether the case fails in the
//! language or in the driver's transport. Accounting checks a run against
//! it: every case ran, passing cases are not listed, every failure is
//! listed with its kind, and no entry is stale. It is not a conformance
//! pass.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::case::{Case, Operation};
use crate::{CaseStatus, DriverFailureKind, RunError, RunReport};

/// How an unfinished case fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GapKind {
    /// The driver answers, with an outcome other than the expected one.
    Language,
    /// The driver declines a request it cannot transport yet.
    Transport,
}

/// One unfinished case.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gap {
    pub reason: String,
    pub task: String,
    pub kind: GapKind,
}

/// A driver's manifest of unfinished cases.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub driver: String,
    pub language: String,
    /// The gaps by repository-relative case path.
    pub cases: BTreeMap<String, Gap>,
    /// The repository root, which holds `conformance/gaps/`.
    #[serde(skip)]
    pub repository: PathBuf,
}

impl Manifest {
    /// Reads a manifest, which must be in `conformance/gaps/` of the
    /// repository whose cases it names.
    pub fn load(path: &Path) -> Result<Self, RunError> {
        let failure = |message: String| RunError(format!("{}: {message}", path.display()));
        let path = path
            .canonicalize()
            .map_err(|error| failure(error.to_string()))?;
        let repository = path
            .parent()
            .filter(|gaps| gaps.file_name().is_some_and(|name| name == "gaps"))
            .and_then(Path::parent)
            .filter(|parent| parent.file_name().is_some_and(|name| name == "conformance"))
            .and_then(Path::parent)
            .ok_or_else(|| failure("a gaps manifest belongs in conformance/gaps/".into()))?
            .to_path_buf();
        let text = std::fs::read(&path).map_err(|error| failure(error.to_string()))?;
        let mut manifest: Self =
            serde_json::from_slice(&text).map_err(|error| failure(error.to_string()))?;
        manifest.repository = repository;
        Ok(manifest)
    }
}

/// A listed failure of a run.
#[derive(Debug)]
pub struct Unfinished<'a> {
    pub path: String,
    pub gap: &'a Gap,
    pub details: &'a [String],
}

/// A run accounted against a manifest.
#[derive(Debug, Default)]
pub struct Accounting<'a> {
    pub executed: usize,
    pub passed: usize,
    pub unfinished: Vec<Unfinished<'a>>,
    /// Everything that disagrees with the manifest; empty when it agrees.
    pub problems: Vec<String>,
}

impl Accounting<'_> {
    pub fn exit_code(&self) -> u8 {
        u8::from(!self.problems.is_empty())
    }

    pub fn render(&self) -> String {
        let mut text = String::new();
        for entry in &self.unfinished {
            text.push_str(&format!(
                "GAP {} {} {:?}: {}\n",
                entry.path,
                entry.gap.task,
                entry.gap.kind,
                entry.gap.reason.trim()
            ));
        }
        for problem in &self.problems {
            text.push_str(&format!("PROBLEM {problem}\n"));
        }
        text.push_str(&format!(
            "Development accounting: {} executed, {} passed, {} unfinished, {} problems. \
             This is not a conformance pass.\n",
            self.executed,
            self.passed,
            self.unfinished.len(),
            self.problems.len()
        ));
        text
    }
}

/// Accounts for every case of `report` against `manifest`.
pub fn account<'a>(manifest: &'a Manifest, report: &'a RunReport) -> Accounting<'a> {
    let mut accounting = Accounting {
        executed: report.cases.len(),
        ..Accounting::default()
    };
    let problems = &mut accounting.problems;
    for skipped in &report.skipped {
        problems.push(format!("{skipped}: skipped, but every case must run"));
    }
    let mut remaining: BTreeSet<&str> = manifest.cases.keys().map(String::as_str).collect();
    for result in &report.cases {
        let (path, case_path) = match repository_path(&manifest.repository, &result.path) {
            Ok(paths) => paths,
            Err(problem) => {
                problems.push(problem);
                continue;
            }
        };
        let gap = manifest.cases.get(&path);
        remaining.remove(path.as_str());
        match (result.status, gap) {
            (CaseStatus::Pass, None) => accounting.passed += 1,
            (CaseStatus::Pass, Some(_)) => {
                problems.push(format!("{path}: passes, so remove its gap"));
            }
            (CaseStatus::Fail, None) => {
                problems.push(format!("{path}: fails without a gap: {:?}", result.details));
            }
            (CaseStatus::Fail, Some(gap)) => {
                if let Some(problem) =
                    gap_problem(&case_path, &manifest.language, gap, result.driver_failure)
                {
                    problems.push(format!("{path}: {problem}"));
                }
                accounting.unfinished.push(Unfinished {
                    path,
                    gap,
                    details: &result.details,
                });
            }
            (status, _) => problems.push(format!("{path}: unexpected status {status:?}")),
        }
    }
    for path in remaining {
        problems.push(format!("{path}: stale gap for a case that did not run"));
    }
    accounting
}

/// The repository-relative path of a case, with `/` separators, and its
/// canonical path.
fn repository_path(repository: &Path, display: &str) -> Result<(String, PathBuf), String> {
    let case_path = PathBuf::from(display)
        .canonicalize()
        .map_err(|error| format!("{display}: {error}"))?;
    let relative = case_path
        .strip_prefix(repository)
        .map_err(|_| format!("{display}: outside the manifest's repository"))?;
    Ok((relative.to_string_lossy().replace('\\', "/"), case_path))
}

/// What is wrong with the gap of a failing case, if anything.
fn gap_problem(
    case_path: &Path,
    language: &str,
    gap: &Gap,
    failure: Option<DriverFailureKind>,
) -> Option<String> {
    if gap.reason.trim().is_empty() {
        return Some("the gap has no reason".into());
    }
    if gap.task.trim().is_empty() {
        return Some("the gap has no task".into());
    }
    let Some(failure) = failure else {
        return (gap.kind != GapKind::Language)
            .then(|| "the driver answered, so the gap's kind is language".into());
    };
    if failure != DriverFailureKind::Misuse {
        return Some(format!("hard driver failure {failure:?}"));
    }
    if gap.kind != GapKind::Transport {
        return Some("the driver declined the request, so the gap's kind is transport".into());
    }
    match Case::load(case_path, language) {
        Ok(case) if needs_transport(&case) => None,
        Ok(_) => Some(
            "the driver declined a request with no selector, library or \
                       whole-file operation"
                .into(),
        ),
        Err(error) => Some(error),
    }
}

/// Whether a case asks for transport beyond one read of one spec.
fn needs_transport(case: &Case) -> bool {
    case.selector.is_some()
        || !case.libraries.is_empty()
        || matches!(
            case.operation,
            Operation::ReadAll | Operation::Catalog | Operation::Dzn
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CaseResult;

    const OPENING: &str = "conformance/cases/1.0/spec-examples/README--opening-jobshop";
    const SELECTOR: &str = "conformance/cases/1.0/spec-examples/cases--absent-key-index";

    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    fn manifest(cases: &[(&str, GapKind)]) -> Manifest {
        Manifest {
            driver: "test".into(),
            language: "1.0".into(),
            cases: cases
                .iter()
                .map(|(path, kind)| {
                    let gap = Gap {
                        reason: "unfinished".into(),
                        task: "v1-000".into(),
                        kind: *kind,
                    };
                    ((*path).to_string(), gap)
                })
                .collect(),
            repository: repository(),
        }
    }

    fn result(path: &str, status: CaseStatus, failure: Option<DriverFailureKind>) -> CaseResult {
        CaseResult {
            path: repository().join(path).display().to_string(),
            status,
            details: Vec::new(),
            driver_failure: failure,
        }
    }

    fn report(cases: Vec<CaseResult>) -> RunReport {
        RunReport {
            cases,
            skipped: Vec::new(),
        }
    }

    #[test]
    fn a_matching_run_has_no_problems() {
        let manifest = manifest(&[(SELECTOR, GapKind::Transport)]);
        let report = report(vec![
            result(OPENING, CaseStatus::Pass, None),
            result(SELECTOR, CaseStatus::Fail, Some(DriverFailureKind::Misuse)),
        ]);
        let accounting = account(&manifest, &report);
        assert!(accounting.problems.is_empty(), "{:?}", accounting.problems);
        assert_eq!((accounting.executed, accounting.passed), (2, 1));
        assert_eq!(accounting.unfinished[0].path, SELECTOR);
        assert_eq!(accounting.exit_code(), 0);
        assert!(
            accounting
                .render()
                .contains("This is not a conformance pass.")
        );
    }

    #[test]
    fn disagreements_are_problems() {
        // A listed pass, an unlisted failure, a stale entry and a skip
        let manifest = manifest(&[
            (OPENING, GapKind::Language),
            ("conformance/cases/1.0/read/missing", GapKind::Language),
        ]);
        let mut run = report(vec![
            result(OPENING, CaseStatus::Pass, None),
            result(SELECTOR, CaseStatus::Fail, None),
        ]);
        run.skipped.push("skipped".into());
        let accounting = account(&manifest, &run);
        assert_eq!(accounting.problems.len(), 4, "{:?}", accounting.problems);
        assert_eq!(accounting.exit_code(), 1);
    }

    #[test]
    fn driver_failures_must_be_declined_transport() {
        for (kind, failure, path) in [
            (GapKind::Language, Some(DriverFailureKind::Misuse), SELECTOR),
            (GapKind::Transport, None, SELECTOR),
            (GapKind::Transport, Some(DriverFailureKind::Exit), SELECTOR),
            (GapKind::Transport, Some(DriverFailureKind::Misuse), OPENING),
        ] {
            let manifest = manifest(&[(path, kind)]);
            let report = report(vec![result(path, CaseStatus::Fail, failure)]);
            let accounting = account(&manifest, &report);
            assert_eq!(
                accounting.problems.len(),
                1,
                "{kind:?} {failure:?} {path}: {:?}",
                accounting.problems
            );
        }
    }

    #[test]
    fn a_manifest_lives_in_conformance_gaps() {
        let manifest = Manifest::load(&repository().join("conformance/gaps/rust.json")).unwrap();
        assert_eq!(manifest.repository, repository());
        assert!(Manifest::load(&repository().join("deny.toml")).is_err());
    }
}

//! Development accounting is separate from conformance success and its counts.
use gecode_iris_conformance::{CaseStatus, DriverFailureKind, RunOptions};
use std::{collections::BTreeSet, path::PathBuf, time::Duration};

#[test]
fn every_draft_case_runs_and_every_gap_has_an_owner() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(repo.join("conformance/gaps/rust.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["driver"], "rust");
    assert_eq!(manifest["language"], "1.0");
    let gaps = manifest["cases"].as_object().unwrap();
    let report = gecode_iris_conformance::run(&RunOptions {
        driver: format!("\"{}\"", env!("CARGO_BIN_EXE_iris-driver")),
        driver_id: None,
        roots: vec![repo.join("conformance/cases/1.0")],
        filter: None,
        skip: Vec::new(),
        version: "1.0".into(),
        timeout: Duration::from_secs(30),
    })
    .unwrap();
    println!("{}", report.render());
    assert!(report.skipped.is_empty());
    assert_eq!(report.cases.len(), 271);
    let mut remaining = gaps.keys().cloned().collect::<BTreeSet<_>>();
    let mut passed = 0;
    for result in &report.cases {
        let case_path = PathBuf::from(&result.path).canonicalize().unwrap();
        let path = case_path
            .strip_prefix(&repo)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if result.status == CaseStatus::Pass {
            passed += 1;
            assert!(
                !gaps.contains_key(&path),
                "remove the gap for a passing case {path}"
            );
            continue;
        }
        assert_eq!(result.status, CaseStatus::Fail);
        let gap = gaps
            .get(&path)
            .unwrap_or_else(|| panic!("unlisted failure {path} {:?}", result.details));
        assert!(!gap["reason"].as_str().unwrap().trim().is_empty());
        let task = gap["task"].as_str().unwrap();
        assert!(matches!(
            task,
            "v1-021" | "v1-022" | "v1-023" | "v1-024" | "v1-025" | "v1-026" | "v1-027"
        ));
        if let Some(failure) = result.driver_failure {
            let case = gecode_iris_conformance::case::Case::load(&case_path, "1.0").unwrap();
            assert_eq!(
                failure,
                DriverFailureKind::Misuse,
                "hard driver failure {path}"
            );
            assert!(
                case.selector.is_some()
                    || !case.libraries.is_empty()
                    || matches!(
                        case.operation,
                        gecode_iris_conformance::case::Operation::ReadAll
                            | gecode_iris_conformance::case::Operation::Catalog
                            | gecode_iris_conformance::case::Operation::Dzn
                    ),
                "unsupported transport must be explicit {path}"
            );
            assert_eq!(gap["kind"], "transport", "{path}");
        } else {
            assert_eq!(gap["kind"], "language", "{path}");
        }
        assert!(remaining.remove(&path));
        println!("GAP {path} {task} {} {:?}", gap["reason"], result.details);
    }
    assert!(remaining.is_empty(), "stale gaps {remaining:?}");
    println!(
        "Development accounting {} executed, {passed} passed, {} unfinished. This is not a conformance pass.",
        report.cases.len(),
        gaps.len()
    );
}

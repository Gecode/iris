//! Development accounting is separate from conformance success and its counts.
use gecode_iris_conformance::{RunOptions, gaps};
use std::{path::PathBuf, time::Duration};

/// The draft cases: the extracted examples and the two opening failures.
const DRAFT_CASES: usize = 271;

#[test]
fn every_draft_case_runs_and_every_gap_has_an_owner() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = gaps::Manifest::load(&repo.join("conformance/gaps/rust.json")).unwrap();
    assert_eq!(manifest.driver, "rust");
    assert_eq!(manifest.language, "1.0");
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
    let accounting = gaps::account(&manifest, &report);
    println!("{}", accounting.render());
    assert!(accounting.problems.is_empty(), "{:#?}", accounting.problems);
    assert_eq!(accounting.executed, DRAFT_CASES);
    // The Rust reader's remaining steps belong to these tasks.
    for entry in &accounting.unfinished {
        assert!(
            matches!(
                entry.gap.task.as_str(),
                "v1-021" | "v1-022" | "v1-023" | "v1-024" | "v1-025" | "v1-026" | "v1-027"
            ),
            "{} names {}",
            entry.path,
            entry.gap.task
        );
    }
}

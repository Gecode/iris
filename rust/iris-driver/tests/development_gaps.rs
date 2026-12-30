//! Development accounting is separate from conformance success and its counts.
//! It covers the draft cases and the format library, the two 1.0 suite roots.
use gecode_iris_conformance::{RunOptions, gaps};
use std::{path::PathBuf, time::Duration};

/// The draft cases: the extracted examples, the two opening failures, the
/// cases carried from 0.1 and the cases in `rules/`.
const DRAFT_CASES: usize = 849;

/// The cases of the format library in `formats/`, which `format_library`
/// checks format by format.
const FORMAT_CASES: usize = 52;

#[test]
fn every_draft_case_runs_and_every_gap_has_an_owner() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = gaps::Manifest::load(&repo.join("conformance/gaps/rust.json")).unwrap();
    assert_eq!(manifest.driver, "rust");
    assert_eq!(manifest.language, "1.0");
    let report = gecode_iris_conformance::run(&RunOptions {
        driver: format!("\"{}\"", env!("CARGO_BIN_EXE_iris-driver")),
        driver_id: None,
        roots: vec![repo.join("conformance/cases/1.0"), repo.join("formats")],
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
    assert_eq!(accounting.executed, DRAFT_CASES + FORMAT_CASES);
    // The Rust reader has finished every step.
    assert!(
        accounting.unfinished.is_empty(),
        "{:#?}",
        accounting
            .unfinished
            .iter()
            .map(|entry| (&entry.path, &entry.gap.task))
            .collect::<Vec<_>>()
    );
}

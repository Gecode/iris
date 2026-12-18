use gecode_iris_conformance::{
    RunOptions,
    case::{self, Case, Operation},
};
use std::{path::PathBuf, time::Duration};
#[test]
fn parse_only_conformance() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/1.0");
    let paths = case::discover_for_version(&[root], "1.0", None).unwrap();
    let all = paths.len();
    let roots: Vec<_> = paths
        .into_iter()
        .filter(|path| Case::load(path, "1.0").unwrap().operation == Operation::Parse)
        .collect();
    let count = roots.len();
    let report = gecode_iris_conformance::run(&RunOptions {
        driver: format!("\"{}\"", env!("CARGO_BIN_EXE_iris-driver")),
        driver_id: None,
        roots,
        filter: None,
        skip: Vec::new(),
        version: "1.0".into(),
        timeout: Duration::from_secs(30),
    })
    .unwrap();
    println!(
        "Selected {count} parse-only cases from {all}; excluded {} non-parse cases",
        all - count
    );
    println!("{}", report.render());
    assert_eq!(report.cases.len(), count);
    // Every parse case runs in development_gaps. Step zero is mandatory here.
    let mandatory = [
        "nonboolean-check",
        "error-source-character",
        "error-source-context",
        "error-source-duplicate",
        "error-source-number",
        "error-source-syntax",
        "error-source-utf8",
        "error-call-version",
    ];
    for result in &report.cases {
        if mandatory
            .iter()
            .any(|id| result.path.ends_with(&format!("--{id}")))
        {
            assert_eq!(
                result.status,
                gecode_iris_conformance::CaseStatus::Pass,
                "{:?}",
                result
            );
        }
    }
}

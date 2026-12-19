use gecode_iris_conformance::{RunOptions, case};
use std::{path::PathBuf, time::Duration};

/// The required cases so far: the reader-case table's steps 0 to 6, the
/// opening job shop, DIMACS CNF and PSPLIB, QAPLIB and time windows,
/// Nonogram and DIMACS colouring, TSPLIB and CVRPLIB, WCNF and ordered
/// choices, and whole files and instances.
const REQUIRED_CASES: usize = 246;

#[test]
fn all_cases_of_finished_steps_pass_without_gaps() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let table = std::fs::read_to_string(repo.join("docs/1.0-reader-cases.md")).unwrap();
    let steps = table
        .split("## 0. Opening job shop")
        .nth(1)
        .unwrap()
        .split("## 7.")
        .next()
        .unwrap();
    let ids: Vec<_> = steps
        .split('`')
        .enumerate()
        .filter_map(|(i, value)| (i % 2 == 1).then_some(value))
        .collect();
    let paths =
        case::discover_for_version(&[repo.join("conformance/cases/1.0")], "1.0", None).unwrap();
    let roots: Vec<_> = paths
        .into_iter()
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            path.parent().unwrap().file_name().unwrap() == "read"
                || ids.contains(&name.split("--").last().unwrap())
        })
        .collect();
    assert_eq!(roots.len(), REQUIRED_CASES);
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
    assert_eq!(report.cases.len(), REQUIRED_CASES);
    assert_eq!(report.exit_code(), 0, "{}", report.render());
}

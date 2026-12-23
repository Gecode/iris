use std::path::Path;
use std::process::Command;

/// The Python interpreter's command: Windows installs no `python3`.
const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

#[test]
fn counts_json_writes_the_runners_counts() {
    let runner_tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../iris-conformance/tests");
    // Single quotes keep the backslashes of a Windows path.
    let driver = format!(
        "{PYTHON} '{}'",
        runner_tests.join("canned-driver.py").display()
    );
    let dir = tempfile::tempdir().unwrap();
    let counts = dir.path().join("counts.json");
    let output = Command::new(env!("CARGO_BIN_EXE_iris"))
        .arg("conformance")
        .arg(&driver)
        .arg(runner_tests.join("fixtures/passing"))
        // The canned driver answers the runner's fixtures as 0.1 cases.
        .args(["--version", "0.1"])
        .arg("--counts-json")
        .arg(&counts)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let counts: serde_json::Value =
        serde_json::from_slice(&std::fs::read(counts).unwrap()).unwrap();
    assert_eq!(counts["roots"], serde_json::json!(["passing"]));
    assert_eq!(
        counts["total"],
        serde_json::json!({"passed": 6, "failed": 0, "exempted": 0, "skipped": 0})
    );
}

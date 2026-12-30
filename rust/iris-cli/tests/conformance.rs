use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The Python interpreter's command: Windows installs no `python3`.
const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

fn runner_tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../iris-conformance/tests")
}

/// Runs `iris conformance` with the canned driver on the runner's fixtures in
/// `suite`, which the driver answers as 0.1 cases.
fn conformance(suite: &str, options: &[&str]) -> Output {
    // Single quotes keep the backslashes of a Windows path.
    let driver = format!(
        "{PYTHON} '{}'",
        runner_tests().join("canned-driver.py").display()
    );
    Command::new(env!("CARGO_BIN_EXE_iris"))
        .arg("conformance")
        .arg(&driver)
        .arg(runner_tests().join("fixtures").join(suite))
        .args(["--version", "0.1"])
        .args(options)
        .output()
        .unwrap()
}

/// The totals that `--counts-json` writes: passed, failed, exempted, skipped.
fn totals(suite: &str, options: &[&str], status: i32) -> [u64; 4] {
    let dir = tempfile::tempdir().unwrap();
    let counts = dir.path().join("counts.json");
    let options = [options, &["--counts-json", counts.to_str().unwrap()]].concat();
    let output = conformance(suite, &options);
    assert_eq!(
        output.status.code(),
        Some(status),
        "{options:?}: {output:?}"
    );
    let counts: serde_json::Value =
        serde_json::from_slice(&std::fs::read(counts).unwrap()).unwrap();
    assert_eq!(counts["roots"], serde_json::json!([suite]));
    ["passed", "failed", "exempted", "skipped"].map(|name| counts["total"][name].as_u64().unwrap())
}

#[test]
fn options_select_skip_and_exempt_cases() {
    assert_eq!(totals("passing", &[], 0), [6, 0, 0, 0]);
    assert_eq!(totals("passing", &["--filter", "catalog"], 0), [2, 0, 0, 0]);
    assert_eq!(totals("passing", &["--skip", "catalog"], 0), [4, 0, 0, 2]);
    let skips = ["--skip", "catalog", "--skip", "parse"];
    assert_eq!(totals("passing", &skips, 0), [3, 0, 0, 3]);
    // Known failures are exempt for the driver that they name only.
    let [passed, failed, exempted, _] = totals("known", &["--driver-id", "canned"], 0);
    assert!(passed == 0 && failed == 0 && exempted > 0);
    assert_eq!(totals("known", &[], 1), [0, exempted, 0, 0]);
    // One that no longer occurs fails the run.
    let options = ["--driver-id", "canned", "--filter", "xpass"];
    assert_eq!(totals("failing", &options, 1), [0, 1, 0, 0]);
}

/// Status 2 says that the run has no result.
#[test]
fn a_run_without_a_result_exits_two() {
    let dir = tempfile::tempdir().unwrap();
    let unwritable = dir.path().join("missing").join("counts.json");
    for options in [
        &["--filter", "no-such-case"][..],
        &["--skip", "no-such-case"],
        &["--timeout", "0"],
        &["--timeout", "soon"],
        &["--counts-json", unwritable.to_str().unwrap()],
    ] {
        let output = conformance("passing", options);
        assert_eq!(output.status.code(), Some(2), "{options:?}: {output:?}");
        assert!(!output.stderr.is_empty(), "{options:?}: {output:?}");
    }
    let output = conformance("no-such-suite", &[]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

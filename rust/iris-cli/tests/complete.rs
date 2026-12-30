use std::process::{Command, Output};

fn iris(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_iris"))
        .args(args)
        .output()
        .unwrap()
}

fn assert_status(output: &Output, status: i32) {
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    if status == 0 {
        assert!(output.stderr.is_empty(), "{output:?}");
    }
}

#[test]
fn summary_uses_the_record_schema_and_json_is_plain_data() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("reader.iris");
    let input = dir.path().join("input.txt");
    std::fs::write(
        &source,
        include_bytes!(
            "../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris"
        ),
    )
    .unwrap();
    std::fs::write(&input, "3\n1 0 7\n0\n1 0 9\n").unwrap();
    let summary = iris(&["read", source.to_str().unwrap(), input.to_str().unwrap()]);
    assert_status(&summary, 0);
    let summary = String::from_utf8(summary.stdout).unwrap();
    assert!(summary.contains("n: int 3"));
    assert!(summary.contains("jobs: array 3"));
    let json = iris(&[
        "read",
        source.to_str().unwrap(),
        input.to_str().unwrap(),
        "--json",
    ]);
    assert_status(&json, 0);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&json.stdout).unwrap(),
        serde_json::json!({"n":3,"jobs":[
            {"m":1,"steps":[{"machine":0,"duration":7}]},
            {"m":0,"steps":[]},
            {"m":1,"steps":[{"machine":0,"duration":9}]}
        ]})
    );
}
#[test]
fn output_modes_and_subcommand_usage_exit_two() {
    for args in [
        vec!["read"],
        vec!["read", "spec"],
        vec!["read", "spec", "input", "--summary", "--json"],
        vec!["read", "spec", "input", "--summary", "--dzn"],
        vec!["read", "spec", "input", "--json", "--dzn"],
        vec!["read", "spec", "input", "--param", "bad"],
        vec!["read", "spec", "input", "--index", "0", "--key", "a"],
        vec!["read", "spec", "input", "--all", "--dzn"],
        vec!["read", "spec", "input", "--max-work", "0"],
        vec!["read", "spec", "input", "--param", "n=1", "--param", "n=2"],
        vec!["list"],
        vec!["list", "spec", "input", "--dzn"],
        vec!["check", "spec", "--max-file-bytes", "0"],
        vec!["check"],
        vec!["fmt"],
        vec!["lsp", "extra"],
    ] {
        let output = iris(&args);
        assert_status(&output, 2);
        assert!(output.stdout.is_empty());
    }
    for flag in ["--version", "-V"] {
        let output = iris(&[flag]);
        assert_status(&output, 0);
        assert_eq!(
            output.stdout,
            format!("iris {} (languages: 1.0)\n", env!("CARGO_PKG_VERSION")).as_bytes()
        );
    }
}

#[test]
fn default_limits_stop_a_huge_count_without_a_language_error() {
    let dir = tempfile::tempdir().unwrap();
    let reader = dir.path().join("reader.iris");
    let input = dir.path().join("input.txt");
    std::fs::write(&reader, "rows: [9223372036854775807] {}").unwrap();
    std::fs::write(&input, "").unwrap();
    let output = iris(&[
        "read",
        reader.to_str().unwrap(),
        input.to_str().unwrap(),
        "--error-format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let document: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(document["stop"]["kind"], "resource");
    let message = document["stop"]["message"].as_str().unwrap();
    assert!(message.contains("--max-work"), "{message}");
}

use std::{
    path::Path,
    process::{Command, Output},
};

fn assert_status(output: &Output, status: i32) {
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    if status == 0 {
        assert!(output.stderr.is_empty(), "{output:?}");
    }
}

fn run_conformance(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_iris-cli-under-test"))
        .current_dir(cwd)
        .arg("conformance")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn conformance_options_exemptions_and_exit_statuses() {
    let dir = tempfile::tempdir().unwrap();
    let suite = dir.path().join("conformance/cases/1.0");
    let root = suite.join("tiny");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        suite.join("suite.toml"),
        "language = '1.0'\nversion = '1.0.0-draft.1'\n",
    )
    .unwrap();
    std::fs::write(root.join("spec.iris"), "x:int").unwrap();
    std::fs::write(root.join("input.txt"), "7").unwrap();
    let metadata = "operation = \"read\"\n";
    std::fs::write(root.join("case.toml"), metadata).unwrap();
    let actual = r#"{"iris":"1.0","schema":{"record":[["x","int"]]},"data":{"x":7}}"#;
    std::fs::write(root.join("expected.json"), actual).unwrap();
    let driver = format!("\"{}\"", env!("CARGO_BIN_EXE_iris-driver"));
    let root_text = root.to_str().unwrap();
    let run = |options: &[&str]| {
        let mut args = vec![driver.as_str(), root_text, "--version", "1.0"];
        args.extend_from_slice(options);
        run_conformance(dir.path(), &args)
    };
    for options in [&[][..], &[root_text, "--filter", "tiny", "--timeout", "5"]] {
        let output = run(options);
        assert_status(&output, 0);
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .ends_with("Summary: total=1 pass=1 xfail=0 fail=0 xpass=0 unrepresentable=0\n")
        );
    }

    std::fs::write(root.join("expected.json"), actual.replace(":7", ":9")).unwrap();
    assert_status(&run(&[]), 1);
    std::fs::create_dir_all(root.join("known")).unwrap();
    std::fs::write(root.join("known/alternate.json"), actual).unwrap();
    std::fs::write(root.join("case.toml"), format!("{metadata}\n[[known_failure]]\ndriver = \"test-driver\"\noutcome = \"data\"\nexpected_file = \"known/alternate.json\"\nreason = \"Controlled alternate for CLI test\"\n")).unwrap();
    assert_status(&run(&[]), 1);
    let known = ["--driver-id", "test-driver"];
    let output = run(&known);
    assert_status(&output, 0);
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("xfail=1 fail=0")
    );

    std::fs::write(root.join("input.txt"), "9").unwrap();
    let output = run(&known);
    assert_status(&output, 1);
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("xpass=1")
    );

    for output in [
        run_conformance(dir.path(), &[]),
        run_conformance(dir.path(), &[""]),
        run_conformance(dir.path(), &[&driver, "missing-root"]),
        run_conformance(dir.path(), &[&driver, root_text, "--version", "0.1"]),
        run(&["--filter", "no-such-case"]),
        run(&["--driver-id", " "]),
        run(&["--timeout", "0"]),
        run(&["--timeout", "NaN"]),
        run(&["--timeout", "inf"]),
        run(&["--timeout", "-1"]),
        run(&["--unknown"]),
    ] {
        assert_status(&output, 2);
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn conformance_defaults_to_the_1_0_suite_with_an_external_driver() {
    let dir = tempfile::tempdir().unwrap();
    let suite = dir.path().join("conformance/cases/1.0");
    let case = suite.join("test");
    std::fs::create_dir_all(&case).unwrap();
    std::fs::write(
        suite.join("suite.toml"),
        "language = '1.0'\nversion = '1.0.0-draft.1'\n",
    )
    .unwrap();
    std::fs::write(case.join("case.toml"), "operation = 'parse'\n").unwrap();
    std::fs::write(case.join("spec.iris"), "x: int").unwrap();
    std::fs::write(
        case.join("expected.json"),
        r#"{"iris":"1.0","parsed":true}"#,
    )
    .unwrap();
    std::fs::write(
        case.join("canned.json"),
        r#"{"operation":"parse","version":"1.0","output_file":"expected.json"}"#,
    )
    .unwrap();
    let fixtures =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../iris-conformance/tests");
    let driver = format!(
        "python3 \"{}\"",
        fixtures.join("canned-driver.py").display()
    );
    let output = run_conformance(dir.path(), &[&driver]);
    assert_status(&output, 0);
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("total=1 pass=1")
    );
}

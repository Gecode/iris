use std::{
    io::Write,
    process::{Command, Output, Stdio},
};
fn iris(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_iris"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

#[test]
fn generation_and_check_report_the_same_preparation_error() {
    let source = b"rows: [0] { value: 0..<missing }";
    let checked = iris(&["check", "-"], source);
    let generated = iris(&["gen", "--lang", "rust", "-"], source);
    assert_eq!(checked.status.code(), Some(1));
    assert_eq!(generated.status.code(), Some(1));
    assert_eq!(checked.stderr, generated.stderr);
    assert!(generated.stdout.is_empty());
}
/// The opening job shop's builder program and views, as recorded.
#[test]
fn the_jobshop_recordings_are_current() {
    let spec = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris"
    ))
    .unwrap();
    for (args, recording) in [
        (
            &["gen", "builder", "--lang", "rust", "-"][..],
            &include_bytes!("fixtures/jobshop-builder.rs")[..],
        ),
        (
            &["gen", "--lang", "rust", "-"][..],
            &include_bytes!("fixtures/jobshop-view.rs")[..],
        ),
        (
            &["gen", "builder", "--lang", "python", "-"][..],
            &include_bytes!("fixtures/jobshop-builder.py")[..],
        ),
        (
            &["gen", "--lang", "python", "-"][..],
            &include_bytes!("fixtures/jobshop-view.py")[..],
        ),
        (
            &["gen", "builder", "--lang", "typescript", "-"][..],
            &include_bytes!("fixtures/jobshop-builder.ts")[..],
        ),
        (
            &["gen", "--lang", "typescript", "-"][..],
            &include_bytes!("fixtures/jobshop-view.ts")[..],
        ),
        (
            &["gen", "builder", "--lang", "cpp", "-"][..],
            &include_bytes!("fixtures/jobshop-builder.cpp")[..],
        ),
        (
            &[
                "gen",
                "--lang",
                "cpp",
                "--stdin-filepath",
                "jobshop.iris",
                "-",
            ][..],
            &include_bytes!("fixtures/jobshop-view.hpp")[..],
        ),
        (
            &["gen", "builder", "--lang", "java", "-"][..],
            &include_bytes!("fixtures/jobshop-builder.java")[..],
        ),
        (
            &[
                "gen",
                "--lang",
                "java",
                "--stdin-filepath",
                "jobshop.iris",
                "-",
            ][..],
            &include_bytes!("fixtures/jobshop-view.java")[..],
        ),
        (
            &["gen", "builder", "--lang", "kotlin", "-"][..],
            &include_bytes!("fixtures/jobshop-builder.kt")[..],
        ),
        (
            &[
                "gen",
                "--lang",
                "kotlin",
                "--stdin-filepath",
                "jobshop.iris",
                "-",
            ][..],
            &include_bytes!("fixtures/jobshop-view.kt")[..],
        ),
    ] {
        let output = iris(args, &spec);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(recording),
            "{args:?}; rerun the command to record it"
        );
    }
}

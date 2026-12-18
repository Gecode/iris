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
fn read_errors_match_the_library_document_and_keep_input_coordinates() {
    let dir = tempfile::tempdir().unwrap();
    let spec_path = dir.path().join("reader.iris");
    let source = b"rows: [2] line { x: int\ny: int }";
    std::fs::write(&spec_path, source).unwrap();
    let input = b"1\n2 3\n";
    let output = iris(
        &[
            "read",
            spec_path.to_str().unwrap(),
            "-",
            "--error-format",
            "json",
        ],
        input,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let actual: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    let spec = gecode_iris_core::Spec::parse(source, spec_path.to_str().unwrap()).unwrap();
    let gecode_iris_core::Failure::Language(error) = spec
        .read(input, "-", &gecode_iris_core::Params::new())
        .unwrap_err()
    else {
        panic!()
    };
    let expected: serde_json::Value = serde_json::from_slice(&error.to_json().unwrap()).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(actual["code"], "E-INPUT-MISSING");
    assert_eq!(actual["message"], "expected an integer");
    assert_eq!(actual["path"], serde_json::json!(["rows", 0, "y"]));
    gecode_iris_conformance::canonical::Outcome::decode(
        gecode_iris_conformance::canonical::OutcomeKind::Error,
        &output.stderr,
        "1.0",
    )
    .unwrap();
}
#[test]
fn host_failures_do_not_fabricate_language_documents() {
    let output = iris(
        &["check", "no-such-reader.iris", "--error-format", "json"],
        b"",
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(serde_json::from_slice::<serde_json::Value>(&output.stderr).is_err());
}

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
        .read(input, "<stdin>", &gecode_iris_core::Params::new())
        .unwrap_err()
    else {
        panic!()
    };
    let expected: serde_json::Value = serde_json::from_slice(&error.to_json().unwrap()).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(actual["code"], "E-INPUT-MISSING");
    assert_eq!(actual["path"], serde_json::json!(["rows", 0, "y"]));
    assert_eq!(actual["input_span"]["origin"], "<stdin>");
    assert_eq!(actual["spec_span"]["origin"], spec_path.to_str().unwrap());
    gecode_iris_conformance::canonical::Outcome::decode(
        gecode_iris_conformance::canonical::OutcomeKind::Error,
        &output.stderr,
        "1.0",
    )
    .unwrap();
}
#[test]
fn a_missing_file_is_a_stop_document_and_no_language_error() {
    let output = iris(
        &["check", "no-such-reader.iris", "--error-format", "json"],
        b"",
    );
    assert_eq!(output.status.code(), Some(1));
    let document: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(document["stop"]["kind"], "io");
    assert_eq!(document.get("code"), None);
}
#[test]
fn library_and_caller_errors_are_canonical_documents() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    std::fs::write(path("reader.iris"), "n: 0..Shop.limit").unwrap();
    std::fs::write(path("keys.iris"), "instances key k { k: word }").unwrap();
    std::fs::write(path("bad.iris"), "library Shop\nlet limit = x\n").unwrap();
    std::fs::write(path("input.txt"), "a b").unwrap();
    for (args, code, class) in [
        (
            vec![
                "check",
                &path("reader.iris"),
                "--library",
                &path("bad.iris"),
            ],
            "E-LIBRARY-SYNTAX",
            "source",
        ),
        (
            vec!["read", &path("reader.iris"), &path("input.txt")],
            "E-SOURCE-LIBRARY",
            "source",
        ),
        (
            vec!["read", &path("keys.iris"), &path("input.txt")],
            "E-CALL-SELECTION",
            "caller",
        ),
        (
            vec![
                "list",
                &path("keys.iris"),
                &path("input.txt"),
                "--param",
                "n=1",
            ],
            "E-CALL-PARAMETER",
            "caller",
        ),
    ] {
        let args = [&args[..], &["--error-format", "json"]].concat();
        let output = iris(&args, b"");
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        gecode_iris_conformance::canonical::Outcome::decode(
            gecode_iris_conformance::canonical::OutcomeKind::Error,
            &output.stderr,
            "1.0",
        )
        .unwrap();
        let document: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(document["code"], code, "{args:?}");
        assert_eq!(document["class"], class, "{args:?}");
    }
}

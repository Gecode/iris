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
fn check_read_and_generation_accept_standard_input() {
    let checked = iris(&["check", "-"], b"n: int\nrows: [n] line int");
    assert!(checked.status.success(), "{checked:?}");
    let dir = tempfile::tempdir().unwrap();
    let spec = dir.path().join("reader.iris");
    std::fs::write(&spec, b"n: int\nrows: [n] line int").unwrap();
    let read = iris(
        &["read", spec.to_str().unwrap(), "-", "--json"],
        b"2\n4\n7\n",
    );
    assert!(read.status.success(), "{read:?}");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&read.stdout).unwrap(),
        serde_json::json!({"n":2,"rows":[4,7]})
    );
    let generated = iris(
        &["gen", "--lang", "rust", "-"],
        b"rows: [0] { duration: int }",
    );
    assert!(generated.status.success(), "{generated:?}");
    assert!(String::from_utf8_lossy(&generated.stdout).contains("fn duration(self) -> i64"));
}
#[test]
fn invalid_stdin_names_its_origin_and_duplicate_stdin_is_rejected() {
    let error = iris(
        &[
            "check",
            "-",
            "--stdin-filepath",
            "named.iris",
            "--error-format",
            "json",
        ],
        b"x:",
    );
    assert_eq!(error.status.code(), Some(1));
    let error: serde_json::Value = serde_json::from_slice(&error.stderr).unwrap();
    assert_eq!(error["code"], "E-SOURCE-SYNTAX");
    let duplicate = iris(&["read", "-", "-"], b"x:int");
    assert_eq!(duplicate.status.code(), Some(2));
    // A library from standard input counts as its one use.
    for args in [
        &["check", "-", "--library", "-"][..],
        &["read", "spec.iris", "-", "--library", "-"],
        &["list", "-", "input.txt", "--library", "-"],
        &["gen", "--lang", "rust", "-", "--library", "-"],
        &["gen", "builder", "--lang", "rust", "-", "--library", "-"],
        &["check", "spec.iris", "--library", "-", "--library", "-"],
    ] {
        let output = iris(args, b"library Shop\nlet n = 1\n");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("at most one operand may be -"),
            "{args:?}"
        );
    }
    let named = iris(
        &[
            "check",
            "-",
            "--stdin-filepath",
            "shop.iris",
            "--library",
            "-",
        ],
        b"",
    );
    assert_eq!(named.status.code(), Some(2));
}
#[test]
fn a_library_from_standard_input_takes_its_name() {
    let dir = tempfile::tempdir().unwrap();
    let spec = dir.path().join("reader.iris");
    std::fs::write(&spec, b"n: 0..Shop.limit").unwrap();
    let checked = iris(
        &[
            "check",
            spec.to_str().unwrap(),
            "--library",
            "-",
            "--stdin-filepath",
            "shop.iris",
        ],
        b"library Shop\nlet limit =\n",
    );
    assert_eq!(checked.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&checked.stderr).starts_with("shop.iris:2:12: "),
        "{checked:?}"
    );
}

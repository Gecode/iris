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
#[test]
fn later_generators_fail_explicitly_without_code() {
    let builder = iris(&["gen", "builder", "--lang", "rust", "-"], b"x: int");
    assert_eq!(builder.status.code(), Some(1));
    assert!(builder.stdout.is_empty());
    assert!(String::from_utf8_lossy(&builder.stderr).contains("v1-044"));
    let unavailable = iris(&["gen", "--lang", "python", "-"], b"x: int");
    assert_eq!(unavailable.status.code(), Some(2));
    assert!(unavailable.stdout.is_empty());
}

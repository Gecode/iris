//! Exit statuses when an output cannot be written: a command that loses its
//! result fails, and a lost diagnostic leaves the status as it was. A closed
//! pipe stands for a full disk and every other failed write.
#![cfg(unix)]

use std::{
    io::PipeWriter,
    path::Path,
    process::{Command, Stdio},
};

/// The write end of a pipe without a reader, where every write fails.
fn closed_pipe() -> PipeWriter {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer
}

/// The files of the cases, in a directory of their own.
fn files() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    for (name, text) in [
        ("v.iris", "v: int\n"),
        ("wide.iris", "v:   int\n"),
        ("bad.iris", "v: missing\n"),
        ("deep.iris", &"x: {".repeat(300)),
        ("v.txt", "1"),
        ("bad.txt", "x"),
        ("page", ""),
    ] {
        std::fs::write(directory.path().join(name), text).unwrap();
    }
    directory
}

/// The exit status of `iris` run with `args` in `directory`.
fn status(directory: &Path, args: &[&str], stdout: Stdio, stderr: Stdio) -> Option<i32> {
    Command::new(env!("CARGO_BIN_EXE_iris"))
        .current_dir(directory)
        .args(args)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .status()
        .unwrap()
        .code()
}

/// A run of the conformance suite in `iris-conformance/tests/fixtures/NAME`.
fn conformance(name: &str) -> [String; 5] {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../iris-conformance/tests");
    [
        "conformance".into(),
        format!("python3 '{}'", tests.join("canned-driver.py").display()),
        tests.join("fixtures").join(name).display().to_string(),
        "--version".into(),
        "0.1".into(),
    ]
}

#[test]
fn a_result_that_cannot_be_written_is_a_failure() {
    let directory = files();
    for args in [
        &["check", "v.iris"][..],
        &["read", "v.iris", "v.txt"],
        &["read", "v.iris", "v.txt", "--json"],
        &["read", "v.iris", "v.txt", "--dzn"],
        &["read", "v.iris", "v.txt", "--all"],
        &["list", "v.iris", "v.txt"],
        &["list", "v.iris", "v.txt", "--json"],
        &["fmt", "wide.iris", "--diff"],
        &["fmt", "wide.iris", "--diff", "--check"],
        &["gen", "--lang", "rust", "v.iris"],
        &["gen", "builder", "--lang", "rust", "v.iris"],
        &["completions", "bash"],
    ] {
        let run = |stdout, stderr| status(directory.path(), args, stdout, stderr);
        assert_eq!(
            run(closed_pipe().into(), Stdio::null()),
            Some(1),
            "{args:?}"
        );
        assert_eq!(
            run(closed_pipe().into(), closed_pipe().into()),
            Some(1),
            "{args:?}"
        );
    }
    // Statuses 0 and 1 of `iris conformance` are the report's result, and a
    // run without a report has none.
    let args = conformance("passing");
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let run = |stdout| status(directory.path(), &args, stdout, Stdio::null());
    assert_eq!(run(Stdio::null()), Some(0));
    assert_eq!(run(closed_pipe().into()), Some(2));
}

#[test]
fn a_diagnostic_that_cannot_be_written_keeps_the_status() {
    let directory = files();
    let missing = conformance("no-such-suite");
    let missing: Vec<_> = missing.iter().map(String::as_str).collect();
    for (args, expected) in [
        (&["check", "bad.iris"][..], 1),
        (&["check", "bad.iris", "--error-format", "json"], 1),
        (&["check", "deep.iris"], 1),
        (&["check", "missing.iris"], 1),
        (&["read", "v.iris", "bad.txt"], 1),
        (&["list", "v.iris", "bad.txt"], 1),
        (&["gen", "--lang", "rust", "bad.iris"], 1),
        (&["fmt", "missing.iris"], 1),
        (&["fmt", "--check", "wide.iris"], 1),
        (&["man-pages", "page"], 1),
        (&["read", "-", "-"], 2),
        (&["read", "a", "b", "--param", "n=1", "--param", "n=2"], 2),
        (&["fmt", "-", "v.iris"], 2),
        (&["read"], 2),
        (&["unknown"], 2),
        (&missing, 2),
    ] {
        for stderr in [Stdio::null(), closed_pipe().into()] {
            let actual = status(directory.path(), args, Stdio::null(), stderr);
            assert_eq!(actual, Some(expected), "{args:?}");
        }
    }
}

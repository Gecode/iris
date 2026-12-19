//! Every command names the file it cannot read: a missing file, and a
//! directory given where a file belongs, which no platform reads as a file.
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn iris(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_iris"))
        .args(args)
        .current_dir(repository())
        .output()
        .unwrap()
}

const SPEC: &str = "conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris";
const INPUT: &str = "formats/dimacs-cnf/cases/literal-out-of-range/input.txt";
const MISSING: &str = "formats/no-such-file.txt";
const DIRECTORY: &str = "formats";

/// Runs `args` and checks that it fails with a message that names `path`.
fn fails_naming(args: &[&str], path: &str) {
    let output = iris(args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
    assert!(
        stderr.contains(path),
        "{args:?}: {stderr:?} does not name {path}"
    );
}

#[test]
fn spec_files() {
    for path in [MISSING, DIRECTORY] {
        fails_naming(&["check", path], path);
        fails_naming(&["read", path, INPUT], path);
        fails_naming(&["list", path, INPUT], path);
        fails_naming(&["gen", "--lang", "rust", path], path);
        fails_naming(&["gen", "builder", "--lang", "rust", path], path);
    }
}

#[test]
fn input_files() {
    for path in [MISSING, DIRECTORY] {
        fails_naming(&["read", SPEC, path], path);
        fails_naming(&["read", SPEC, path, "--json"], path);
        fails_naming(&["list", SPEC, path], path);
    }
}

#[test]
fn library_files() {
    for path in [MISSING, DIRECTORY] {
        fails_naming(&["check", SPEC, "--library", path], path);
        fails_naming(&["read", SPEC, INPUT, "--library", path], path);
        fails_naming(&["list", SPEC, INPUT, "--library", path], path);
        fails_naming(&["gen", "--lang", "rust", SPEC, "--library", path], path);
        fails_naming(
            &["gen", "builder", "--lang", "rust", SPEC, "--library", path],
            path,
        );
    }
}

#[test]
fn fmt_operands() {
    fails_naming(&["fmt", "--check", MISSING], MISSING);
}

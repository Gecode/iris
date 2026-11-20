//! The operand `-` reads a reader spec or an input from standard input, at most
//! once per command. Diagnostics and output name it `<stdin>`, or the path that
//! `--stdin-filepath` gives.
use serde_json::Value;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
/// Runs `iris` from the repository root with `stdin` on its standard input.
fn iris(args: &[&str], stdin: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_iris"))
        .args(args)
        .current_dir(repository())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The command may fail before it reads, which closes the pipe early.
    let _ = child.stdin.take().unwrap().write_all(stdin);
    child.wait_with_output().unwrap()
}
fn read(path: &str) -> Vec<u8> {
    std::fs::read(repository().join(path)).unwrap()
}
/// Runs `args` and returns its standard output, which must be a success.
fn succeeds(args: &[&str], stdin: &[u8]) -> String {
    let output = iris(args, stdin);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {stderr}");
    assert!(stderr.is_empty(), "{args:?}: {stderr}");
    String::from_utf8(output.stdout).unwrap()
}

const DIMACS: &str = "formats/dimacs-cnf/dimacs-cnf.iris";
const DIMACS_INPUT: &str = "formats/dimacs-cnf/cases/three-variables/input.txt";
const OUT_OF_RANGE: &str = "formats/dimacs-cnf/cases/literal-out-of-range/input.txt";
const JOBSHOP: &str = "formats/jobshop/jobshop.iris";
const OR_LIBRARY: &str = "formats/jobshop/cases/or-library/input.txt";

#[test]
fn check_reads_the_spec_from_standard_input() {
    let spec = read(DIMACS);
    assert_eq!(
        succeeds(&["check", "-"], &spec),
        "<stdin>: ok (format dimacs-cnf)\n"
    );
    assert_eq!(
        succeeds(&["check", "-", "--stdin-filepath", "a/b.iris"], &spec),
        "a/b.iris: ok (format dimacs-cnf)\n"
    );
}

#[test]
fn read_and_list_take_the_spec_or_one_input_from_standard_input() {
    for command in ["read", "list"] {
        for mode in [&[][..], &["--json"], &["--dzn"]] {
            if command == "list" && mode == ["--json"] {
                continue;
            }
            let from_files = succeeds(&[&[command, JOBSHOP, OR_LIBRARY][..], mode].concat(), b"");
            let spec_on_stdin = succeeds(
                &[
                    &[command, "-", OR_LIBRARY, "--stdin-filepath", JOBSHOP][..],
                    mode,
                ]
                .concat(),
                &read(JOBSHOP),
            );
            let input_on_stdin = succeeds(
                &[
                    &[command, JOBSHOP, "-", "--stdin-filepath", OR_LIBRARY][..],
                    mode,
                ]
                .concat(),
                &read(OR_LIBRARY),
            );
            assert_eq!(spec_on_stdin, from_files, "{command} {mode:?}");
            assert_eq!(input_on_stdin, from_files, "{command} {mode:?}");
        }
    }
}

#[test]
fn summaries_and_listings_name_standard_input() {
    let summary = succeeds(&["read", DIMACS, DIMACS_INPUT, "-"], &read(DIMACS_INPUT));
    assert!(summary.starts_with(&format!("{DIMACS_INPUT} [dimacs-cnf]\n")));
    assert!(summary.contains("\n<stdin> [dimacs-cnf]\n"), "{summary}");
    let listing = succeeds(&["list", JOBSHOP, "-"], &read(OR_LIBRARY));
    assert!(listing.starts_with("<stdin>: 1 instance\n"), "{listing}");
}

#[test]
fn gen_reads_the_spec_from_standard_input() {
    for args in [
        &["gen", "--lang", "java"][..],
        &["gen", "--lang", "cpp"],
        &["gen", "builder", "--lang", "rust"],
    ] {
        let from_file = succeeds(&[args, &[JOBSHOP]].concat(), b"");
        let named = succeeds(
            &[args, &["-", "--stdin-filepath", JOBSHOP]].concat(),
            &read(JOBSHOP),
        );
        assert_eq!(named, from_file, "{args:?}");
    }
    // Without a name, a view is named after standard input.
    let view = succeeds(&["gen", "--lang", "java", "-"], &read(JOBSHOP));
    assert!(view.contains("public final class Stdin {"), "{view}");
}

#[test]
fn errors_name_standard_input_in_text_and_json() {
    let output = iris(&["read", DIMACS, "-"], &read(OUT_OF_RANGE));
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("<stdin>:2:3: "), "{stderr}");
    assert!(stderr.contains("\n     2 | 1 4 0\n"), "{stderr}");

    let output = iris(
        &["read", "-", OUT_OF_RANGE, "--error-format", "json"],
        &read(DIMACS),
    );
    assert_eq!(output.status.code(), Some(1));
    let document: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(document["spec_location"]["origin"], "<stdin>");
    assert_eq!(document["input_location"]["origin"], OUT_OF_RANGE);

    let output = iris(
        &["read", DIMACS, "-", "--error-format", "json"],
        &read(OUT_OF_RANGE),
    );
    let document: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(document["spec_location"]["origin"], DIMACS);
    assert_eq!(document["input_location"]["origin"], "<stdin>");
}

#[test]
fn standard_input_is_read_at_most_once() {
    let once = "standard input can be read only once, so at most one operand may be -";
    for (args, message) in [
        (&["read", "-", "-"][..], once),
        (&["read", DIMACS, "-", "-", "--json"], once),
        (&["read", DIMACS, "-", DIMACS_INPUT, "-"], once),
        (&["list", "-", "-"], once),
        (&["list", JOBSHOP, "-", "-"], once),
    ] {
        usage_error(args, &format!("iris {}: {message}\n", args[0]));
    }
}

#[test]
fn stdin_filepath_requires_the_operand() {
    let message = "--stdin-filepath requires the operand -";
    for args in [
        &["check", DIMACS, "--stdin-filepath", "x.iris"][..],
        &["read", DIMACS, DIMACS_INPUT, "--stdin-filepath", "x"],
        &["list", JOBSHOP, OR_LIBRARY, "--stdin-filepath", "x"],
        &["gen", "--lang", "rust", JOBSHOP, "--stdin-filepath", "x"],
        &[
            "gen",
            "builder",
            "--lang",
            "rust",
            JOBSHOP,
            "--stdin-filepath",
            "x",
        ],
    ] {
        usage_error(args, &format!("iris {}: {message}\n", args[0]));
    }
}

/// Checks that `args` is a usage error that prints `message` and reads nothing.
fn usage_error(args: &[&str], message: &str) {
    let output = iris(args, &read(DIMACS_INPUT));
    assert_eq!(output.status.code(), Some(2), "{args:?}");
    assert!(output.stdout.is_empty(), "{args:?}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), message, "{args:?}");
}

#[test]
fn a_file_named_dash_is_reached_through_a_path() {
    let scratch = tempfile::tempdir().unwrap();
    std::fs::write(scratch.path().join("-"), read(DIMACS)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_iris"))
        .args(["check", "./-"])
        .current_dir(scratch.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "./-: ok (format dimacs-cnf)\n"
    );
}

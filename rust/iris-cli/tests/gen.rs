//! `iris gen` and `iris gen builder` in the six languages, against the
//! recordings in `fixtures`. The builder round trips and view checks of
//! `gecode-iris` compile and run the output for the recorded specs. Run with
//! `IRIS_BLESS=1` to write the recordings after a change to a generator.
use std::{
    io::Write,
    path::{Path, PathBuf},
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

/// The languages, each with the extensions of its builders and its views.
const LANGUAGES: [(&str, &str, &str); 6] = [
    ("rust", "rs", "rs"),
    ("python", "py", "py"),
    ("typescript", "ts", "ts"),
    ("cpp", "cpp", "hpp"),
    ("java", "java", "java"),
    ("kotlin", "kt", "kt"),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What `iris` prints with `args`, which must succeed without a diagnostic.
fn printed(args: &[&str], input: &[u8]) -> String {
    let output = iris(args, input);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
    assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// The builder program and the views of three reader specs in every
/// language: the opening job shop, WCNF with nested choices, bigints and
/// computed fields, and a short reader with a library constant and a parameter.
#[test]
fn the_recordings_are_current() {
    let bless = std::env::var_os("IRIS_BLESS").is_some_and(|value| value == "1");
    let examples = repository().join("conformance/cases/1.0/spec-examples");
    let limit = examples.join("operations--library-limit");
    let gecode = limit
        .join("library-0.iris-library")
        .to_string_lossy()
        .into_owned();
    let mut stale = Vec::new();
    for (name, spec, options) in [
        (
            "jobshop",
            examples.join("README--opening-jobshop/spec.iris"),
            &[][..],
        ),
        ("wcnf", repository().join("formats/wcnf/wcnf.iris"), &[]),
        ("limit", limit.join("spec.iris"), &["--library", &gecode]),
    ] {
        let spec = std::fs::read(spec).unwrap();
        let file = format!("{name}.iris");
        for (language, program, view) in LANGUAGES {
            for (kind, subcommand, extension) in [
                ("builder", &["gen", "builder"][..], program),
                ("view", &["gen"], view),
            ] {
                let input = ["--lang", language, "-", "--stdin-filepath", &file];
                let actual = printed(&[subcommand, &input, options].concat(), &spec);
                let recording = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures")
                    .join(format!("{name}-{kind}.{extension}"));
                if bless {
                    std::fs::write(&recording, &actual).unwrap();
                } else if std::fs::read_to_string(&recording).ok().as_ref() != Some(&actual) {
                    stale.push(recording);
                }
            }
        }
    }
    assert!(stale.is_empty(), "write with IRIS_BLESS=1: {stale:#?}");
}

/// Every format generates in every language, and a builder program does not
/// depend on where its spec comes from.
#[test]
fn every_format_generates_in_every_language() {
    let mut specs = 0;
    for entry in std::fs::read_dir(repository().join("formats")).unwrap() {
        let directory = entry.unwrap().path();
        let name = directory.file_name().unwrap().to_string_lossy();
        let path = directory.join(format!("{name}.iris"));
        let Ok(source) = std::fs::read(&path) else {
            continue;
        };
        specs += 1;
        let path = path.to_str().unwrap();
        for (language, _, _) in LANGUAGES {
            let view = printed(&["gen", "--lang", language, path], b"");
            // The file's name, not its directory, names a view.
            let file = format!("elsewhere/{name}.iris");
            let named = ["gen", "--lang", language, "-", "--stdin-filepath", &file];
            assert_eq!(view, printed(&named, &source), "{language} {path}");
            let builder = printed(&["gen", "builder", "--lang", language, path], b"");
            let piped = printed(&["gen", "builder", "--lang", language, "-"], &source);
            assert_eq!(builder, piped, "{language} {path}");
        }
    }
    assert_eq!(specs, 13);
}

/// The errors of a generation: its spec's, with the text of `iris check`,
/// a limit, and a request without a language or a spec.
#[test]
fn every_language_reports_the_errors_of_its_spec() {
    let invalid = b"rows: [n] int";
    let checked = iris(&["check", "-"], invalid);
    assert_eq!(checked.status.code(), Some(1));
    for (language, _, _) in LANGUAGES {
        for command in [&["gen"][..], &["gen", "builder"]] {
            let run = |options: &[&str], input: &[u8]| {
                let output = iris(&[command, &["--lang", language], options].concat(), input);
                assert!(output.stdout.is_empty(), "{language}: {output:?}");
                assert!(!output.stderr.is_empty(), "{language}: {output:?}");
                output
            };
            let failed = run(&["-"], invalid);
            assert_eq!(failed.status.code(), Some(1), "{language}");
            assert_eq!(failed.stderr, checked.stderr, "{language}");
            let limited = run(&["-", "--max-file-bytes", "3"], b"n: int");
            assert_eq!(limited.status.code(), Some(1), "{language}");
            assert_eq!(run(&[], b"").status.code(), Some(2), "{language}");
        }
    }
    for args in [
        &["gen", "spec.iris"][..],
        &["gen", "builder", "spec.iris"],
        &["gen", "--lang", "go", "spec.iris"],
        &["gen", "builder", "--lang", "go", "spec.iris"],
        &["gen"],
        &[
            "gen",
            "--lang",
            "rust",
            "spec.iris",
            "--error-format",
            "json",
        ],
    ] {
        let output = iris(args, b"");
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
    }
}

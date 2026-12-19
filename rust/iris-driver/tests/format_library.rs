//! The format library in `formats/` is a 1.0 suite of thirteen readers. Each
//! reader is the reader of its `spec/1.0/formats.md` example, so a format
//! cannot be lost, added or left without cases unnoticed, and every case
//! passes with the Rust reader. The negative tests run the same checks on
//! altered copies, so a job that drops a format cannot pass.
use gecode_iris_conformance::{RunOptions, case};
use gecode_iris_syntax::{FormatOptions, LanguageVersion, format};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

/// Each format's directory and the name of its example in `formats.md`.
const FORMATS: [(&str, &str); 13] = [
    ("binpack", "binpack"),
    ("cvrplib", "cvrplib"),
    ("dimacs-cnf", "cnf"),
    ("dimacs-col", "col"),
    ("jobshop", "jobshop"),
    ("nonogram", "nonogram"),
    ("psplib", "psplib"),
    ("qaplib", "qaplib"),
    ("sudoku", "sudoku"),
    ("taillard", "taillard"),
    ("tsplib", "tsplib"),
    ("tsptw", "tsptw"),
    ("wcnf", "wcnf"),
];

/// The cases of the format library.
const FORMAT_CASES: usize = 52;

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The number of cases in the format library at `formats`, or every way in
/// which it differs from the thirteen readers of the Specification.
fn check_library(formats: &Path) -> Result<usize, Vec<String>> {
    let repository = repository();
    let mut problems = Vec::new();
    let manifest = fs::read(formats.join("suite.toml")).unwrap_or_default();
    if manifest != fs::read(repository.join("conformance/cases/1.0/suite.toml")).unwrap() {
        problems.push("formats/suite.toml differs from the 1.0 suite manifest".to_owned());
    } else if let Err(error) = case::discover_for_version(&[formats.to_owned()], "1.0", None) {
        problems.push(error);
    }
    let mut names: Vec<String> = fs::read_dir(formats)
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.file_type().unwrap().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let expected: Vec<_> = FORMATS.iter().map(|(name, _)| *name).collect();
    if names != expected {
        problems.push(format!("formats {names:?}, expected {expected:?}"));
    }
    let mut total = 0;
    for (name, example) in FORMATS {
        let directory = formats.join(name);
        if !directory.is_dir() {
            continue;
        }
        if !directory.join("README.md").is_file() {
            problems.push(format!("{name} has no README.md"));
        }
        let reader = format!("{name}.iris");
        match fs::read(directory.join(&reader)) {
            Ok(source) => problems.extend(compare_with_example(name, example, &source)),
            Err(error) => problems.push(format!("{name}/{reader}: {error}")),
        }
        // Discovery fails on a directory without cases.
        let cases = match case::discover(&[directory.join("cases")], None) {
            Ok(cases) => cases,
            Err(error) => {
                problems.push(format!("{name}: {error}"));
                continue;
            }
        };
        for path in &cases {
            let spec = path.join("spec.iris");
            let target = Path::new("../..").join(&reader);
            if !fs::read_link(&spec).is_ok_and(|link| link.components().eq(target.components())) {
                problems.push(format!(
                    "{} is not a symbolic link to {}",
                    spec.display(),
                    target.display()
                ));
            }
        }
        total += cases.len();
    }
    if total != FORMAT_CASES {
        problems.push(format!("{total} format cases, expected {FORMAT_CASES}"));
    }
    if problems.is_empty() {
        Ok(total)
    } else {
        Err(problems)
    }
}

/// The problems of a format reader that is not the reader of its example in
/// `formats.md`: the example's text or that text formatted by `iris fmt`.
fn compare_with_example(name: &str, example: &str, source: &[u8]) -> Option<String> {
    let path = repository()
        .join("conformance/cases/1.0/spec-examples")
        .join(format!("formats--format-{example}/spec.iris"));
    let example = fs::read(path).unwrap();
    let formatted = format_spec(&example);
    (source != example && source != formatted.as_bytes()).then(|| {
        format!("{name}/{name}.iris is neither the formats.md example nor its formatted text")
    })
}

fn format_spec(source: &[u8]) -> String {
    format(
        source,
        "reader",
        LanguageVersion::SUPPORTED,
        FormatOptions::default(),
    )
    .unwrap()
}

#[test]
fn the_library_has_thirteen_specification_readers_and_every_case_passes() {
    let formats = repository().join("formats");
    let total = check_library(&formats).unwrap_or_else(|problems| panic!("{problems:#?}"));
    let report = gecode_iris_conformance::run(&RunOptions {
        driver: format!("\"{}\"", env!("CARGO_BIN_EXE_iris-driver")),
        driver_id: None,
        roots: vec![formats],
        filter: None,
        skip: Vec::new(),
        version: "1.0".into(),
        timeout: Duration::from_secs(30),
    })
    .unwrap();
    println!("Format library: formats={} cases={total}", FORMATS.len());
    assert_eq!(report.cases.len(), FORMAT_CASES);
    assert_eq!(report.exit_code(), 0, "{}", report.render());
}

/// Only the formatter may move a reader away from its example's text.
#[test]
fn a_reader_differs_from_its_example_only_by_formatting() {
    for (name, example) in FORMATS {
        let source = fs::read(repository().join(format!("formats/{name}/{name}.iris"))).unwrap();
        assert_eq!(compare_with_example(name, example, &source), None);
        let changed = [source.as_slice(), b"check true \"extra\"\n"].concat();
        assert!(compare_with_example(name, example, &changed).is_some());
    }
}

/// A copy of the format library that a test can change.
fn library_copy() -> tempfile::TempDir {
    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
            let (source, target) = (entry.path(), to.join(entry.file_name()));
            let kind = entry.file_type().unwrap();
            if kind.is_symlink() {
                let link = fs::read_link(&source).unwrap();
                #[cfg(unix)]
                std::os::unix::fs::symlink(link, &target).unwrap();
                #[cfg(windows)]
                std::os::windows::fs::symlink_file(link, &target).unwrap();
            } else if kind.is_dir() {
                copy_tree(&source, &target);
            } else {
                fs::copy(&source, &target).unwrap();
            }
        }
    }
    let scratch = tempfile::tempdir().unwrap();
    copy_tree(&repository().join("formats"), scratch.path());
    scratch
}

fn problems_of(formats: &Path) -> String {
    check_library(formats).unwrap_err().join("\n")
}

#[test]
fn the_unchanged_copy_passes() {
    let scratch = library_copy();
    assert_eq!(check_library(scratch.path()), Ok(FORMAT_CASES));
}

#[test]
fn a_missing_format_fails() {
    let scratch = library_copy();
    fs::remove_dir_all(scratch.path().join("tsptw")).unwrap();
    let problems = problems_of(scratch.path());
    assert!(problems.contains("expected [\"binpack\""), "{problems}");
    assert!(problems.contains("format cases, expected 52"), "{problems}");
}

#[test]
fn an_extra_format_fails() {
    let scratch = library_copy();
    fs::create_dir(scratch.path().join("extra")).unwrap();
    let problems = problems_of(scratch.path());
    assert!(problems.contains("\"extra\""), "{problems}");
}

#[test]
fn a_removed_case_fails() {
    let scratch = library_copy();
    fs::remove_dir_all(scratch.path().join("sudoku/cases/bad-box-size")).unwrap();
    let problems = problems_of(scratch.path());
    assert!(
        problems.contains("51 format cases, expected 52"),
        "{problems}"
    );
}

#[test]
fn an_old_manifest_fails() {
    let scratch = library_copy();
    fs::write(
        scratch.path().join("suite.toml"),
        "language = \"0.1\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let problems = problems_of(scratch.path());
    assert!(
        problems.contains("formats/suite.toml differs from the 1.0 suite manifest"),
        "{problems}"
    );
}

#[test]
fn a_format_without_cases_fails() {
    let scratch = library_copy();
    let cases = scratch.path().join("qaplib/cases");
    fs::remove_dir_all(&cases).unwrap();
    fs::create_dir(&cases).unwrap();
    let problems = problems_of(scratch.path());
    assert!(
        problems.contains("qaplib: zero selected cases"),
        "{problems}"
    );
}

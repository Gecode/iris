//! The C++ reader accepts what the formatter writes. The test formats every
//! reader spec of the repository that the Rust reader accepts at each width
//! from 20 to 100 and gives each distinct text to the C++ driver that
//! `IRIS_CPP_DRIVER` names; `ctest` runs it as `formatted-specs`.
use gecode_iris_conformance::case::Case;
use gecode_iris_core::{Library, Spec};
use gecode_iris_syntax::{FormatOptions, LanguageVersion, format};
use std::{
    collections::BTreeMap,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

const WIDTHS: RangeInclusive<usize> = 20..=100;
const ROOTS: [&str; 4] = [
    "conformance/cases/1.0",
    "formats",
    "rust/iris-syntax/tests/fixtures/format",
    "skill/evals/tasks",
];

struct Text {
    /// The spec and the least width that gives this text.
    name: String,
    text: String,
    libraries: Vec<PathBuf>,
}

fn iris_files(directory: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            iris_files(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "iris")
        {
            files.push(path);
        }
    }
}

fn accepts(source: &[u8], libraries: &[PathBuf]) -> bool {
    let libraries: Result<Vec<_>, _> = libraries
        .iter()
        .map(|path| Library::parse(&std::fs::read(path).unwrap(), "library"))
        .collect();
    libraries
        .is_ok_and(|libraries| Spec::parse_with_libraries(source, "spec.iris", &libraries).is_ok())
}

#[test]
#[ignore = "needs the C++ driver in IRIS_CPP_DRIVER"]
fn cpp_reads_what_the_formatter_writes() {
    let driver = std::env::var_os("IRIS_CPP_DRIVER").expect("IRIS_CPP_DRIVER names the driver");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let mut files = Vec::new();
    for root in ROOTS {
        iris_files(&repo.join(root), &mut files);
    }
    files.sort();

    let mut specs = 0;
    let mut texts = Vec::new();
    for file in &files {
        let source = std::fs::read(file).unwrap();
        let directory = file.parent().unwrap();
        let libraries = if directory.join("case.toml").is_file() {
            Case::load(directory, "1.0").unwrap().libraries
        } else {
            Vec::new()
        };
        if !accepts(&source, &libraries) {
            continue;
        }
        specs += 1;
        let mut distinct = BTreeMap::new();
        for line_width in WIDTHS {
            let options = FormatOptions { line_width };
            let text = format(&source, "spec.iris", LanguageVersion::V1_0, options).unwrap();
            distinct.entry(text).or_insert(line_width);
        }
        for (text, width) in distinct {
            let name = format!(
                "{} at width {width}",
                file.strip_prefix(&repo).unwrap().display()
            );
            assert!(
                accepts(text.as_bytes(), &libraries),
                "Rust rejects {name}:\n{text}"
            );
            let libraries = libraries.clone();
            texts.push(Text {
                name,
                text,
                libraries,
            });
        }
    }
    assert!(specs > 0);

    let scratch = tempfile::tempdir().unwrap();
    let next = AtomicUsize::new(0);
    let run = |worker: usize| {
        let file = scratch.path().join(format!("{worker}.iris"));
        let mut rejected = Vec::new();
        while let Some(text) = texts.get(next.fetch_add(1, Ordering::Relaxed)) {
            std::fs::write(&file, &text.text).unwrap();
            let mut command = Command::new(&driver);
            command.arg("parse").arg(&file).args(["--version", "1.0"]);
            for library in &text.libraries {
                command.arg("--library").arg(library);
            }
            let output = command.output().unwrap();
            if !output.status.success() {
                rejected.push(format!(
                    "C++ rejects {}: {}\n{}",
                    text.name,
                    String::from_utf8_lossy(&output.stdout),
                    text.text
                ));
            }
        }
        rejected
    };
    let workers = std::thread::available_parallelism().map_or(2, |count| count.get().min(4));
    let rejected: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..workers)
            .map(|worker| {
                scope.spawn({
                    let run = &run;
                    move || run(worker)
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    assert!(
        rejected.is_empty(),
        "{} of {} texts are rejected; the first are\n{}",
        rejected.len(),
        texts.len(),
        rejected[..rejected.len().min(5)].join("\n")
    );
    println!(
        "Formatted specs: {specs} specs at widths {} to {}, {} distinct texts, all read by C++",
        WIDTHS.start(),
        WIDTHS.end(),
        texts.len()
    );
}

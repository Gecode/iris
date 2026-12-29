//! Sweeps name and literal lengths across the widths where `rustfmt` changes
//! its layout, and requires it to leave every generated program as it is.
//!
//! The programs of a batch are modules of one root file, so a worker runs
//! `rustfmt` once per batch. Each length is swept without gaps, because a width
//! that the backend gets wrong can be off by a single column.
//!
//! `rustfmt` lays out the body of a closure several times for each closure
//! around it, so a program of seven nested blocks takes it seconds. `split`
//! takes the blocks apart and keeps every line at its indentation, which takes
//! milliseconds. The deepest programs are checked split alone, and those of
//! depth 4 both whole and split. A split program also shows faults that a whole
//! one hides: `rustfmt` leaves a closure as it is when a line in it is too long.
use std::{
    fmt::Write as _,
    fs,
    num::NonZero,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use gecode_iris_gen::{Language, builder_code};
use gecode_iris_sema::analyze;
use gecode_iris_syntax::{LanguageVersion, parse};

mod layout_forms;

use layout_forms::{FORMS, nests, spec};

/// The nesting depths to sweep, each with a length past the widest line there.
/// A deep line reaches 100 columns before its call reaches 60, which takes other
/// rules than a shallow one. The deepest sweep is checked split alone.
const SWEEPS: &[(usize, usize)] = &[(0, 104), (4, 88), (7, 36)];
/// Characters whose width in `rustfmt` is not their length in bytes: one column
/// for two bytes, two for three, and a letter with a mark of no width.
const NON_ASCII_TEXT: &[&str] = &["å", "漢", "e\u{301}"];
/// Lengths of that text, whose escapes take at least seven columns a character.
const NON_ASCII_LENGTHS: &[usize] = &[1, 7, 8, 13, 14, 15];

fn builder(source: &str) -> String {
    let parsed = parse(source.as_bytes(), "sweep.iris", LanguageVersion::SUPPORTED)
        .unwrap_or_else(|error| panic!("{error}\n{source}"));
    let analysis = analyze(&parsed);
    builder_code(&parsed, &analysis, Language::Rust)
        .unwrap_or_else(|error| panic!("{error}\n{source}"))
}

/// Run `rustfmt --check` once over `programs`.
fn check(root: &Path, programs: &[PathBuf]) -> Output {
    let mut modules = String::new();
    for path in programs {
        let module = path.file_stem().unwrap().to_str().unwrap();
        writeln!(modules, "mod {module};").unwrap();
    }
    fs::write(root, modules).unwrap();
    Command::new("rustfmt")
        .args(["--check", "--edition", "2024"])
        .args(["--config", "reorder_modules=false"])
        .arg(root)
        .output()
        .expect("rustfmt runs")
}

fn fresh_directory(name: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory
}

/// A program of the sweep.
struct Program {
    module: String,
    source: String,
    depth: usize,
}

/// Every program of the sweep.
fn sweep() -> Vec<Program> {
    let mut programs = Vec::new();
    for (title, form) in FORMS {
        let title = title.replace('-', "_");
        for &(depth, longest) in SWEEPS {
            if depth > 0 && !nests(form) {
                continue;
            }
            for length in 1..=longest {
                programs.push(Program {
                    module: format!("{title}_{depth}_{length}"),
                    source: spec(form, &"n".repeat(length), &"t".repeat(length), depth),
                    depth,
                });
            }
        }
        if !form.contains("@t") {
            continue;
        }
        for (index, text) in NON_ASCII_TEXT.iter().enumerate() {
            for &length in NON_ASCII_LENGTHS {
                programs.push(Program {
                    module: format!("{title}_text{index}_{length}"),
                    source: spec(form, "n", &text.repeat(length), 0),
                    depth: 0,
                });
            }
        }
    }
    programs
}

const TAB: usize = 4;

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The number of lines in the closure body that starts at `lines[start]`, when
/// `split` can take it out: the line before it opens only that closure, it
/// starts with a `let`, and `});` closes it at the indentation of its opening.
fn body_length(lines: &[&str], start: usize) -> Option<usize> {
    let open = lines[start - 1];
    let first = lines.get(start)?;
    if !open.ends_with(".block(|s| {")
        || open.matches('{').count() != 1
        || !first.trim_start().starts_with("let ")
        || indentation(first) != indentation(open) + TAB
    {
        return None;
    }
    let length = lines[start..]
        .iter()
        .position(|line| indentation(line) <= indentation(open))?;
    let close = lines[start + length];
    (indentation(close) == indentation(open) && close.trim_start() == "});").then_some(length)
}

/// `code` with the closure bodies of its blocks taken apart, and the number of
/// bodies taken out.
///
/// A body moves to a function of its own, in as many modules as keep its
/// indentation. As many short lines take its place, because `rustfmt` counts
/// the lines of a closure when it lays out the call around it. `rustfmt` lays
/// out the statements of a body by their indentation alone, so every line of
/// the program keeps the layout it had.
fn split(code: &str) -> (String, usize) {
    let mut out = String::new();
    let mut bodies: Vec<Vec<&str>> = vec![code.lines().collect()];
    let mut next = 0;
    while next < bodies.len() {
        let lines = bodies[next].clone();
        // The program itself stands at the root of the file.
        let modules = (next > 0).then(|| indentation(lines[0]) / TAB - 1);
        if let Some(modules) = modules {
            for level in 0..modules {
                writeln!(out, "{:1$}mod level {{", "", level * TAB).unwrap();
            }
            writeln!(out, "{:1$}fn body() {{", "", modules * TAB).unwrap();
        }
        let mut index = 0;
        while index < lines.len() {
            writeln!(out, "{}", lines[index]).unwrap();
            index += 1;
            if let Some(length) = body_length(&lines, index) {
                let indent = indentation(lines[index]);
                for _ in 1..length {
                    writeln!(out, "{:indent$}s.nested();", "").unwrap();
                }
                writeln!(out, "{:indent$}s", "").unwrap();
                bodies.push(lines[index..index + length].to_vec());
                index += length;
            }
        }
        for level in (0..=modules.unwrap_or(0)).rev().filter(|_| next > 0) {
            writeln!(out, "{:1$}}}", "", level * TAB).unwrap();
        }
        next += 1;
    }
    (out, bodies.len() - 1)
}

/// What one run of `rustfmt` said, and what it checked.
struct Checked {
    output: Output,
    whole: usize,
    split: usize,
}

/// Generate a batch of programs and check them with one run of `rustfmt`.
fn check_batch(directory: &Path, index: usize, batch: &[Program]) -> Checked {
    let deepest = SWEEPS.iter().map(|&(depth, _)| depth).max().unwrap();
    let mut paths = Vec::new();
    let mut write = |module: String, code: &str| {
        let path = directory.join(format!("{module}.rs"));
        fs::write(&path, code).unwrap();
        paths.push(path);
    };
    let (mut whole, mut split) = (0, 0);
    for program in batch {
        let (module, depth) = (&program.module, program.depth);
        let code = builder(&program.source);
        // Only ASCII has a length that is its width in `rustfmt`.
        assert!(code.is_ascii(), "{}\n{code}", program.source);
        let (parts, bodies) = self::split(&code);
        // The innermost body stays in place when it has no `let`.
        let splits = depth > 0 && bodies + 1 >= depth;
        if splits {
            write(format!("{module}_split"), &parts);
            split += 1;
        }
        if depth < deepest || !splits {
            write(module.clone(), &code);
            whole += 1;
        }
    }
    let output = check(&directory.join(format!("batch_{index}.rs")), &paths);
    Checked {
        output,
        whole,
        split,
    }
}

/// The programs that one run of `rustfmt` checks: enough to make its start
/// cheap, and few enough to spread the work evenly.
const BATCH: usize = 64;

#[test]
fn rustfmt_leaves_every_width_as_generated() {
    let directory = fresh_directory("layout-sweep");
    let programs = sweep();
    let workers = thread::available_parallelism().map_or(1, NonZero::get);
    let batches: Vec<_> = programs.chunks(BATCH).collect();
    let next = AtomicUsize::new(0);
    let work = || {
        let mut checked = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(batch) = batches.get(index) else {
                return checked;
            };
            checked.push(check_batch(&directory, index, batch));
        }
    };
    let checked: Vec<Checked> = thread::scope(|scope| {
        let handles: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        let joined = handles.into_iter();
        joined.flat_map(|handle| handle.join().unwrap()).collect()
    });
    assert_eq!(checked.len(), batches.len());

    let failed: Vec<&Output> = checked
        .iter()
        .map(|batch| &batch.output)
        .filter(|output| !output.status.success())
        .collect();
    let mut failures = String::new();
    for output in &failed {
        failures.push_str(&String::from_utf8_lossy(&output.stdout));
        failures.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    let different = failures.matches("Diff in ").count();
    let whole: usize = checked.iter().map(|batch| batch.whole).sum();
    let split: usize = checked.iter().map(|batch| batch.split).sum();
    println!(
        "Layout sweep: {} forms, {} programs ({whole} checked whole, {split} split), \
         {different} differences",
        FORMS.len(),
        programs.len()
    );
    let shown: String = failures.lines().take(60).collect::<Vec<_>>().join("\n");
    assert!(
        failed.is_empty(),
        "{} batches failed, {different} differences:\n{shown}",
        failed.len()
    );
    let nested = programs.iter().filter(|program| program.depth > 0).count();
    assert_eq!(split, nested, "a nested program did not split");
}

/// A sweep that follows no module would pass whatever the backend does.
#[test]
fn a_batch_reports_a_program_that_rustfmt_would_change() {
    let directory = fresh_directory("layout-control");
    let (good, bad) = (directory.join("good.rs"), directory.join("bad.rs"));
    fs::write(&good, "pub fn f() {}\n").unwrap();
    fs::write(&bad, "pub fn  f() {}\n").unwrap();
    let root = directory.join("batch.rs");
    assert!(check(&root, std::slice::from_ref(&good)).status.success());
    assert!(!check(&root, &[good, bad]).status.success());
}

/// A fault in the opening of a block or in the innermost statement, at any
/// depth, shows in the split program.
#[test]
fn a_split_program_reports_a_fault_at_every_depth() {
    let directory = fresh_directory("layout-split-control");
    let (depth, _) = *SWEEPS.last().unwrap();
    let code = builder(&spec("@n: int\nx: [@n] int\n", "name", "", depth));
    let faulty = |marker: String| {
        let line = code.lines().find(|line| line.contains(&marker)).unwrap();
        let (pattern, value) = line.split_once(" = ").unwrap();
        let indent = indentation(line) + TAB;
        let broken = format!("{pattern} =\n{:indent$}{value}", "");
        let (parts, bodies) = split(&code.replacen(line, &broken, 1));
        assert!(bodies + 1 >= depth, "{marker} hides a block");
        parts
    };
    let mut paths = vec![directory.join("sound.rs")];
    fs::write(&paths[0], split(&code).0).unwrap();
    let blocks = (0..depth).map(|level| format!("b{level}"));
    for name in blocks.chain(["name".to_owned()]) {
        let path = directory.join(format!("fault_{name}.rs"));
        fs::write(&path, faulty(format!("field({name:?})"))).unwrap();
        paths.push(path);
    }
    let output = check(&directory.join("batch.rs"), &paths);
    let report = String::from_utf8_lossy(&output.stdout);
    let reported = |path: &PathBuf| {
        let name = path.file_name().unwrap().to_str().unwrap();
        report
            .lines()
            .any(|line| line.starts_with("Diff in ") && line.contains(name))
    };
    assert!(!reported(&paths[0]), "{report}");
    for path in &paths[1..] {
        assert!(reported(path), "{} passed:\n{report}", path.display());
    }
}

//! The hand-written builders in `examples/`, one per format in `formats/`.
//!
//! Every case of a format is read through its builder's spec and judged as
//! the conformance runner judges a driver, with the same case loading,
//! parameters, selectors and outcome decoding. Only the positions in the spec
//! are left out, since the builder lays its text out in its own way. In their
//! place, every error that has a position in the spec must name a call site in
//! the example, and every built spec must have the syntax tree of the format's
//! own file. Each example also prints its `.out` recording, which the Rust
//! guide on the site shows.
use gecode_iris::{Error, Failure, ReadOptions, Spec};
use gecode_iris_cli::protocol::{parse_params, parse_selector};
use gecode_iris_conformance::canonical::Outcome;
use gecode_iris_conformance::case::{self, Case, Operation};
use gecode_iris_conformance::compare::compare_1_0;
use round_trip::{judge, outcome, repository};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

mod round_trip;

// Each example is a program; its `main` is unused here.
#[allow(dead_code)]
#[path = "../examples/binpack.rs"]
mod binpack;
#[allow(dead_code)]
#[path = "../examples/cvrplib.rs"]
mod cvrplib;
#[allow(dead_code)]
#[path = "../examples/dimacs_cnf.rs"]
mod dimacs_cnf;
#[allow(dead_code)]
#[path = "../examples/dimacs_col.rs"]
mod dimacs_col;
#[allow(dead_code)]
#[path = "../examples/jobshop.rs"]
mod jobshop;
#[allow(dead_code)]
#[path = "../examples/nonogram.rs"]
mod nonogram;
#[allow(dead_code)]
#[path = "../examples/psplib.rs"]
mod psplib;
#[allow(dead_code)]
#[path = "../examples/qaplib.rs"]
mod qaplib;
#[allow(dead_code)]
#[path = "../examples/sudoku.rs"]
mod sudoku;
#[allow(dead_code)]
#[path = "../examples/taillard.rs"]
mod taillard;
#[allow(dead_code)]
#[path = "../examples/tsplib.rs"]
mod tsplib;
#[allow(dead_code)]
#[path = "../examples/tsptw.rs"]
mod tsptw;
#[allow(dead_code)]
#[path = "../examples/wcnf.rs"]
mod wcnf;

/// A format's directory, the spec its builder builds and the example that
/// holds the builder.
struct Built {
    format: &'static str,
    spec: Spec,
    example: &'static str,
}

fn built_specs() -> Vec<Built> {
    let built = |format, spec, example| Built {
        format,
        spec,
        example,
    };
    vec![
        built("binpack", binpack::binpack().unwrap().spec, "binpack"),
        built("cvrplib", cvrplib::cvrplib().unwrap().spec, "cvrplib"),
        built(
            "dimacs-cnf",
            dimacs_cnf::dimacs_cnf().unwrap().spec,
            "dimacs_cnf",
        ),
        built(
            "dimacs-col",
            dimacs_col::dimacs_col().unwrap().spec,
            "dimacs_col",
        ),
        built("jobshop", jobshop::jobshop().unwrap().spec, "jobshop"),
        built("nonogram", nonogram::nonogram().unwrap().spec, "nonogram"),
        built("psplib", psplib::psplib().unwrap().spec, "psplib"),
        built("qaplib", qaplib::qaplib().unwrap().spec, "qaplib"),
        built("sudoku", sudoku::sudoku().unwrap().spec, "sudoku"),
        built("taillard", taillard::taillard().unwrap().spec, "taillard"),
        built("tsplib", tsplib::tsplib().unwrap().spec, "tsplib"),
        built("tsptw", tsptw::tsptw().unwrap().spec, "tsptw"),
        built("wcnf", wcnf::wcnf().unwrap().spec, "wcnf"),
    ]
}

fn formats() -> PathBuf {
    repository().join("formats")
}

#[test]
fn every_case_of_every_format_reads_through_its_builder() {
    let specs = built_specs();
    let names: Vec<&str> = specs.iter().map(|built| built.format).collect();
    assert_eq!(names, format_directories(), "one builder per format");

    let mut failures = Vec::new();
    let (mut discovered, mut judged) = (0, 0);
    for built in &specs {
        let paths =
            case::discover_for_version(&[formats().join(built.format)], "1.0", None).unwrap();
        discovered += paths.len();
        assert!(paths.len() >= 2, "{}: too few cases", built.format);
        let (mut data, mut errors) = (0, 0);
        for path in paths {
            let case = Case::load(&path, "1.0").unwrap();
            let details = judge(&case, &outcome(&built.spec, &case).0);
            if !details.is_empty() {
                failures.push(format!("{}: {}", case.display_path, details.join("; ")));
            }
            match &case.expected {
                Outcome::DraftError(expected) => {
                    errors += 1;
                    let located = !expected["spec_span"].is_null();
                    if let Some(problem) = call_site_problem(built, &case, located) {
                        failures.push(format!("{}: {problem}", case.display_path));
                    }
                }
                Outcome::DraftData(expected) if case.operation == Operation::Catalog => {
                    data += 1;
                    for problem in catalog_problems(built, &case, expected) {
                        failures.push(format!("{}: {problem}", case.display_path));
                    }
                }
                _ => data += 1,
            }
            judged += 1;
        }
        println!(
            "{}: {} cases, {data} data, {errors} errors",
            built.format,
            data + errors
        );
    }
    println!(
        "Format builders: {} formats, {judged} cases, {} skipped",
        specs.len(),
        discovered - judged
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(judged, discovered, "every discovered case is judged");
}

/// Why the error that `case` expects lacks the call site it should have: one
/// in the example for an error at a position in the spec, and none for an
/// error of the caller.
fn call_site_problem(built: &Built, case: &Case, located: bool) -> Option<String> {
    let Some(error) = language_error(&built.spec, case) else {
        return Some("no language error".into());
    };
    let example = format!("examples/{}.rs", built.example);
    match (located, error.call_site()) {
        // The tests include the examples through `../examples`, so the call
        // site's file ends in the example's path.
        (true, Some(site)) if Path::new(site.file()).ends_with(&example) => None,
        (true, Some(site)) => Some(format!("call site {site} is outside {example}")),
        (true, None) => Some("no call site".into()),
        (false, None) => None,
        (false, Some(site)) => Some(format!("a caller error has the call site {site}")),
    }
}

/// Why the rejections of a catalog that `case` expects lack the call sites
/// they should have: one in the example for each rejection at a position in
/// the spec.
fn catalog_problems(built: &Built, case: &Case, expected: &serde_json::Value) -> Vec<String> {
    let input = case.input.as_ref().expect("a catalog case has an input");
    let bytes = fs::read(input).unwrap();
    let params = parse_params(case.params.as_deref().unwrap_or("{}")).unwrap();
    let catalog = built
        .spec
        .catalog(&bytes, &input.to_string_lossy(), &params)
        .unwrap();
    let example = format!("examples/{}.rs", built.example);
    let mut problems = Vec::new();
    for (entry, expected) in catalog
        .entries()
        .iter()
        .zip(expected["catalog"].as_array().unwrap())
    {
        let located = !expected["rejection"]["spec_span"].is_null();
        let site = entry.rejection().and_then(Error::call_site);
        match (located, site) {
            (true, Some(site)) if Path::new(site.file()).ends_with(&example) => {}
            (true, Some(site)) => problems.push(format!(
                "instance {}: call site {site} is outside {example}",
                entry.index()
            )),
            (true, None) => problems.push(format!("instance {}: no call site", entry.index())),
            (false, _) => {}
        }
    }
    problems
}

/// The language error of the operation `case` asks for, read through `spec`.
fn language_error(spec: &Spec, case: &Case) -> Option<Error> {
    let input = case.input.as_ref()?;
    let bytes = fs::read(input).unwrap();
    let origin = input.to_string_lossy();
    let params = parse_params(case.params.as_deref().unwrap_or("{}")).unwrap();
    let options = ReadOptions::default();
    let result = match case.operation {
        Operation::Catalog => spec.catalog(&bytes, &origin, &params).map(drop),
        Operation::ReadAll => spec.read_all(&bytes, &origin, &params).map(drop),
        _ => match &case.selector {
            Some(selector) => {
                let selector = parse_selector(&serde_json::to_string(selector).unwrap()).unwrap();
                (spec.read_instance(&bytes, &origin, &params, &selector, &options)).map(drop)
            }
            None => spec.read(&bytes, &origin, &params).map(drop),
        },
    };
    match result {
        Err(Failure::Language(error)) => Some(error),
        _ => None,
    }
}

fn format_directories() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(formats())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Each builder prints its format's file, up to layout and the names of
/// binders, as the Iris 1.0 grammar parses them (through uv).
#[test]
fn every_builder_prints_its_format() {
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("format_builders");
    fs::create_dir_all(&target).unwrap();
    let specification = repository().join("spec/1.0");
    let mut differences = Vec::new();
    for built in built_specs() {
        let text = target.join(built.format).with_extension("iris");
        fs::write(&text, built.spec.source()).unwrap();
        let format = formats()
            .join(built.format)
            .join(built.format)
            .with_extension("iris");
        match compare_1_0(&format, &text, &specification).unwrap() {
            None => println!("{}: same syntax tree", built.format),
            Some(difference) => differences.push(format!("{}: {difference:?}", built.format)),
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// Builds the examples in the workspace's target directory, where Cargo has
/// already built them for a run of the whole workspace, and runs each from the
/// repository root, as the guide says to.
#[test]
fn every_example_prints_its_recording() {
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).parent().unwrap();
    let status = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args([
            "build",
            "--locked",
            "--offline",
            "--quiet",
            // With `-p` Cargo would build the dependencies again, because it
            // unites features over the packages that a command names.
            "--workspace",
            "--examples",
        ])
        .env("CARGO_TARGET_DIR", target)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))
        .status()
        .unwrap();
    assert!(status.success(), "building the examples failed");

    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut sources: Vec<PathBuf> = fs::read_dir(&examples)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect();
    sources.sort();
    assert_eq!(sources.len(), built_specs().len(), "one example per format");
    for source in sources {
        let name = source.file_stem().unwrap().to_string_lossy().into_owned();
        let binary = target
            .join("debug/examples")
            .join(&name)
            .with_extension(std::env::consts::EXE_EXTENSION);
        let output = Command::new(binary)
            .current_dir(repository())
            .output()
            .unwrap();
        let stdout = with_forward_slashes(&String::from_utf8(output.stdout).unwrap());
        assert!(
            output.status.success(),
            "{name} failed:\n{stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let recording = fs::read_to_string(source.with_extension("out")).unwrap();
        assert_eq!(stdout, recording, "{name} printed something else");
        println!("{name}: prints its recording");
    }
}

/// `stdout` with each call site's path written with `/`, because the compiler
/// spells the path the way the host system does. Every other byte, line ends
/// included, stays as printed.
fn with_forward_slashes(stdout: &str) -> String {
    stdout
        .split_inclusive('\n')
        .map(|line| match line.strip_prefix("call site: ") {
            Some(site) => format!("call site: {}", site.replace('\\', "/")),
            None => line.to_owned(),
        })
        .collect()
}

#[test]
fn only_call_site_paths_change() {
    assert_eq!(
        with_forward_slashes("a\\b\r\ncall site: x\\y.rs:1:2\nend"),
        "a\\b\r\ncall site: x/y.rs:1:2\nend"
    );
}

//! What the Java and the Kotlin builder round trip share: the specs, the
//! project whose programs Gradle checks, compiles and runs, and the judgement
//! of what they print and read.
use super::extra::{layout_specs, limit_specs, operand_specs};
use super::round_trip::{self, corpus, input_cases, judge, outcome, repository};
use gecode_iris::Spec;
use gecode_iris_cli::protocol::parse_params;
use gecode_iris_cli::{CheckedSpec, check_spec_with_libraries};
use gecode_iris_conformance::canonical::{Outcome, OutcomeKind};
use gecode_iris_conformance::case::{Case, Operation, Selector};
use gecode_iris_conformance::compare::compare_manifest_1_0;
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

/// The stack of the test's thread: analysis and generation of the limit specs
/// recurse deeper than the default stack allows in a debug build.
const STACK: usize = 256 << 20;

/// What a round trip has of its language.
pub struct Backend {
    /// The language, for messages and the directory of the run.
    pub name: &'static str,
    /// The Gradle project whose task `roundTrip` runs the programs.
    pub project: &'static str,
    /// What the names of the Gradle properties start with.
    pub properties: &'static str,
    /// What Gradle's command line has besides those properties.
    pub options: &'static [&'static str],
    /// The files of a spec, which go to the directory `rt/NAME`.
    pub files: fn(&Source<'_>) -> Vec<(&'static str, String)>,
    /// Specs that only this language needs.
    pub specs: Vec<(&'static str, String)>,
}

/// A checked spec whose program is written. Only the Java backend writes its
/// paths.
#[allow(dead_code)]
pub struct Source<'a> {
    /// The name of its program, a segment of a package.
    pub name: &'a str,
    pub checked: &'a CheckedSpec,
    pub path: &'a Path,
    pub libraries: &'a [PathBuf],
}

/// Round-trip the corpus and the specs beyond it.
pub fn round_trip(backend: Backend) {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || round_trip_every_spec(&backend))
        .unwrap()
        .join()
        .unwrap();
}

/// A spec that went through the builder.
struct Generated {
    /// The original spec.
    path: PathBuf,
    /// The name of its program.
    name: String,
    /// The cases that read an input.
    cases: Vec<Case>,
}

fn round_trip_every_spec(backend: &Backend) {
    let started = Instant::now();
    let specs = corpus();
    let distinct = specs.len();
    let project = Project::new(backend);
    let mut generated = Vec::new();
    let mut skipped = 0;
    for spec in specs {
        let libraries = spec.libraries();
        let checked = libraries.as_ref().and_then(|libraries| {
            check_spec_with_libraries(&spec.bytes, &spec.path.to_string_lossy(), libraries).ok()
        });
        let Some(checked) = checked else {
            skipped += 1;
            continue;
        };
        let name = format!("spec{}", generated.len());
        let mut cases = spec.cases;
        cases.retain(|case| case.input.is_some());
        project.write(&name, &checked, &spec.path, &spec.library_paths, &cases);
        generated.push(Generated {
            path: spec.path,
            name,
            cases,
        });
    }
    let compared = generated.len();
    for (title, text) in extra_specs(backend) {
        let path = project.root.join("extra").join(format!("{title}.iris"));
        fs::write(&path, &text).unwrap();
        let checked = check_spec_with_libraries(text.as_bytes(), &title, &[])
            .unwrap_or_else(|error| panic!("extra spec {title}: {error}\n{text}"));
        // The original gives what its built spec must.
        let mut cases = match title.as_str() {
            "arm_types" => input_cases(&path, round_trip::ARM_TYPES_INPUTS),
            "settled_arms" => input_cases(&path, round_trip::SETTLED_ARMS_INPUTS),
            "section_arms" => input_cases(&path, round_trip::SECTION_ARMS_INPUTS),
            _ => Vec::new(),
        };
        for case in &mut cases {
            let spec = Spec::parse(text.as_bytes(), &title).unwrap();
            case.expected = outcome(&spec, case).0;
        }
        let name = format!("spec{}", generated.len());
        project.write(&name, &checked, &path, &[], &cases);
        generated.push(Generated { path, name, cases });
    }
    let extra = generated.len() - compared;
    println!(
        "generated {} programs in {:.1?}",
        generated.len(),
        started.elapsed()
    );

    let step = Instant::now();
    project.run();
    println!("checked, compiled and ran in {:.1?}", step.elapsed());

    let out = project.root.join("out");
    let mut differences = compare(&project, &generated);
    let mut reads = 0;
    for spec in &generated {
        for (number, case) in spec.cases.iter().enumerate() {
            let Ok(document) = fs::read(out.join(format!("{}.{number}.json", spec.name))) else {
                continue; // The program failed, which is a difference already.
            };
            reads += 1;
            let actual = decode(case, &document);
            for difference in judge(case, &actual) {
                differences.push(format!("{}: {difference}", case.display_path));
            }
        }
    }
    let handles = fs::read_to_string(out.join("differences")).unwrap();
    for difference in handles.lines() {
        let name = difference.split(['.', ':']).next();
        let spec = generated.iter().find(|spec| Some(&*spec.name) == name);
        let title = spec.map_or(String::new(), |spec| spec.path.display().to_string());
        differences.push(format!("{title}: {difference}"));
    }
    println!(
        "{} builder round trip: compared {compared}, skipped {skipped}, extra {extra}, \
         differences {}, case reads {reads}, {}",
        backend.name,
        differences.len(),
        fs::read_to_string(out.join("counts")).unwrap()
    );
    println!("wall time {:.1?}", started.elapsed());
    for difference in &differences {
        println!("DIFF {difference}");
    }
    assert_eq!(compared + skipped, distinct);
    assert!(compared >= 130, "too few accepted specs: {compared}");
    assert!(differences.is_empty(), "{} differences", differences.len());
}

/// The outcome of a document that the runner wrote: an error has a code.
fn decode(case: &Case, document: &[u8]) -> Outcome {
    let error = serde_json::from_slice::<serde_json::Value>(document)
        .is_ok_and(|document| document["class"].is_string() && document["code"].is_string());
    let kind = if error {
        OutcomeKind::Error
    } else {
        case.success_kind()
    };
    Outcome::decode(kind, document, "1.0")
        .unwrap_or_else(|error| panic!("{}: {error}", case.display_path))
}

/// The printed specs that failed, or that differ from their originals as
/// syntax trees.
fn compare(project: &Project, specs: &[Generated]) -> Vec<String> {
    let out = project.root.join("out");
    let mut differences = Vec::new();
    let mut manifest = String::new();
    for spec in specs {
        if let Ok(message) = fs::read_to_string(out.join(format!("{}.error", spec.name))) {
            differences.push(format!("{}: builder: {message}", spec.path.display()));
        }
        let printed = out.join(format!("{}.iris", spec.name));
        if printed.exists() {
            writeln!(manifest, "{}\t{}", spec.path.display(), printed.display()).unwrap();
        }
    }
    let path = project.root.join("manifest.tsv");
    fs::write(&path, manifest).unwrap();
    let batch = compare_manifest_1_0(&path, &repository().join("spec/1.0")).unwrap();
    differences.extend(batch.differences.iter().map(ToString::to_string));
    differences
}

/// Specs beyond the corpus: those that the round trips share, and those of
/// the language.
fn extra_specs(backend: &Backend) -> Vec<(String, String)> {
    let mut specs = layout_specs();
    specs.extend(operand_specs());
    for (name, text) in &backend.specs {
        specs.push(((*name).into(), text.clone()));
    }
    for (name, text) in [
        ("blank_escapes", round_trip::BLANK_ESCAPES),
        ("negated_literals", round_trip::NEGATED_LITERALS),
        ("arm_types", round_trip::ARM_TYPES),
        ("settled_arms", round_trip::SETTLED_ARMS),
        ("section_arms", round_trip::SECTION_ARMS),
    ] {
        specs.push((name.into(), text.into()));
    }
    specs.extend(limit_specs());
    specs
}

/// The generated programs and what they print, outside the repository.
struct Project<'a> {
    backend: &'a Backend,
    root: PathBuf,
}

impl<'a> Project<'a> {
    fn new(backend: &'a Backend) -> Self {
        let directory = format!("{}-round-trip", backend.name.to_lowercase());
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(directory);
        // Files of an earlier run must not survive.
        for directory in ["src", "cases", "out", "extra"] {
            let path = root.join(directory);
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(path).unwrap();
        }
        Self { backend, root }
    }

    /// Write the files of a checked spec, and its libraries and cases for the
    /// runner.
    fn write(
        &self,
        name: &str,
        checked: &CheckedSpec,
        path: &Path,
        libraries: &[PathBuf],
        cases: &[Case],
    ) {
        let directory = self.root.join("src/rt").join(name);
        fs::create_dir_all(&directory).unwrap();
        let source = Source {
            name,
            checked,
            path,
            libraries,
        };
        for (file, text) in (self.backend.files)(&source) {
            fs::write(directory.join(file), text).unwrap();
        }
        let lines = |file: &str, lines: Vec<String>| {
            if !lines.is_empty() {
                let path = self.root.join("cases").join(format!("{name}.{file}"));
                fs::write(path, lines.join("\n") + "\n").unwrap();
            }
        };
        let libraries = libraries.iter().map(|path| absolute(path)).collect();
        lines("libraries", libraries);
        lines("cases", cases.iter().map(case_line).collect());
    }

    /// Check, compile and run every program through the project in `java/`.
    /// Gradle's output goes to `gradle.log`, which a failure prints.
    fn run(&self) {
        let java = fs::canonicalize(repository().join("java")).unwrap();
        let wrapper = if cfg!(windows) {
            java.join("gradlew.bat")
        } else {
            java.join("gradlew")
        };
        let log = self.root.join("gradle.log");
        let property = |name: &str, directory: &str| {
            let prefix = self.backend.properties;
            format!("-P{prefix}{name}={}", self.root.join(directory).display())
        };
        let output = fs::File::create(&log).unwrap();
        let status = Command::new(wrapper)
            .current_dir(&java)
            .arg("--console=plain")
            .arg(format!(":{}:roundTrip", self.backend.project))
            .arg(property("Sources", "src"))
            .arg(property("Cases", "cases"))
            .arg(property("Out", "out"))
            .args(self.backend.options)
            .stdout(output.try_clone().unwrap())
            .stderr(output)
            .status()
            .unwrap();
        assert!(
            status.success(),
            "Gradle failed (log in {}):\n{}",
            log.display(),
            String::from_utf8_lossy(&fs::read(&log).unwrap())
        );
    }
}

/// The absolute path as text.
pub fn absolute(path: &Path) -> String {
    fs::canonicalize(path).unwrap().display().to_string()
}

/// The line of the runner for a case: the operation, the input, the selector
/// and `NAME=VALUE` for each parameter.
fn case_line(case: &Case) -> String {
    let operation = match case.operation {
        Operation::Catalog => "catalog",
        Operation::ReadAll => "read_all",
        Operation::Dzn => "dzn",
        _ => "read",
    };
    let selector = match &case.selector {
        None => String::new(),
        Some(Selector::Index(index)) => format!("index:{index}"),
        Some(Selector::KeyInt(key)) => format!("key:{key}"),
        Some(Selector::KeyString(key)) => format!("text:{key}"),
    };
    // Expected errors name the input as the case does.
    let input = case.input.as_ref().unwrap().display().to_string();
    let mut parts = vec![operation.to_owned(), input, selector];
    let params = parse_params(case.params.as_deref().unwrap_or("{}")).unwrap();
    let pairs = params.pairs();
    parts.extend(pairs.iter().map(|(name, value)| format!("{name}={value}")));
    let escaped = parts.iter().map(|part| {
        part.replace('\\', "\\\\")
            .replace('\t', "\\t")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
    });
    escaped.collect::<Vec<_>>().join("\t")
}

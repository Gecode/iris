//! Round-trips every 1.0 case spec that `iris check` accepts, with its
//! libraries, through the Java builder. Each builder program and the spec's
//! view are generated, checked with the google-java-format of `java/`,
//! compiled with its flags, Error Prone and NullAway among them, and run,
//! which builds each spec and prints it. The printed spec must be the
//! original as a syntax tree, and must read every case of the original as
//! the case expects. The program's handles must be the view's and those that
//! `java/iris-processor` writes for the spec, and give of each read what
//! untyped access gives, as the processor's record must. Specs written for the
//! layout rules of the backends and for the names that Java or the program
//! keeps go the same way. The programs of the specs at the nesting limits of the
//! syntax only print them, since they are beyond the reader's nesting maximum,
//! which is a resource stop.
//!
//! The programs go to `java/iris-round-trip` through Gradle properties, so
//! the Gradle wrapper of `java/` runs everything that is Java: Spotless, one
//! compilation of every program with the runner, and the runner. Each program
//! is the generated text in a package of its own. Gradle needs Java 27, on
//! `PATH` or in `JAVA_HOME`.
#[path = "../../iris-gen/tests/equal_operands/mod.rs"]
mod equal_operands;
#[path = "round_trip/extra.rs"]
mod extra;
#[path = "../../iris-gen/tests/layout_forms/mod.rs"]
mod layout_forms;
mod round_trip;

use extra::{layout_specs, limit_specs, operand_specs};
use gecode_iris::Spec;
use gecode_iris_cli::protocol::parse_params;
use gecode_iris_cli::{CheckedSpec, check_spec_with_libraries};
use gecode_iris_conformance::canonical::{Outcome, OutcomeKind};
use gecode_iris_conformance::case::{Case, Operation, Selector};
use gecode_iris_conformance::compare::compare_manifest_1_0;
use gecode_iris_gen::{Language, builder_code, view_code_from};
use round_trip::{corpus, input_cases, judge, outcome, repository};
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

#[test]
#[ignore = "needs Java 27 for the Gradle build of java/"]
fn accepted_specs_round_trip_through_the_java_builder() {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(round_trip_every_spec)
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

fn round_trip_every_spec() {
    let started = Instant::now();
    let specs = corpus();
    let distinct = specs.len();
    let project = Project::new();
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
    let extras = extra_specs().into_iter().map(|spec| (spec, false));
    let limits = limit_specs().into_iter().map(|spec| (spec, true));
    for ((name, text), at_limit) in extras.chain(limits) {
        let path = project.root.join("extra").join(format!("{name}.iris"));
        fs::write(&path, &text).unwrap();
        let checked = check_spec_with_libraries(text.as_bytes(), &name, &[])
            .unwrap_or_else(|error| panic!("extra spec {name}: {error}\n{text}"));
        // The original gives what its built spec must.
        let mut cases = match name.as_str() {
            "arm_types" => input_cases(&path, round_trip::ARM_TYPES_INPUTS),
            "settled_arms" => input_cases(&path, round_trip::SETTLED_ARMS_INPUTS),
            _ => Vec::new(),
        };
        for case in &mut cases {
            let spec = Spec::parse(text.as_bytes(), &name).unwrap();
            case.expected = outcome(&spec, case).0;
        }
        if at_limit {
            project.write_limit(&name, &checked);
        } else {
            project.write(&name, &checked, &path, &[], &cases);
        }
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
    println!(
        "google-java-format clean, compiled and ran in {:.1?}",
        step.elapsed()
    );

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
        "Java builder round trip: compared {compared}, skipped {skipped}, extra {extra}, \
         differences {}, case reads {reads}, {}",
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

/// Specs beyond the corpus: those that the round trips share, and the names
/// and text that only Java needs.
fn extra_specs() -> Vec<(String, String)> {
    let mut specs = layout_specs();
    specs.extend(operand_specs());
    specs.push(("own_names".into(), own_names()));
    specs.push(("text".into(), text()));
    for (name, text) in [
        ("blank_escapes", round_trip::BLANK_ESCAPES),
        ("negated_literals", round_trip::NEGATED_LITERALS),
        ("arm_types", round_trip::ARM_TYPES),
        ("settled_arms", round_trip::SETTLED_ARMS),
    ] {
        specs.push((name.into(), text.into()));
    }
    specs
}

/// Fields, locals, types, binders and indices named like Java's reserved
/// words, the classes and methods that the program uses and its own names,
/// at the root and in a block deep enough for a method of its own, which
/// takes the outer ones that it uses.
fn own_names() -> String {
    let names = [
        "var",
        "record",
        "yield",
        "class",
        "this",
        "args",
        "java",
        "reader",
        "spec",
        "body",
        "SpecBuilder",
        "builder",
        "main",
        "read",
        "let_",
        "over",
        "List",
        "Long",
        "String",
        "Value",
        "Nullable",
        "IntField",
        "BigInteger",
        "Iris",
        "null",
        "n_jobs",
        "_name",
        "x1",
        "x_1a",
    ];
    let mut text: String = names.iter().map(|name| format!("{name}: int\n")).collect();
    text.push_str("numbers: [2] int\ntype new = 1..9\ntype final = new\n");
    text.push_str("ys: [2 as switch] { v: 0..switch + 1, enum: { goto: int } }\n");
    let blocks: String = (0..8).map(|level| format!("b{level}: {{\n")).collect();
    let body = "let when = sum(int_ in numbers: sum(long in numbers: int_ + long + var))\n\
                let module = sum(when_ in numbers: when_) + when\n\
                z: final\nw: module..module + yield\nnew: [3 as n] 0..n + when\n";
    let used = format!(
        "let local = n_jobs + 1\nlet specBuilder = local\n{blocks}v: new\nk: 1..9 subtract specBuilder\n{body}"
    );
    text.push_str(&used);
    text.push_str(&"}\n".repeat(8));
    text
}

/// Strings and patterns with quotes, backslashes, `%`, format specifiers,
/// characters beyond ASCII and the start of a Unicode escape, and a check
/// message wider than a line.
fn text() -> String {
    let mut text = String::from("comment \"%\" \"\\\\u0022\"\n");
    text.push_str("line \"say \\\"hi\\\" it's %d {{0}} \\\\ caf\u{e9} \u{1f600} {n:int}\"\n");
    text.push_str("check n != 0 \"{0} %s \\\\u000a caf\u{e9} \u{1f600}\\n\\t\"\n");
    text.push_str("w: word\ncheck w != \"it's \\\"\\\"\\\"\" \"\\\\\"\n");
    text.push_str(&format!(
        "check n > 0 \"{}\"\n",
        "a message wider than a line ".repeat(5)
    ));
    text.push_str("x = 1e300\ny = -0.1\nz = 100000000000000000000000n\n");
    text
}

/// The generated programs and what they print, outside the repository.
struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("java-round-trip");
        // Files of an earlier run must not survive.
        for directory in ["src", "cases", "out", "extra"] {
            let path = root.join(directory);
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(path).unwrap();
        }
        Self { root }
    }

    /// Write the builder program of a checked spec as `rt.NAME.SpecBuilder`,
    /// its view as `rt.NAME.View`, a type annotated with its path for
    /// iris-processor as `rt.NAME.Processed`, and its libraries and cases
    /// for the runner.
    fn write(
        &self,
        name: &str,
        checked: &CheckedSpec,
        path: &Path,
        libraries: &[PathBuf],
        cases: &[Case],
    ) {
        let directory = self.write_builder(name, checked);
        let view = view_code_from(
            &checked.parsed,
            &checked.analysis,
            Language::Java,
            "view.iris",
        )
        .unwrap();
        let (header, view) = view.split_once('\n').unwrap();
        let view = format!("{header}\npackage rt.{name};\n{view}");
        fs::write(directory.join("View.java"), view).unwrap();
        let paths: Vec<_> = libraries.iter().map(|path| literal(path)).collect();
        let processed = format!(
            "package rt.{name};\n\nimport dev.gecode.iris.processor.IrisSpec;\n\n\
             @IrisSpec(value = {}, libraries = {{{}}})\n\
             final class Processed {{}}\n",
            literal(path),
            paths.join(", ")
        );
        fs::write(directory.join("Processed.java"), processed).unwrap();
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

    /// Write only the builder program of a spec beyond the reader's nesting
    /// maximum, which is a resource stop, so the runner only prints it.
    fn write_limit(&self, name: &str, checked: &CheckedSpec) {
        self.write_builder(name, checked);
        fs::write(self.root.join("cases").join(format!("{name}.limit")), "").unwrap();
    }

    /// Write `rt.NAME.SpecBuilder`, and return the directory of its package.
    fn write_builder(&self, name: &str, checked: &CheckedSpec) -> PathBuf {
        let directory = self.root.join("src/rt").join(name);
        fs::create_dir_all(&directory).unwrap();
        let code = builder_code(&checked.parsed, &checked.analysis, Language::Java)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let code = format!("package rt.{name};\n\n{code}");
        fs::write(directory.join("SpecBuilder.java"), code).unwrap();
        directory
    }

    /// Check, compile and run every program through `java/iris-round-trip`.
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
            format!("-P{name}={}", self.root.join(directory).display())
        };
        let output = fs::File::create(&log).unwrap();
        let status = Command::new(wrapper)
            .current_dir(&java)
            .args(["--console=plain", ":iris-round-trip:roundTrip"])
            .arg(property("irisRoundTripSources", "src"))
            .arg(property("irisRoundTripCases", "cases"))
            .arg(property("irisRoundTripOut", "out"))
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

fn absolute(path: &Path) -> String {
    fs::canonicalize(path).unwrap().display().to_string()
}

/// The absolute path as a Java string literal.
fn literal(path: &Path) -> String {
    let path = absolute(path);
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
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

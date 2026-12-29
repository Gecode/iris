//! Round-trips every 1.0 case spec that `iris check` accepts, with its
//! libraries, through the Rust builder. Each builder program is generated,
//! format-checked, linted and compiled into one program with the spec's
//! views and its `iris!` expansions, from the file and inline, whose handles
//! must have the builder's types and paths. The program builds each spec,
//! which checks every handle the builder returned against the schema, and
//! prints it. It reads each case through both `iris!` expansions and
//! `Spec::parse`, which must agree, and compares every successful read
//! through the record views, the view handles and the builder's handles with
//! untyped access. The printed spec must be the original as a syntax tree,
//! and must read every case of the original as the case expects. Specs
//! written for the layout and lint rules of the backend go the same way. Specs
//! at the nesting limits of the syntax have only their builder programs
//! compiled and run: rustfmt takes minutes over them, and their record views
//! nest types beyond what rustc accepts. A second binary includes a view in
//! each way a crate can, with warnings as errors.
mod client_cargo;
#[path = "../../iris-gen/tests/equal_operands/mod.rs"]
mod equal_operands;
#[path = "../../iris-gen/tests/layout_forms/mod.rs"]
mod layout_forms;
mod round_trip;

use client_cargo::cargo;
use gecode_iris::Spec;
use gecode_iris_cli::{CheckedSpec, check_spec_with_libraries};
use gecode_iris_conformance::canonical::Outcome;
use gecode_iris_conformance::case::{Case, Operation, OutputFormat};
use gecode_iris_conformance::compare::compare_manifest_1_0;
use gecode_iris_gen::view::{HandleSpec, handles, view};
use gecode_iris_gen::{Language, builder_code, view_code};
use round_trip::reads::{DESCRIBE, describe_impls, handle_description, reads_constant};
use round_trip::{CorpusSpec, corpus, judge, outcome, repository};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// A spec that went through the builder, and the module of its program.
struct Generated {
    /// The original spec.
    path: PathBuf,
    module: String,
    libraries: Vec<PathBuf>,
    /// Whether `iris!` can read the spec, which it cannot with libraries.
    macro_file: bool,
    /// Whether the spec is at the nesting limits, which leaves out its views,
    /// its `iris!` expansion and the format check.
    at_limit: bool,
    /// The identifiers of the handles, which the builder, the views and
    /// `iris!` share, with their types.
    handles: Vec<(String, HandleSpec)>,
    /// The spec's text, when `iris!` can take it inline.
    inline: Option<String>,
    /// The `Describe` implementations of the record views.
    describe: String,
    /// The `const` of the cases that read an input, if any does.
    reads: Option<String>,
    /// Whether the program raises the crate's `recursion_limit`, which the
    /// module leaves to the crate root.
    deep: bool,
}

/// The crate attribute of a builder program nested beyond rustc's default
/// recursion limit.
const RECURSION_LIMIT: &str = "#![recursion_limit = \"4096\"]\n\n";

/// The stack of the test's thread: analysis and generation of the limit specs
/// recurse deeper than the default stack allows in a debug build.
const STACK: usize = 256 << 20;

#[test]
fn accepted_specs_round_trip_through_the_rust_builder() {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(round_trip_every_spec)
        .unwrap()
        .join()
        .unwrap();
}

fn round_trip_every_spec() {
    let specs = corpus();
    let project = Project::new();
    let mut generated = Vec::new();
    let mut skipped = 0;
    let mut accepted: Vec<&CorpusSpec> = Vec::new();
    for spec in &specs {
        let libraries = spec.libraries();
        let checked = libraries.as_ref().and_then(|libraries| {
            check_spec_with_libraries(&spec.bytes, &spec.path.to_string_lossy(), libraries).ok()
        });
        let Some(checked) = checked else {
            skipped += 1;
            continue;
        };
        let module = format!("spec_{}", generated.len());
        let source = Source {
            path: &spec.path,
            libraries: &spec.library_paths,
            cases: &spec.cases,
            text: std::str::from_utf8(&spec.bytes).ok(),
        };
        generated.push(project.generate(&checked, &module, &source, false));
        accepted.push(spec);
    }
    let compared = generated.len();
    let extras = extra_specs().into_iter().map(|spec| (spec, false));
    let limits = limit_specs().into_iter().map(|spec| (spec, true));
    for ((module, text), at_limit) in extras.chain(limits) {
        let path = project.root.join("extra").join(format!("{module}.iris"));
        fs::write(&path, &text).unwrap();
        let checked = check_spec_with_libraries(text.as_bytes(), &module, &[])
            .unwrap_or_else(|error| panic!("extra spec {module}: {error}\n{text}"));
        let cases = if module == "deep_arm" {
            deep_reads(&path)
        } else {
            Vec::new()
        };
        let source = Source {
            path: &path,
            libraries: &[],
            cases: &cases,
            text: None,
        };
        generated.push(project.generate(&checked, &module, &source, at_limit));
    }
    let extra = generated.len() - compared;
    project.write_main(&generated);
    project.write_forms();
    project.check_formatting(&generated);
    project.lint();
    let summary = project.run();

    let mut differences = project.compare(&generated);
    let mut reads = 0;
    for (spec, generated) in accepted.iter().zip(&generated) {
        let printed = project
            .root
            .join("out")
            .join(format!("{}.iris", generated.module));
        let Ok(printed) = fs::read(&printed) else {
            continue;
        };
        let libraries = spec.libraries().unwrap();
        let origin = spec.path.to_string_lossy();
        let Ok(printed) = Spec::parse_with_libraries(&printed, &origin, &libraries) else {
            continue;
        };
        for case in &spec.cases {
            reads += 1;
            for difference in judge(case, &outcome(&printed, case).0) {
                differences.push(format!("{}: {difference}", case.display_path));
            }
        }
    }
    println!(
        "Builder round trip: compared {compared}, skipped {skipped}, extra {extra}, \
         differences {}, case reads {reads}",
        differences.len()
    );
    print!("{summary}");
    for difference in &differences {
        println!("DIFF {difference}");
    }
    assert_eq!(compared + skipped, specs.len());
    assert!(compared >= 130, "too few accepted specs: {compared}");
    assert!(differences.is_empty(), "{} differences", differences.len());
}

/// Lengths of names and text for every layout form, on either side of the
/// widths where a call, then a line, is full.
const LAYOUT_LENGTHS: &[usize] = &[1, 16, 33, 56, 72, 96];

/// Specs beyond the corpus: every layout form at a few widths, the operands
/// of `clippy::eq_op`, names that a program uses itself, escapes in the
/// blanks of patterns, `!` on boolean literals and fields with dynamic
/// handles.
fn extra_specs() -> Vec<(String, String)> {
    let mut specs = Vec::new();
    for (title, form) in layout_forms::FORMS {
        for depth in [0, 4] {
            if depth > 0 && !layout_forms::nests(form) {
                continue;
            }
            for &length in LAYOUT_LENGTHS {
                let (name, text) = ("n".repeat(length), "t".repeat(length));
                let module = format!("{}_{depth}_{length}", title.replace('-', "_"));
                specs.push((module, layout_forms::spec(form, &name, &text, depth)));
            }
        }
    }
    let operands = [
        ("equal", equal_operands::EQUAL),
        ("different", equal_operands::DIFFERENT),
    ];
    for (title, expressions) in operands {
        for (index, expression) in expressions.iter().enumerate() {
            specs.push((format!("{title}_{index}"), equal_operands::spec(expression)));
        }
    }
    specs.push(("own_names".into(), own_names()));
    specs.push(("blank_escapes".into(), round_trip::BLANK_ESCAPES.into()));
    specs.push((
        "negated_literals".into(),
        round_trip::NEGATED_LITERALS.into(),
    ));
    specs.push(("deep_arm".into(), DEEP_ARM.into()));
    specs
}

/// A field below nine arrays, which therefore has a dynamic handle, in one
/// arm of a choice, so that it can be absent. No corpus spec has one.
const DEEP_ARM: &str = "m: choice {\n  \"a\" => a { z: [2] [1] [1] [1] [1] [1] [1] [1] [1] int }\n  \
                        \"b\" => b { w: int }\n}\n";

/// Reads of an input for each arm of [`DEEP_ARM`], whose spec is at `spec`.
fn deep_reads(spec: &Path) -> Vec<Case> {
    ["a 1 2\n", "b 3\n"]
        .iter()
        .enumerate()
        .map(|(number, text)| {
            let input = spec.with_extension(format!("{number}.txt"));
            fs::write(&input, text).unwrap();
            Case {
                path: spec.to_owned(),
                display_path: format!("deep_arm/{number}"),
                operation: Operation::Read,
                output: OutputFormat::Json,
                spec: spec.to_owned(),
                input: Some(input),
                params: None,
                selector: None,
                libraries: Vec::new(),
                requested_version: None,
                expected: Outcome::Parse,
                known_failures: Vec::new(),
            }
        })
        .collect()
}

/// Fields, locals and binders named like Rust keywords, the builder API and
/// the program's own variables, which the program must rename, and fields
/// named like the bindings of the record views.
fn own_names() -> String {
    let names = [
        "fn",
        "match",
        "mod",
        "b",
        "s",
        "r",
        "c",
        "i",
        "handles",
        "lit",
        "range",
        "word2",
        "over",
        "Field",
        "SpecBuilder",
        "Int",
        "data",
        "value",
        "self",
        "builder",
        "main",
    ];
    let mut text: String = names.iter().map(|name| format!("{name}: int\n")).collect();
    text.push_str("xs: [2] { a: int }\nlet fn2 = sum(b in xs: b.a + s)\n");
    text.push_str("ys: [2 as fn3] { v: 0..fn3 + 1 }\n");
    text
}

/// Specs at the nesting limits of the syntax, whose builder programs must
/// still compile and print them.
fn limit_specs() -> Vec<(String, String)> {
    let blocks: String = (0..256).map(|level| format!("b{level}: {{\n")).collect();
    let comprehensions: String = (0..255)
        .map(|level| format!("sum(v{level} in a: "))
        .collect();
    vec![
        (
            "limit_blocks".into(),
            format!("{blocks}v: int\n{}", "}\n".repeat(256)),
        ),
        (
            "limit_parentheses".into(),
            format!("x: int\nlet y = {}x{}\n", "(".repeat(255), ")".repeat(255)),
        ),
        (
            "limit_unary".into(),
            format!("x: int\nlet y = {}x\n", "-".repeat(255)),
        ),
        (
            "limit_operators".into(),
            format!("x: int\nlet y = x{}\n", " + x".repeat(254)),
        ),
        (
            "limit_comprehensions".into(),
            format!(
                "a: [2] int\nlet y = {comprehensions}v0{}\n",
                ")".repeat(255)
            ),
        ),
        (
            "limit_arrays".into(),
            format!("a: {}int\n", "[1] ".repeat(256)),
        ),
    ]
}

/// A spec to generate a program for: where it is, its libraries and cases,
/// and its text when it is UTF-8.
struct Source<'a> {
    path: &'a Path,
    libraries: &'a [PathBuf],
    cases: &'a [Case],
    text: Option<&'a str>,
}

/// A Cargo project outside the workspace that holds the generated programs.
struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("builder-round-trip");
        // Generated files of an earlier run must not survive.
        for directory in ["src", "out", "extra"] {
            let path = root.join(directory);
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(path).unwrap();
        }
        let dependency = fs::canonicalize(manifest).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            format!(
                "[package]\nname = \"builder-round-trip\"\nversion = \"0.0.0\"\n\
                 edition = \"2024\"\npublish = false\n\n[dependencies]\n\
                 gecode-iris = {{ path = {:?} }}\n\n[workspace]\n",
                dependency.display().to_string()
            ),
        )
        .unwrap();
        fs::copy(manifest.join("../Cargo.lock"), root.join("Cargo.lock")).unwrap();
        Self { root }
    }

    /// Write the builder program and, unless the spec is at the limits, the
    /// views of a checked spec. The program's `eq_op` allowance must be in use.
    fn generate(
        &self,
        checked: &CheckedSpec,
        module: &str,
        source: &Source,
        at_limit: bool,
    ) -> Generated {
        let code = builder_code(&checked.parsed, &checked.analysis, Language::Rust)
            .expect("a checked spec lowers");
        let code = code.replace("#[allow(clippy::eq_op)]", "#[expect(clippy::eq_op)]");
        let (deep, code) = match code.strip_prefix(RECURSION_LIMIT) {
            Some(rest) => (true, rest.to_owned()),
            None => (false, code),
        };
        fs::write(self.source(module), code).unwrap();
        let mut handles = Vec::new();
        let mut describe = String::new();
        if !at_limit {
            let views = view_code(&checked.parsed, &checked.analysis, Language::Rust).unwrap();
            let schema = view(&checked.analysis).unwrap().schema;
            describe = describe_impls(&format!("view_{module}"), &views, schema);
            fs::write(self.source(&format!("view_{module}")), views).unwrap();
            let view = gecode_iris_gen::rust_view(&checked.analysis).unwrap();
            let identifiers = view.handles.into_iter().map(|handle| handle.identifier);
            handles = identifiers.zip(self::handles(schema)).collect();
        }
        let macro_file = source.libraries.is_empty() && !at_limit;
        // A raw string cannot hold a lone carriage return.
        let inline = source
            .text
            .filter(|text| macro_file && !text.contains('\r'))
            .map(str::to_owned);
        Generated {
            path: source.path.to_owned(),
            module: module.to_owned(),
            libraries: source.libraries.to_vec(),
            macro_file,
            at_limit,
            handles,
            inline,
            describe,
            reads: reads_constant(&reads_name(module), source.cases),
            deep,
        }
    }

    fn source(&self, module: &str) -> PathBuf {
        self.root.join("src").join(format!("{module}.rs"))
    }

    /// One program that builds every spec, checks that its handles agree,
    /// reads its cases through each of them, and records what each builder
    /// prints, or why it failed.
    fn write_main(&self, specs: &[Generated]) {
        fs::write(self.root.join("src/describe.rs"), DESCRIBE).unwrap();
        let mut main = String::from("#![deny(warnings)]\n");
        if specs.iter().any(|spec| spec.deep) {
            main.push_str(RECURSION_LIMIT);
        }
        main.push_str("\nmod describe;\n");
        for spec in specs {
            let module = &spec.module;
            writeln!(main, "#[allow(dead_code)]\nmod {module};").unwrap();
            if !spec.at_limit {
                writeln!(main, "mod view_{module};").unwrap();
            }
        }
        // Handles of one type with one path; a builder's handle also knows
        // its builder, which a declared one does not.
        main.push_str(
            "\nfn same<V, D, O>(\n    \
             left: gecode_iris::build::Field<V, D, O>,\n    \
             right: gecode_iris::build::Field<V, D, O>,\n) {\n    \
             assert_eq!(left.path(), right.path());\n}\n\n",
        );
        for spec in specs {
            write_spec(&mut main, spec);
        }
        main.push_str("type Builder = (&'static str, fn() -> String);\n\n");
        main.push_str("const BUILDERS: &[Builder] = &[\n");
        for spec in specs {
            writeln!(main, "    ({0:?}, {0}),", spec.module).unwrap();
        }
        main.push_str(
            "];\n\nfn main() {\n    \
             // The deepest specs need more than the main thread has on Windows.\n    \
             let thread = std::thread::Builder::new().stack_size(8 << 20);\n    \
             thread.spawn(run).unwrap().join().unwrap();\n\
             }\n\nfn run() {\n    \
             std::panic::set_hook(Box::new(|_| {}));\n    \
             for (name, builder) in BUILDERS {\n        \
             let (extension, text) = match std::panic::catch_unwind(builder) {\n            \
             Ok(source) => (\"iris\", source),\n            \
             Err(payload) => (\"error\", match payload.downcast::<String>() {\n                \
             Ok(message) => *message,\n                \
             Err(_) => \"the builder panicked\".to_owned(),\n            \
             }),\n        \
             };\n        \
             std::fs::write(format!(\"out/{name}.{extension}\"), text).unwrap();\n    \
             }\n    \
             let count = |counter: &std::sync::atomic::AtomicUsize| {\n        \
             counter.load(std::sync::atomic::Ordering::Relaxed)\n    \
             };\n    \
             println!(\n        \
             \"Reads: {} iris! outcomes, {} record views, {} handle entries\",\n        \
             count(&describe::OUTCOMES),\n        \
             count(&describe::ROOTS),\n        \
             count(&describe::ENTRIES),\n    \
             );\n}\n",
        );
        fs::write(self.root.join("src/main.rs"), main).unwrap();
    }

    /// A view, and a view without handles, as a `mod` file, as an
    /// `include!` in a module and as an `include!` at the crate root, in a
    /// binary that denies warnings and uses none of their items.
    fn write_forms(&self) {
        let directory = self.root.join("src/bin/forms");
        fs::create_dir_all(&directory).unwrap();
        for (name, text) in [("view", FORMS_VIEW), ("empty", FORMS_EMPTY)] {
            let checked = check_spec_with_libraries(text.as_bytes(), name, &[]).unwrap();
            let code = view_code(&checked.parsed, &checked.analysis, Language::Rust).unwrap();
            fs::write(directory.join(format!("{name}.rs")), code).unwrap();
        }
        fs::write(directory.join("main.rs"), FORMS).unwrap();
    }

    fn check_formatting(&self, specs: &[Generated]) {
        let mut files = Vec::new();
        for spec in specs.iter().filter(|spec| !spec.at_limit) {
            files.push(self.source(&spec.module));
            files.push(self.source(&format!("view_{}", spec.module)));
        }
        for name in ["view", "empty"] {
            files.push(self.root.join(format!("src/bin/forms/{name}.rs")));
        }
        // Windows allows 32 KiB in a command line.
        for batch in files.chunks(100) {
            let mut rustfmt = Command::new("rustfmt");
            rustfmt.args(["--check", "--edition", "2024"]).args(batch);
            self.expect_success(rustfmt, "rustfmt");
        }
    }

    fn lint(&self) {
        let mut clippy = cargo();
        clippy.args(["clippy", "--offline", "--", "-D", "warnings"]);
        self.expect_success(clippy, "cargo clippy");
    }

    /// Run the program and return what it prints.
    fn run(&self) -> String {
        let mut run = cargo();
        run.args(["run", "--offline", "--bin", "builder-round-trip"]);
        self.expect_success(run, "cargo run")
    }

    /// The printed specs that failed, or that differ from their originals as
    /// syntax trees.
    fn compare(&self, specs: &[Generated]) -> Vec<String> {
        let out = self.root.join("out");
        let mut differences = Vec::new();
        let mut manifest = String::new();
        for spec in specs {
            let error = out.join(format!("{}.error", spec.module));
            if let Ok(message) = fs::read_to_string(&error) {
                differences.push(format!("{}: builder: {message}", spec.path.display()));
                continue;
            }
            let printed = out.join(format!("{}.iris", spec.module));
            writeln!(manifest, "{}\t{}", spec.path.display(), printed.display()).unwrap();
        }
        let path = self.root.join("manifest.tsv");
        fs::write(&path, manifest).unwrap();
        let specification = repository().join("spec/1.0");
        let batch = compare_manifest_1_0(&path, &specification).unwrap();
        differences.extend(batch.differences.iter().map(ToString::to_string));
        differences
    }

    fn expect_success(&self, mut command: Command, name: &str) -> String {
        let output = command.current_dir(&self.root).output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(
            output.status.success(),
            "{name} failed:\n{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        stdout
    }
}

/// The `const` of a spec's reads.
fn reads_name(module: &str) -> String {
    format!("READS_{}", module.to_uppercase())
}

/// The function of one spec in the program: build it, compare its handles,
/// and read its cases through each of them.
fn write_spec(main: &mut String, spec: &Generated) {
    let module = &spec.module;
    let reads = spec.reads.is_some() && !spec.at_limit;
    writeln!(main, "fn {module}() -> String {{").unwrap();
    let h = if spec.handles.is_empty() { "_" } else { "h" };
    writeln!(main, "    let (b, {h}) = {module}::builder();").unwrap();
    main.push_str("    let libraries = [");
    for library in &spec.libraries {
        let path = library.display().to_string();
        write!(
            main,
            "gecode_iris::Library::parse(include_bytes!({path:?}), {path:?}).unwrap(), "
        )
        .unwrap();
    }
    main.push_str("];\n");
    main.push_str("    if let Err(error) = b.build_with_libraries(&libraries) {\n        ");
    main.push_str("panic!(\"{error}\");\n    }\n");
    for (handle, _) in &spec.handles {
        writeln!(main, "    same(h.{handle}, view_{module}::{handle});").unwrap();
    }
    let path = spec.path.display().to_string();
    let mut expansions = Vec::new();
    if spec.macro_file {
        expansions.push(("m", format!("file = {path:?}"), format!("{path:?}")));
    }
    if let Some(text) = &spec.inline {
        let hashes = "#".repeat(
            (0..)
                .find(|n| !text.contains(&format!("\"{}", "#".repeat(*n))))
                .unwrap(),
        );
        let literal = format!("r{hashes}\"{text}\"{hashes}");
        expansions.push(("inline", literal, "\"iris!\"".to_owned()));
    }
    for (name, argument, _) in &expansions {
        let used = reads || !spec.handles.is_empty();
        let binding = if used { *name } else { "_" };
        writeln!(main, "    let {binding} = gecode_iris::iris!({argument});").unwrap();
        for (handle, _) in &spec.handles {
            writeln!(main, "    same({name}.{handle}, h.{handle});").unwrap();
        }
    }
    if reads {
        for (name, _, origin) in &expansions {
            writeln!(
                main,
                "    let {name}_reference = gecode_iris::Spec::parse(include_bytes!({path:?}), \
                 {origin}).unwrap();"
            )
            .unwrap();
        }
        writeln!(
            main,
            "    let reference =\n        gecode_iris::Spec::parse_with_libraries(\
             include_bytes!({path:?}), {path:?}, &libraries)\n            .unwrap();"
        )
        .unwrap();
        writeln!(main, "    for read in {} {{", reads_name(module)).unwrap();
        for (name, _, _) in &expansions {
            writeln!(
                main,
                "        describe::same_outcome(&{name}.spec, &{name}_reference, read);"
            )
            .unwrap();
        }
        main.push_str("        for data in &describe::outcome(&reference, read).1 {\n");
        writeln!(
            main,
            "            describe::root(data, &view_{module}::root(data));"
        )
        .unwrap();
        for (handle, handle_spec) in &spec.handles {
            let path: Vec<String> = handle_spec
                .path
                .iter()
                .map(|name| format!("{name:?}"))
                .collect();
            let path = path.join(", ");
            for source in [format!("view_{module}::{handle}"), format!("h.{handle}")] {
                let description = handle_description(handle_spec, &source);
                writeln!(
                    main,
                    "            describe::entry(data, &[{path}], &{description});"
                )
                .unwrap();
            }
        }
        main.push_str("        }\n    }\n");
    }
    main.push_str("    b.source()\n}\n\n");
    if reads && let Some(constant) = &spec.reads {
        main.push_str(constant);
        main.push_str(&spec.describe);
        main.push('\n');
    }
}

/// A view with an array, an optional field and a variant, for each form of
/// inclusion.
const FORMS_VIEW: &str = "n: int\na: [1] float\nsections until eof {\n  optional s: \"S\" word\n}\n\
                          m: choice {\n  \"a\" => a { x: int }\n  \"b\" => b {}\n}\n";

/// A spec whose view has no handles.
const FORMS_EMPTY: &str = "_: int\n";

/// The binary of the inclusion forms.
const FORMS: &str = r#"#![deny(warnings)]

mod empty;
mod view;

mod included {
    include!("view.rs");
}

mod included_empty {
    include!("empty.rs");
}

include!("view.rs");

fn main() {}
"#;

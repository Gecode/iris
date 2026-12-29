//! Round-trips every spec under the corpus roots, the 1.0 cases and the
//! format library, that `iris check` accepts, with its libraries, through the
//! C++ builder: generate the builder program and the spec's view header,
//! check both with `clang-format` and, if one is named, `clang-tidy`, compile
//! them with the warnings of `cpp/` as errors, and run them. The program
//! builds each spec with its libraries, which checks every handle that the
//! builder returned against the schema, requires each builder handle to have
//! the type and path of the view's handle of that name, and prints the spec.
//! The printed spec must be the original as a syntax tree, and must read
//! every case of the original as the case expects. The layout and operand
//! forms of the Rust round trip, names that a C++ program uses itself,
//! blocks nested deep enough to become functions, and the specs at the
//! nesting limits of the syntax go the same way, the limit specs without
//! views or a format check, and without the build, since they reach the C++
//! reader's nesting maximum, which is a resource stop.
//!
//! `IRIS_CLANG_FORMAT` names `clang-format` 22.1.8, and `IRIS_CLANG_TIDY`, if
//! set, `clang-tidy` 22.1.8 (on macOS, export `SDKROOT` for it). The programs
//! build as `cpp_build` describes, which is how the CTest test
//! `builder-round-trip` passes on a sanitizer's flags. Each program is
//! included into a shard of the build in a namespace of its own, and the first
//! one also builds alone, with its `main`.
mod cpp_build;
#[path = "../../iris-gen/tests/equal_operands/mod.rs"]
mod equal_operands;
#[path = "../../iris-gen/tests/layout_forms/mod.rs"]
mod layout_forms;
mod round_trip;

use cpp_build::{CmakeProject, cmake_path, expect_success, regex_escape, view_handles};
use gecode_iris::Spec;
use gecode_iris_cli::{CheckedSpec, check_spec_with_libraries};
use gecode_iris_conformance::compare::compare_manifest_1_0;
use gecode_iris_gen::{Language, builder_code, view_code_from};
use round_trip::{CorpusSpec, corpus, judge, outcome};
use std::{
    ffi::OsString,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Instant,
};

/// The number of programs in one shard of the build.
const SHARD: usize = 24;

/// The most files that one run of clang-format or clang-tidy takes.
const LONGEST_CHUNK: usize = 200;

/// The headers that every generated program may include, which a shard
/// includes first so that their include guards keep them out of the
/// namespaces.
const HEADERS: &[&str] = &[
    "iris/build.hpp",
    "iris/handle.hpp",
    "cstddef",
    "cstdint",
    "exception",
    "fstream",
    "iostream",
    "iterator",
    "span",
    "stdexcept",
    "string",
    "string_view",
    "tuple",
    "utility",
    "vector",
];

/// Lengths of names and text for every layout form, on either side of the
/// widths where a call, then a line, is full.
const LAYOUT_LENGTHS: &[usize] = &[1, 16, 33, 56, 72, 96];

/// The stack of the test's thread: analysis and generation of the limit specs
/// recurse deeper than the default stack allows in a debug build.
const STACK: usize = 256 << 20;

#[test]
#[ignore = "needs IRIS_CLANG_FORMAT, CMake and a C++23 compiler"]
fn accepted_specs_round_trip_through_the_cpp_builder() {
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
    name: String,
    libraries: Vec<PathBuf>,
    /// The identifiers of the view's handles, which the builder's `Handles`
    /// shares; none for a spec at the limits, which has no view.
    handles: Vec<String>,
    at_limit: bool,
}

fn round_trip_every_spec() {
    let started = Instant::now();
    let clang_format =
        std::env::var_os("IRIS_CLANG_FORMAT").expect("IRIS_CLANG_FORMAT names clang-format 22.1.8");
    let clang_tidy = std::env::var_os("IRIS_CLANG_TIDY");
    let specs = corpus();
    let project = Project::new();
    let mut generated = Vec::new();
    let mut accepted: Vec<&CorpusSpec> = Vec::new();
    let mut skipped = 0;
    for spec in &specs {
        let libraries = spec.libraries();
        let checked = libraries.as_ref().and_then(|libraries| {
            check_spec_with_libraries(&spec.bytes, &spec.path.to_string_lossy(), libraries).ok()
        });
        let Some(checked) = checked else {
            skipped += 1;
            continue;
        };
        let name = format!("spec_{}", generated.len());
        let source = Source {
            path: &spec.path,
            libraries: &spec.library_paths,
        };
        generated.push(project.generate(&checked, &name, &source, false));
        accepted.push(spec);
    }
    let compared = generated.len();
    let extras = extra_specs().into_iter().map(|spec| (spec, false));
    let limits = limit_specs().into_iter().map(|spec| (spec, true));
    for ((name, text), at_limit) in extras.chain(limits) {
        let path = project
            .cmake
            .root
            .join("extra")
            .join(format!("{name}.iris"));
        fs::write(&path, &text).unwrap();
        let checked = check_spec_with_libraries(text.as_bytes(), &name, &[])
            .unwrap_or_else(|error| panic!("extra spec {name}: {error}\n{text}"));
        let source = Source {
            path: &path,
            libraries: &[],
        };
        generated.push(project.generate(&checked, &name, &source, at_limit));
    }
    let extra = generated.len() - compared;
    println!(
        "generated {} programs in {:.1?}",
        generated.len(),
        started.elapsed()
    );

    let shards = project.write_shards(&generated);
    let step = Instant::now();
    project.format(&clang_format, &generated);
    println!("clang-format: clean in {:.1?}", step.elapsed());
    if let Some(clang_tidy) = &clang_tidy {
        let step = Instant::now();
        project.tidy(clang_tidy, shards, &generated[0].name);
        println!("clang-tidy: clean in {:.1?}", step.elapsed());
    }
    let step = Instant::now();
    project.build();
    println!("built {shards} shards in {:.1?}", step.elapsed());
    let step = Instant::now();
    project.run(shards);
    println!("ran them in {:.1?}", step.elapsed());

    let mut differences = project.compare(&generated);
    let mut reads = 0;
    let out = project.cmake.root.join("out");
    for (spec, generated) in accepted.iter().zip(&generated) {
        let Ok(printed) = fs::read(out.join(format!("{}.iris", generated.name))) else {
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
    let handles: usize = generated.iter().map(|spec| spec.handles.len()).sum();
    println!(
        "C++ builder round trip: compared {compared}, skipped {skipped}, extra {extra}, \
         differences {}, case reads {reads}, handles compared {handles}",
        differences.len()
    );
    println!("wall time {:.1?}", started.elapsed());
    for difference in &differences {
        println!("DIFF {difference}");
    }
    assert_eq!(compared + skipped, specs.len());
    assert!(compared >= 130, "too few accepted specs: {compared}");
    assert!(differences.is_empty(), "{} differences", differences.len());
}

/// Specs beyond the corpus: every layout form at a few widths, the operands
/// of the Rust backend's lint, names that a C++ program uses itself, escapes
/// in the blanks of patterns, `!` on boolean literals and arms that give a
/// field different types.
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
    specs.push(("arm_types".into(), round_trip::ARM_TYPES.into()));
    specs.extend(helper_specs());
    specs
}

/// Blocks nested deep enough to become functions: one whose outer fields
/// are named like the methods its function calls, of which only the one it
/// uses becomes a parameter, and one whose function takes outer fields with
/// long names, so that its first line wraps.
fn helper_specs() -> Vec<(String, String)> {
    let nested = |outer: &str, field: &str| -> String {
        let open: String = (1..=10).map(|level| format!("a{level}: {{\n")).collect();
        format!(
            "{outer}{open}v: {field}\ncheck v > 0 \"positive\"\n{}",
            "}\n".repeat(10)
        )
    };
    vec![
        (
            "helper_method_names".into(),
            nested("read: int\nfield: int\n", "0..read"),
        ),
        (
            "helper_long_parameters".into(),
            nested(
                "first_bound_value: int\nsecond_bound_value: int\n",
                "0..first_bound_value + second_bound_value",
            ),
        ),
    ]
}

/// Fields, locals, binders and types named like C++ keywords and macros, the
/// namespaces, the builder API and the program's own variables, which the
/// program must rename.
fn own_names() -> String {
    let names = [
        "class",
        "auto",
        "namespace",
        "return",
        "template",
        "assert",
        "errno",
        "NULL",
        "EOF",
        "std",
        "iris",
        "b",
        "s1",
        "r1",
        "t1",
        "e1",
        "f1",
        "range",
        "lit",
        "over",
        "Field",
        "SpecBuilder",
        "handles",
        "builder",
        "main",
        "int_",
        "detail",
    ];
    let mut text: String = names.iter().map(|name| format!("{name}: int\n")).collect();
    text.push_str("xs: [2] { a: int }\nlet new = sum(b in xs: b.a + s1)\n");
    text.push_str("ys: [2 as delete] { v: 0..delete + 1 }\n");
    text.push_str("type h1 = 1..9\nz: h1\nlet r2 = z + r1\n");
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

/// Where a spec to generate a program for is, with its libraries.
struct Source<'a> {
    path: &'a Path,
    libraries: &'a [PathBuf],
}

/// A CMake project of generated programs, outside the repository.
struct Project {
    cmake: CmakeProject,
}

impl Project {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cpp-round-trip");
        // Generated files of an earlier run must not survive; the build
        // directory may, so that a second run compiles only what changed.
        for directory in ["src", "out", "extra"] {
            let path = root.join(directory);
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(path).unwrap();
        }
        Self {
            cmake: CmakeProject {
                root,
                repo: cpp_build::repository(),
            },
        }
    }

    fn source(&self, name: &str) -> PathBuf {
        self.cmake.root.join("src").join(format!("{name}.cpp"))
    }

    fn header(&self, name: &str) -> PathBuf {
        self.cmake.root.join("src").join(format!("view_{name}.hpp"))
    }

    /// Write the builder program of a checked spec and, unless the spec is
    /// at the limits, its view header.
    fn generate(
        &self,
        checked: &CheckedSpec,
        name: &str,
        source: &Source,
        at_limit: bool,
    ) -> Generated {
        let code = builder_code(&checked.parsed, &checked.analysis, Language::Cpp)
            .expect("a checked spec lowers");
        fs::write(self.source(name), code).unwrap();
        let mut handles = Vec::new();
        if !at_limit {
            let origin = format!("view_{name}.iris");
            let view = view_code_from(&checked.parsed, &checked.analysis, Language::Cpp, &origin)
                .expect("a checked spec has a view");
            handles = view_handles(&view)
                .into_iter()
                .map(|(identifier, _)| identifier)
                .collect();
            fs::write(self.header(name), view).unwrap();
        }
        Generated {
            path: source.path.to_owned(),
            name: name.to_owned(),
            libraries: source.libraries.to_vec(),
            handles,
            at_limit,
        }
    }

    /// Run `command` on each of `files` in chunks, as many at a time as
    /// there are threads.
    fn each_chunk(&self, files: &[PathBuf], label: &str, command: impl Fn() -> Command + Sync) {
        let threads = thread::available_parallelism().map_or(4, usize::from);
        // A chunk's paths must fit on a Windows command line of 32,767
        // characters.
        let size = files.len().div_ceil(threads).clamp(1, LONGEST_CHUNK);
        let chunks: Vec<&[PathBuf]> = files.chunks(size).collect();
        let next = AtomicUsize::new(0);
        let failures: Vec<String> = thread::scope(|scope| {
            let handles: Vec<_> = (0..threads.min(chunks.len()))
                .map(|_| {
                    let (command, chunks, next) = (&command, &chunks, &next);
                    scope.spawn(move || {
                        let mut failures = Vec::new();
                        while let Some(chunk) = chunks.get(next.fetch_add(1, Ordering::Relaxed)) {
                            let mut command = command();
                            command.args(*chunk);
                            let output = command.output().unwrap();
                            if !output.status.success() {
                                failures.push(format!(
                                    "{}{}",
                                    String::from_utf8_lossy(&output.stdout),
                                    String::from_utf8_lossy(&output.stderr)
                                ));
                            }
                        }
                        failures
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().unwrap())
                .collect()
        });
        assert!(
            failures.is_empty(),
            "{label} failed:\n{}",
            failures.join("\n")
        );
    }

    /// Every program and view is what clang-format writes with
    /// `cpp/.clang-format`, but those of the specs at the limits, whose
    /// nesting clang-format lays out in quadratic time.
    fn format(&self, clang_format: &OsString, specs: &[Generated]) {
        let style = format!(
            "--style=file:{}",
            self.cmake.repo.join("cpp/.clang-format").display()
        );
        let mut files = Vec::new();
        for spec in specs.iter().filter(|spec| !spec.at_limit) {
            files.push(self.source(&spec.name));
            files.push(self.header(&spec.name));
        }
        self.each_chunk(&files, "clang-format --dry-run --Werror", || {
            let mut command = Command::new(clang_format);
            command.args([style.as_str(), "--dry-run", "--Werror"]);
            command
        });
    }

    /// Every program and view passes clang-tidy with `cpp/.clang-tidy`:
    /// through the shards, which include them, and the first program alone,
    /// for its `main`.
    fn tidy(&self, clang_tidy: &OsString, shards: usize, first: &str) {
        let config = format!(
            "--config-file={}",
            self.cmake.repo.join("cpp/.clang-tidy").display()
        );
        let include = format!(
            "--extra-arg=-I{}",
            self.cmake.repo.join("cpp/include").display()
        );
        // Diagnostics in the programs that a shard includes, and none in the
        // library's headers.
        let programs = self.cmake.root.join("src");
        let filter = format!("--header-filter={}/", regex_escape(&cmake_path(&programs)));
        let mut files: Vec<PathBuf> = (0..shards)
            .map(|index| self.cmake.root.join(format!("shard_{index}.cpp")))
            .collect();
        files.push(self.source(first));
        self.each_chunk(&files, "clang-tidy", || {
            let mut command = Command::new(clang_tidy);
            command.args([config.as_str(), filter.as_str(), "--quiet"]);
            command.args(["--extra-arg=-std=c++23", include.as_str()]);
            command
        });
    }

    /// Write the shards and the CMake project that builds them, and return
    /// the number of shards.
    fn write_shards(&self, specs: &[Generated]) -> usize {
        let mut lists = self.cmake.lists_head("iris_cpp_round_trip");
        writeln!(lists, "program(standalone src/{}.cpp)", specs[0].name).unwrap();
        let shards: Vec<&[Generated]> = specs.chunks(SHARD).collect();
        for (index, shard) in shards.iter().enumerate() {
            fs::write(
                self.cmake.root.join(format!("shard_{index}.cpp")),
                shard_source(shard),
            )
            .unwrap();
            writeln!(lists, "program(shard_{index} shard_{index}.cpp)").unwrap();
        }
        fs::write(self.cmake.root.join("CMakeLists.txt"), lists).unwrap();
        shards.len()
    }

    /// Configure and build the project, then run the first program alone.
    fn build(&self) {
        self.cmake.build();
        // The program alone prints the same spec as through its shard.
        let output = Command::new(self.cmake.executable("standalone"))
            .output()
            .unwrap();
        assert!(output.status.success(), "the standalone program failed");
        // Windows ends the lines of standard output with CRLF; the shards
        // write their files in binary.
        let stdout = if cfg!(windows) {
            String::from_utf8(output.stdout)
                .expect("the program prints UTF-8")
                .replace("\r\n", "\n")
                .into_bytes()
        } else {
            output.stdout
        };
        fs::write(self.cmake.root.join("out/standalone.iris"), stdout).unwrap();
    }

    fn run(&self, shards: usize) {
        let out = self.cmake.root.join("out");
        thread::scope(|scope| {
            let handles: Vec<_> = (0..shards)
                .map(|index| {
                    let program = self.cmake.executable(&format!("shard_{index}"));
                    let out = &out;
                    scope.spawn(move || {
                        let mut command = Command::new(program);
                        command.arg(out);
                        expect_success(command, &format!("shard_{index}"));
                    })
                })
                .collect();
            for handle in handles {
                handle.join().unwrap();
            }
        });
        let first = fs::read(out.join("spec_0.iris")).ok();
        let standalone = fs::read(out.join("standalone.iris")).unwrap();
        assert_eq!(
            first.as_deref(),
            Some(standalone.as_slice()),
            "spec_0 prints differently alone"
        );
    }

    /// The printed specs that failed, or that differ from their originals as
    /// syntax trees.
    fn compare(&self, specs: &[Generated]) -> Vec<String> {
        let out = self.cmake.root.join("out");
        let mut differences = Vec::new();
        let mut manifest = String::new();
        for spec in specs {
            let error = out.join(format!("{}.error", spec.name));
            if let Ok(message) = fs::read_to_string(&error) {
                differences.push(format!(
                    "{} ({}.cpp): builder: {message}",
                    spec.path.display(),
                    spec.name
                ));
                continue;
            }
            let printed = out.join(format!("{}.iris", spec.name));
            writeln!(manifest, "{}\t{}", spec.path.display(), printed.display()).unwrap();
        }
        let path = self.cmake.root.join("manifest.tsv");
        fs::write(&path, manifest).unwrap();
        let specification = round_trip::repository().join("spec/1.0");
        let batch = compare_manifest_1_0(&path, &specification).unwrap();
        differences.extend(batch.differences.iter().map(ToString::to_string));
        differences
    }
}

/// A program that includes each named program into a namespace of its own,
/// builds each spec with its libraries, compares the builder's handles with
/// the view's, and records what each builder prints, or why it printed
/// nothing.
fn shard_source(specs: &[Generated]) -> String {
    // clang-tidy checks the programs that the shard includes, not the shard.
    let mut text = String::from("// NOLINTBEGIN\n");
    for header in HEADERS {
        writeln!(text, "#include <{header}>").unwrap();
    }
    for spec in specs.iter().filter(|spec| !spec.at_limit) {
        writeln!(text, "#include \"src/view_{}.hpp\"", spec.name).unwrap();
    }
    text.push('\n');
    for spec in specs {
        let name = &spec.name;
        writeln!(text, "namespace {name} {{\n#include \"src/{name}.cpp\"\n}}").unwrap();
    }
    text.push_str(
        "\nnamespace {\n\n\
         // Handles of one type with one path.\n\
         template <class V, std::size_t D, iris::Presence P>\n\
         void same(iris::Field<V, D, P> left, iris::Field<V, D, P> right) {\n  \
           if (left.path() != right.path()) {\n    \
             throw std::runtime_error(std::string(left.path()) + \" is not \" +\n                             \
             std::string(right.path()));\n  \
           }\n\
         }\n\n\
         [[maybe_unused]] std::string contents(const char *path) {\n  \
           std::ifstream file(path, std::ios::binary);\n  \
           return {std::istreambuf_iterator<char>(file), {}};\n\
         }\n\n",
    );
    for spec in specs {
        write_run(&mut text, spec);
    }
    text.push_str(
        "template <class F>\n\
         void record(const std::string &out, const std::string &name, F run) {\n  \
           std::string text;\n  \
           std::string extension = \".iris\";\n  \
           try {\n    \
             text = run();\n  \
           } catch (const std::exception &failure) {\n    \
             text = failure.what();\n    \
             extension = \".error\";\n  \
           }\n  \
           std::ofstream file(out + \"/\" + name + extension, std::ios::binary);\n  \
           file << text;\n\
         }\n\n\
         } // namespace\n\n\
         int main(int argc, char **argv) {\n  \
           if (argc != 2) {\n    \
             return 2;\n  \
           }\n  \
           const std::string out = argv[1];\n",
    );
    for spec in specs {
        writeln!(text, "  record(out, \"{0}\", run_{0});", spec.name).unwrap();
    }
    text.push_str("  return 0;\n}\n// NOLINTEND\n");
    text
}

/// The function that builds one spec, compares its handles and returns the
/// spec it prints.
fn write_run(text: &mut String, spec: &Generated) {
    let name = &spec.name;
    writeln!(text, "std::string run_{name}() {{").unwrap();
    writeln!(text, "  auto built = {name}::builder();").unwrap();
    for handle in &spec.handles {
        writeln!(
            text,
            "  same(built.second.{handle}, view_{name}::{handle});"
        )
        .unwrap();
    }
    text.push_str("  std::vector<iris::Library> libraries;\n");
    for library in &spec.libraries {
        let path = format!("{:?}", library.display().to_string());
        writeln!(
            text,
            "  libraries.push_back(iris::Library::parse(contents({path}), {path}));"
        )
        .unwrap();
    }
    // The C++ reader stops at a nesting maximum of its own, which the specs
    // at the limits of the syntax reach: that is a resource stop.
    if !spec.at_limit {
        text.push_str("  static_cast<void>(built.first.build(libraries));\n");
    }
    text.push_str("  return built.first.source();\n}\n\n");
}

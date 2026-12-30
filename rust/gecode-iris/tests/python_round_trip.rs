//! Round-trips every spec of the corpus roots that `iris check` accepts,
//! with its libraries, through the Python builder. Each builder program and the
//! spec's view are generated, checked with `ruff format --check`, `ruff
//! check`, `ty`, and pyright and mypy in strict mode, and run in one Python
//! process, which builds each spec
//! (checking every handle the builder made against the schema), records what
//! it prints, gives each view handle the type and path of the builder's
//! handle of that name, and reads each case through the built spec, comparing
//! what every builder and view handle gives with untyped access. The printed
//! spec must be the original as a syntax tree and must read every case of the
//! original as the case expects. Specs written for the layout rules and names
//! of the backend go the same way, and specs at the nesting limits of the
//! syntax have only their builder programs checked and run.
//!
//! `IRIS_PYTHON` names an interpreter that has `gecode_iris`, ruff, ty,
//! pyright and mypy, such as `python/.venv/bin/python` after the `python/`
//! setup in AGENTS.md.
#[path = "../../iris-gen/tests/equal_operands/mod.rs"]
mod equal_operands;
#[path = "../../iris-gen/tests/layout_forms/mod.rs"]
mod layout_forms;
mod python_reads;
mod round_trip;

use gecode_iris::Spec;
use gecode_iris_cli::{CheckedSpec, check_spec_with_libraries};
use gecode_iris_conformance::compare::compare_manifest_1_0;
use gecode_iris_gen::{Language, builder_code, view_code};
use python_reads::{HELPERS, expect_success, reads, report};
use round_trip::{CorpusSpec, corpus, input_cases, judge, outcome, repository};
use std::{
    ffi::OsString,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Builds each module of the manifest after [`python_reads::HELPERS`],
/// records what it prints or why it failed, and compares its handles with its
/// view's and, on every read that succeeds, with untyped access.
const RUNNER: &str = r#"
import dataclasses
import importlib
import json
import sys

root = pathlib.Path(sys.argv[1])
sys.path.insert(0, str(root / "src"))
sys.setrecursionlimit(100_000)
entries = 0


def data_class(handle):
    """The data API's class of a view's or a builder's handle."""
    return next(cls for cls in type(handle).__mro__ if cls.__module__ == "gecode_iris")


def same(name, left, right):
    """Whether a view handle and a builder handle have one type and path."""
    if data_class(left) is not data_class(right) or (left.path, left._depth, left._maybe) != (
        right.path,
        right._depth,
        right._maybe,
    ):
        print(f"DIFF {name}: {left!r} is not {right!r}")


manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
for entry in manifest:
    name = entry["module"]
    out = root / "out"
    try:
        built, handles = importlib.import_module(name).builder()
        libraries = [
            iris.Library.parse(pathlib.Path(path).read_bytes(), path)
            for path in entry["libraries"]
        ]
        text = built.source()
        spec = built.build(libraries=libraries)
    except Exception as error:  # noqa: BLE001
        (out / f"{name}.error").write_text(f"{type(error).__name__}: {error}")
        continue
    (out / f"{name}.iris").write_bytes(text.encode())
    named = {field.name: getattr(handles, field.name) for field in dataclasses.fields(handles)}
    pairs = []
    if entry["view"]:
        view = importlib.import_module(f"view_{name}")
        declared = {key for key, value in vars(view).items() if isinstance(value, iris.Field)}
        if declared != set(named):
            print(f"DIFF {name}: view handles {sorted(declared)} != {sorted(named)}")
        for key in sorted(declared & set(named)):
            same(f"{name}.{key}", getattr(view, key), named[key])
            pairs.append((f"view.{key}", getattr(view, key)))
    pairs.extend(named.items())
    entries += compare(spec, entry["reads"], pairs, name)
print(f"ENTRIES {entries}")
"#;

/// The lint rules that the repository's Python adds to ruff's defaults.
const RUFF_RULES: &str = "B,I,UP";

/// The stack of the test's thread: analysis and generation of the limit specs
/// recurse deeper than the default stack allows in a debug build.
const STACK: usize = 256 << 20;

/// A spec that went through the builder.
struct Generated {
    /// The original spec.
    path: PathBuf,
    module: String,
    libraries: Vec<PathBuf>,
    /// Whether the module has a view: specs at the limits have none.
    view: bool,
    /// The reads of its cases that can give data, for the runner.
    reads: Vec<serde_json::Value>,
}

#[test]
#[ignore = "needs IRIS_PYTHON, an interpreter with gecode_iris, ruff, ty, pyright and mypy"]
fn accepted_specs_round_trip_through_the_python_builder() {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(round_trip_every_spec)
        .unwrap()
        .join()
        .unwrap();
}

fn round_trip_every_spec() {
    let python = std::env::var_os("IRIS_PYTHON")
        .expect("IRIS_PYTHON names an interpreter with gecode_iris, ruff, ty, pyright and mypy");
    let specs = corpus();
    let project = Project::new(python);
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
        project.generate(&checked, &module, true);
        generated.push(Generated {
            path: spec.path.clone(),
            module,
            libraries: spec.library_paths.clone(),
            view: true,
            reads: reads(&spec.cases),
        });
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
        project.generate(&checked, &module, !at_limit);
        let inputs = match module.as_str() {
            "arm_types" => round_trip::ARM_TYPES_INPUTS,
            "settled_arms" => round_trip::SETTLED_ARMS_INPUTS,
            "section_arms" => round_trip::SECTION_ARMS_INPUTS,
            _ => &[],
        };
        let reads = reads(&input_cases(&path, inputs));
        generated.push(Generated {
            path,
            module,
            libraries: Vec::new(),
            view: !at_limit,
            reads,
        });
    }
    let extra = generated.len() - compared;
    project.check();
    let (entries, mut differences) = project.run(&generated);
    differences.extend(project.compare(&generated));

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
        "Python round trip: compared {compared}, skipped {skipped}, extra {extra}, \
         differences {}, case reads {reads}, handle entries {entries}",
        differences.len()
    );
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

/// Specs beyond the corpus: every layout form at a few widths, operands that
/// print alike, names that Python or the program itself uses, escapes in the
/// blanks of patterns, `!` on boolean literals and arms that give a field
/// different types.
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
    specs.push(("settled_arms".into(), round_trip::SETTLED_ARMS.into()));
    specs.push(("section_arms".into(), round_trip::SECTION_ARMS.into()));
    specs
}

/// Fields, locals and binders named like Python keywords and builtins, the
/// program's own variables and the names it numbers, which the program must
/// rename.
fn own_names() -> String {
    let names = [
        "def",
        "class",
        "lambda",
        "match",
        "case",
        "await",
        "None",
        "True",
        "print",
        "list",
        "str",
        "len",
        "b",
        "s",
        "r",
        "e1",
        "body_1",
        "read_1",
        "block_1",
        "builder",
        "handles",
        "dataclass",
        "data",
        "self",
    ];
    let mut text: String = names.iter().map(|name| format!("{name}: int\n")).collect();
    text.push_str("xs: [2] { a: int }\nlet ib = sum(b in xs: b.a + s)\nlet e2 = ib + def\n");
    text.push_str("ys: [2 as r1] { v: 0..r1 + 1 }\n");
    text
}

/// Specs at the nesting limits of the syntax, whose builder programs must
/// still pass the checks and print them.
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

/// A directory of generated modules, outside the repository.
struct Project {
    root: PathBuf,
    python: OsString,
}

impl Project {
    fn new(python: OsString) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("python-round-trip");
        // Generated files of an earlier run must not survive.
        for directory in ["src", "out", "extra"] {
            let path = root.join(directory);
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(path).unwrap();
        }
        fs::write(
            root.join("pyrightconfig.json"),
            r#"{"include": ["src"], "typeCheckingMode": "strict", "pythonVersion": "3.10"}"#,
        )
        .unwrap();
        fs::write(root.join("run_all.py"), format!("{HELPERS}{RUNNER}")).unwrap();
        Self { root, python }
    }

    fn source(&self, module: &str) -> PathBuf {
        self.root.join("src").join(format!("{module}.py"))
    }

    /// Write the builder program of a checked spec and, with `view`, its view.
    fn generate(&self, checked: &CheckedSpec, module: &str, view: bool) {
        let code = builder_code(&checked.parsed, &checked.analysis, Language::Python)
            .expect("a checked spec lowers");
        fs::write(self.source(module), code).unwrap();
        if view {
            let code = view_code(&checked.parsed, &checked.analysis, Language::Python).unwrap();
            fs::write(self.source(&format!("view_{module}")), code).unwrap();
        }
    }

    fn python(&self) -> Command {
        let mut command = Command::new(&self.python);
        command.current_dir(&self.root);
        command
    }

    /// Format, lint and type-check every module with the settings that the
    /// generated code promises: ruff's defaults for Python 3.10 with the
    /// repository's extra rules, and ty, pyright in strict mode and mypy with
    /// `--strict`, each for Python 3.10.
    fn check(&self) {
        let ruff = ["-m", "ruff"];
        let target = ["--isolated", "--target-version", "py310"];
        let mut format = self.python();
        format
            .args(ruff)
            .args(["format", "--check"])
            .args(target)
            .arg("src");
        expect_success(format, "ruff format --check");
        let mut lint = self.python();
        lint.args(ruff).arg("check").args(target);
        lint.args(["--extend-select", RUFF_RULES, "src"]);
        expect_success(lint, "ruff check");
        let mut types = self.python();
        types.args(["-m", "ty", "check", "--python-version", "3.10", "--python"]);
        types.arg(&self.python).arg("src");
        expect_success(types, "ty check");
        let mut pyright = self.python();
        pyright.args(["-m", "pyright", "--pythonpath"]);
        pyright.arg(&self.python).arg("-p").arg(&self.root);
        expect_success(pyright, "pyright");
        let mut mypy = self.python();
        mypy.args(["-m", "mypy", "--strict", "--python-version", "3.10", "src"]);
        expect_success(mypy, "mypy");
    }

    /// Run every builder in one process, and return the number of handle
    /// entries compared and the differences found.
    fn run(&self, specs: &[Generated]) -> (usize, Vec<String>) {
        let manifest: Vec<_> = specs
            .iter()
            .map(|spec| {
                serde_json::json!({
                    "module": spec.module,
                    "view": spec.view,
                    "libraries": spec.libraries,
                    "reads": spec.reads,
                })
            })
            .collect();
        let manifest = serde_json::to_string(&manifest).unwrap();
        fs::write(self.root.join("manifest.json"), manifest).unwrap();
        let mut run = self.python();
        run.args(["-I", "run_all.py"]).arg(&self.root);
        report(&expect_success(run, "the builders"))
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
}

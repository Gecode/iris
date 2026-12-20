//! Generates a Python view of every corpus spec that `iris check` accepts,
//! with its libraries, plus specs whose handles are dynamic, possibly absent,
//! escaped or long, and holds the views to what they promise:
//!
//! - every view passes `ruff format --check`, `ruff check` and `ty check` as
//!   generated, with the settings that generated builders promise;
//! - pyright in strict mode and mypy with `--strict` accept the views and a
//!   file that pins, with `assert_type`, the type of `data[handle]` for each
//!   handle;
//! - one Python program reads each case and compares what every handle gives
//!   with untyped access, so a handle that promises the wrong value type,
//!   depth or presence fails, since `data[handle]` checks them.
//!
//! `IRIS_PYTHON` names an interpreter that has `gecode_iris`, ruff, ty,
//! pyright and mypy, such as `python/.venv/bin/python` after the `python/`
//! setup in AGENTS.md.
mod python_reads;
mod round_trip;

use gecode_iris_cli::check_spec_with_libraries;
use gecode_iris_gen::program::{Cell, Value};
use gecode_iris_gen::view::{HandleSpec, handles, view};
use gecode_iris_gen::{Language, view_code};
use python_reads::{HELPERS, expect_success, reads, report};
use round_trip::corpus;
use std::{
    ffi::OsString,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// A view module, the handles it declares, and what the runner reads
/// through it.
struct Module {
    name: String,
    handles: Vec<HandleSpec>,
    spec: PathBuf,
    libraries: Vec<PathBuf>,
    reads: Vec<serde_json::Value>,
}

/// Specs beyond the corpus, each with the inputs it reads: variant arms that
/// disagree, more arrays than a typed handle has, sections that may leave a
/// field absent, names that Python has, and long names.
fn extra_specs() -> Vec<(&'static str, String, Vec<String>)> {
    let arms = "m: choice {\n  \"a\" => a { y: int }\n  \"b\" => b { y: float }\n}\n\
                k: choice {\n  \"a\" => a { z: [1] int }\n  \"b\" => b { z: int }\n}\n";
    let deep = format!("a: {}int\nb: {}int\n", "[1] ".repeat(9), "[1] ".repeat(8));
    let sections = "kind: word\nsections until eof {\n  optional s: \"S\" [2] int\n  \
                    required when kind == \"t\" t: \"T\" { v: float }\n}\n\
                    check present(s) || kind == \"t\" \"s or t\"\n";
    let names = [
        "def", "None", "list", "str", "b", "l", "match", "case", "__init__", "e1", "declared",
        "aB", "print", "await",
    ];
    let mut spellings: String = names.iter().map(|name| format!("{name}: int\n")).collect();
    spellings.push_str("r: { lambda: int, Any: word }\n");
    let spelled: String = (1..=names.len() + 1).map(|n| format!("{n} ")).collect();
    vec![
        (
            "arms",
            arms.to_owned(),
            vec!["a 1 a 2\n".into(), "b 2.5 b 3\n".into()],
        ),
        ("deep", deep, vec!["1 2\n".into()]),
        (
            "sections",
            sections.to_owned(),
            vec!["x\nS 1 2\n".into(), "t\nT 2.5\n".into()],
        ),
        ("spellings", spellings, vec![format!("{spelled}w\n")]),
        ("widths", widths(), vec![widths_input()]),
    ]
}

/// Reaches beyond the widest identifier and past a full line of the string.
const LONGEST_NAME: usize = 100;

/// Names of every length around the widths where a declaration changes
/// layout, for each kind of handle type, the widest among them.
fn widths() -> String {
    let mut spec = String::from("c: int\n");
    for length in 1..=LONGEST_NAME {
        let name = "n".repeat(length);
        writeln!(spec, "{name}_i: int").unwrap();
        writeln!(spec, "{name}_f: [1] [1] [1] float").unwrap();
        writeln!(spec, "{name}_d: {}int", "[1] ".repeat(9)).unwrap();
        writeln!(spec, "sections until \"E{length}\" {{").unwrap();
        writeln!(spec, "  optional {name}_s: \"S\" word").unwrap();
        writeln!(
            spec,
            "  optional {name}_m: \"M\" {}float\n}}",
            "[1] ".repeat(8)
        )
        .unwrap();
    }
    spec
}

/// An input of [`widths`].
fn widths_input() -> String {
    let mut input = String::from("1\n");
    for length in 1..=LONGEST_NAME {
        writeln!(input, "1 1.5 2\nS w\nM 2.5\nE{length}").unwrap();
    }
    input
}

#[test]
#[ignore = "needs IRIS_PYTHON, an interpreter with gecode_iris, ruff, ty, pyright and mypy"]
fn python_views_type_check_and_read_the_same_data_as_untyped_access() {
    let python = std::env::var_os("IRIS_PYTHON")
        .expect("IRIS_PYTHON names an interpreter with gecode_iris, ruff, ty, pyright and mypy");
    let project = Project::new(python);
    let mut modules = Vec::new();
    for spec in corpus() {
        let Some(libraries) = spec.libraries() else {
            continue;
        };
        let origin = spec.path.to_string_lossy();
        let Ok(checked) = check_spec_with_libraries(&spec.bytes, &origin, &libraries) else {
            continue;
        };
        let name = format!("view_{}", modules.len());
        let code = view_code(&checked.parsed, &checked.analysis, Language::Python).unwrap();
        fs::write(project.source(&name), code).unwrap();
        modules.push(Module {
            name,
            handles: handles(view(&checked.analysis).unwrap().schema),
            spec: spec.path.clone(),
            libraries: spec.library_paths.clone(),
            reads: reads(&spec.cases),
        });
    }
    assert!(
        modules.len() >= 130,
        "too few accepted specs: {}",
        modules.len()
    );
    for (name, text, inputs) in extra_specs() {
        modules.push(project.write_extra(name, &text, &inputs));
    }

    project.check_style(&modules);
    project.write_typed_access(&modules);
    project.check_types(&modules);
    let (entries, differences) = project.compare(&modules);
    let reads: usize = modules.iter().map(|module| module.reads.len()).sum();
    println!(
        "Python views: {} modules, {reads} reads, {entries} entries compared",
        modules.len()
    );
    for difference in &differences {
        println!("DIFF {difference}");
    }
    assert!(differences.is_empty(), "{} differences", differences.len());
}

/// What `data[handle]` gives for `handle`, as a type that `assert_type`
/// compares: a list for each array, with `| None` at each position of a
/// handle that is possibly absent.
fn value_type(handle: &HandleSpec) -> String {
    let leaf = match handle.value {
        Value::Int | Value::BigInt => "int",
        Value::Float => "float",
        Value::Bool => "bool",
        Value::Str => "str",
        Value::Record => "iris.Record",
        Value::Matrix(Cell::Float) => "iris.Matrix[float]",
        Value::Matrix(_) => "iris.Matrix[int]",
        Value::Dyn => return "Any".into(),
    };
    let Some(depth) = handle.depth else {
        return "Any".into();
    };
    let maybe = |text: String| {
        if handle.maybe {
            format!("{text} | None")
        } else {
            text
        }
    };
    let mut text = maybe(leaf.to_owned());
    for _ in 0..depth {
        text = maybe(format!("list[{text}]"));
    }
    text
}

/// The identifiers of a generated module, in the order of its handles: each
/// declaration starts a line with `identifier = `.
fn identifiers(source: &str, handles: &[HandleSpec]) -> Vec<String> {
    let identifiers: Vec<String> = source
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .map(|(identifier, _)| identifier)
        .filter(|identifier| {
            identifier
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .map(str::to_owned)
        .collect();
    assert_eq!(identifiers.len(), handles.len(), "{source}");
    identifiers
}

/// Imports each view of the manifest after [`HELPERS`] and compares its
/// handles with untyped access on each read of its spec.
const COMPARE: &str = r#"
import importlib
import json
import sys

root = pathlib.Path(sys.argv[1])
sys.path.insert(0, str(root / "src"))
entries = 0
manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
# The views import only the data API.
for entry in manifest:
    importlib.import_module(entry["module"])
if "gecode_iris.build" in sys.modules:
    print("DIFF a view imports gecode_iris.build")
for entry in manifest:
    name = entry["module"]
    libraries = [
        iris.Library.parse(pathlib.Path(path).read_bytes(), path) for path in entry["libraries"]
    ]
    spec = iris.Spec.load(entry["spec"], libraries=libraries)
    view = importlib.import_module(name)
    pairs = sorted((key, value) for key, value in vars(view).items() if isinstance(value, iris.Field))
    if len(pairs) != entry["handles"]:
        print(f"DIFF {name}: {len(pairs)} handles, not {entry['handles']}")
    entries += compare(spec, entry["reads"], pairs, name)
print(f"ENTRIES {entries}")
"#;

/// A directory of generated views, outside the repository.
struct Project {
    root: PathBuf,
    python: OsString,
}

impl Project {
    fn new(python: OsString) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("python-views");
        // Files of an earlier run must not survive.
        for directory in ["src", "extra"] {
            let path = root.join(directory);
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(path).unwrap();
        }
        fs::write(root.join("compare.py"), format!("{HELPERS}{COMPARE}")).unwrap();
        fs::write(
            root.join("pyrightconfig.json"),
            r#"{"typeCheckingMode": "strict", "pythonVersion": "3.10", "executionEnvironments": [{"root": "src"}]}"#,
        )
        .unwrap();
        Self { root, python }
    }

    fn source(&self, module: &str) -> PathBuf {
        self.root.join("src").join(format!("{module}.py"))
    }

    /// The view of a spec beyond the corpus, with its inputs.
    fn write_extra(&self, name: &str, text: &str, inputs: &[String]) -> Module {
        let spec = self.root.join("extra").join(format!("{name}.iris"));
        fs::write(&spec, text).unwrap();
        let checked = check_spec_with_libraries(text.as_bytes(), name, &[])
            .unwrap_or_else(|error| panic!("{name}: {error}\n{text}"));
        let code = view_code(&checked.parsed, &checked.analysis, Language::Python).unwrap();
        fs::write(self.source(name), code).unwrap();
        let reads = inputs
            .iter()
            .enumerate()
            .map(|(number, input)| {
                let path = self.root.join("extra").join(format!("{name}_{number}.txt"));
                fs::write(&path, input).unwrap();
                serde_json::json!({
                    "input": path,
                    "params": {},
                    "operation": "read",
                    "selector": null,
                })
            })
            .collect();
        Module {
            name: name.to_owned(),
            handles: handles(view(&checked.analysis).unwrap().schema),
            spec,
            libraries: Vec::new(),
            reads,
        }
    }

    /// A module that pins the type of `data[handle]` for every handle.
    fn write_typed_access(&self, modules: &[Module]) {
        let mut text = String::from(
            "from typing import Any\n\nfrom typing_extensions import assert_type\n\n\
             import gecode_iris as iris\n\n",
        );
        // A module without handles has nothing to pin.
        let modules: Vec<&Module> = modules
            .iter()
            .filter(|module| !module.handles.is_empty())
            .collect();
        for module in &modules {
            writeln!(text, "import {}", module.name).unwrap();
        }
        for module in &modules {
            let name = &module.name;
            writeln!(text, "\n\ndef check_{name}(data: iris.Data) -> None:").unwrap();
            let source = fs::read_to_string(self.source(name)).unwrap();
            let identifiers = identifiers(&source, &module.handles);
            for (identifier, handle) in identifiers.iter().zip(&module.handles) {
                let expected = value_type(handle);
                writeln!(
                    text,
                    "    assert_type(data[{name}.{identifier}], {expected})"
                )
                .unwrap();
            }
        }
        fs::write(self.source("typed_access"), text).unwrap();
    }

    fn views(&self, modules: &[Module]) -> Vec<PathBuf> {
        modules
            .iter()
            .map(|module| self.source(&module.name))
            .collect()
    }

    fn python(&self) -> Command {
        let mut command = Command::new(&self.python);
        command.current_dir(&self.root);
        command
    }

    /// Format, lint and type-check every view with the settings that
    /// generated code promises: ruff's defaults for Python 3.10 with the
    /// repository's extra rules, and ty for Python 3.10.
    fn check_style(&self, modules: &[Module]) {
        let target = ["--isolated", "--target-version", "py310"];
        let mut format = self.python();
        format
            .args(["-m", "ruff", "format", "--check"])
            .args(target);
        format.args(self.views(modules));
        expect_success(format, "ruff format --check");
        let mut lint = self.python();
        lint.args(["-m", "ruff", "check", "--extend-select", "B,I,UP"])
            .args(target);
        lint.args(self.views(modules));
        expect_success(lint, "ruff check");
        let mut types = self.python();
        types.args(["-m", "ty", "check", "--python-version", "3.10", "--python"]);
        types.arg(&self.python).args(self.views(modules));
        expect_success(types, "ty check");
    }

    /// pyright and mypy, both strict, on the views and the typed accesses.
    fn check_types(&self, modules: &[Module]) {
        let mut files = self.views(modules);
        files.push(self.source("typed_access"));
        let mut pyright = self.python();
        pyright.args(["-m", "pyright", "--pythonpath"]);
        pyright
            .arg(&self.python)
            .arg("-p")
            .arg(&self.root)
            .args(&files);
        expect_success(pyright, "pyright");
        let mut mypy = self.python();
        mypy.args(["-m", "mypy", "--strict", "--python-version", "3.10"]);
        mypy.current_dir(self.root.join("src")).args(&files);
        expect_success(mypy, "mypy");
    }

    /// Runs the comparison program and returns the number of entries it
    /// compared and the differences it found.
    fn compare(&self, modules: &[Module]) -> (usize, Vec<String>) {
        let manifest: Vec<_> = modules
            .iter()
            .map(|module| {
                serde_json::json!({
                    "module": module.name,
                    "spec": module.spec,
                    "libraries": module.libraries,
                    "handles": module.handles.len(),
                    "reads": module.reads,
                })
            })
            .collect();
        let manifest = serde_json::to_string(&manifest).unwrap();
        fs::write(self.root.join("manifest.json"), manifest).unwrap();
        let mut run = self.python();
        run.args(["-I", "compare.py"]).arg(&self.root);
        report(&expect_success(run, "the comparison"))
    }
}

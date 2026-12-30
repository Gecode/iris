//! Round-trips every 1.0 case spec that `iris check` accepts, with its
//! libraries, through the TypeScript builder. Each builder program and the
//! spec's view are generated, checked with oxfmt and oxlint and type-checked
//! with tsc under the settings of `typescript/`, so every handle that the
//! program returns has the type that its `Handles` interface declares. Node
//! then builds each spec, which checks every handle that a statement
//! returned against the schema, compares the program's handles with the
//! view's, and prints the spec. The printed spec must be the original as a
//! syntax tree, and must read every case of the original as the case
//! expects. Specs written for the layout rules of the backends, and for the
//! names that TypeScript or the program keeps, go the same way. Specs at the
//! nesting limits of the syntax skip oxfmt and their views. The program of
//! 256 nested blocks is type-checked only, in `src/deep`, which the runner
//! leaves alone: Node's type stripping traps on it, and so does the
//! WebAssembly module's parse of the spec.
//!
//! The programs go to one directory outside the repository, which resolves
//! `gecode-iris` to `typescript/` through a link (see `typescript_project`),
//! so each tool checks every program in one run, and
//! `typescript/test/round-trip-runner.ts` runs them all in one Node process.
//! It needs Node 22.18 or later, `npm ci` and `npm run build` in `typescript/`.
#[path = "../../iris-gen/tests/equal_operands/mod.rs"]
mod equal_operands;
#[path = "../../iris-gen/tests/layout_forms/mod.rs"]
mod layout_forms;
mod round_trip;
mod typescript_project;

use gecode_iris::Spec;
use gecode_iris_cli::{CheckedSpec, check_spec_with_libraries};
use gecode_iris_conformance::compare::compare_manifest_1_0;
use gecode_iris_gen::{Language, builder_code, view_code};
use round_trip::{CorpusSpec, corpus, judge, outcome, repository};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};
use typescript_project::TypeScriptProject;

/// The stack of the test's thread: analysis and generation of the limit specs
/// recurse deeper than the default stack allows in a debug build.
const STACK: usize = 256 << 20;

#[test]
#[ignore = "needs Node and the built package in typescript/"]
fn accepted_specs_round_trip_through_the_typescript_builder() {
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
    /// The program's name, also its file's and its output's stem.
    program: String,
    /// Whether the spec is at the nesting limits, which skips oxfmt.
    at_limit: bool,
    /// Whether Node runs the program, which it does unless it is in
    /// `src/deep`.
    runs: bool,
}

fn round_trip_every_spec() {
    let specs = corpus();
    let project = TypeScriptProject::new("typescript-round-trip", &["out", "extra"]);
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
        let program = format!("spec{}", generated.len());
        let source = project.source(&program);
        write_program(&project, &checked, &source, &spec.library_paths, false);
        generated.push(Generated {
            path: spec.path.clone(),
            program,
            at_limit: false,
            runs: true,
        });
        accepted.push(spec);
    }
    let compared = generated.len();
    let extras = extra_specs().into_iter().map(|spec| (spec, false));
    let limits = limit_specs().into_iter().map(|spec| (spec, true));
    let deep = project.root.join("src/deep");
    fs::create_dir_all(&deep).unwrap();
    for ((name, text), at_limit) in extras.chain(limits) {
        let path = project.root.join("extra").join(format!("{name}.iris"));
        fs::write(&path, &text).unwrap();
        let checked = check_spec_with_libraries(text.as_bytes(), &name, &[])
            .unwrap_or_else(|error| panic!("extra spec {name}: {error}\n{text}"));
        let program = format!("spec{}", generated.len());
        let runs = !UNRUN.contains(&name.as_str());
        let source = if runs {
            project.source(&program)
        } else {
            deep.join(format!("{program}.ts"))
        };
        write_program(&project, &checked, &source, &[], at_limit);
        generated.push(Generated {
            path,
            program,
            at_limit,
            runs,
        });
    }
    let extra = generated.len() - compared;

    let mut styled = Vec::new();
    for spec in generated.iter().filter(|spec| !spec.at_limit) {
        styled.push(project.source(&spec.program));
        styled.push(project.source(&format!("view_{}", spec.program)));
    }
    project.check_style(&styled);
    project.check_types();
    let runner = project.package.join("test/round-trip-runner.ts");
    let (src, out) = (project.root.join("src"), project.root.join("out"));
    project.node("node", &runner, &[&src, &out]);

    let run: Vec<&Generated> = generated.iter().filter(|spec| spec.runs).collect();
    let mut differences = compare(&out, &run, &project.root);
    let mut reads = 0;
    for (spec, generated) in accepted.iter().zip(&generated) {
        let Ok(printed) = fs::read(out.join(format!("{}.iris", generated.program))) else {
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
        "TypeScript builder round trip: compared {compared}, skipped {skipped}, extra {extra}, \
         differences {}, case reads {reads}",
        differences.len()
    );
    for difference in &differences {
        println!("DIFF {difference}");
    }
    assert_eq!(compared + skipped, specs.len());
    assert!(compared >= 130, "too few accepted specs: {compared}");
    assert!(differences.is_empty(), "{} differences", differences.len());
}

/// Write the builder program of a checked spec to `source`, beside it its
/// view unless the spec is at the limits, and the list of its libraries if
/// it has any.
fn write_program(
    project: &TypeScriptProject,
    checked: &CheckedSpec,
    source: &Path,
    libraries: &[PathBuf],
    at_limit: bool,
) {
    let code = builder_code(&checked.parsed, &checked.analysis, Language::TypeScript)
        .expect("a checked spec lowers");
    fs::write(source, code).unwrap();
    let program = source.file_stem().unwrap().to_string_lossy();
    if !at_limit {
        let view = view_code(&checked.parsed, &checked.analysis, Language::TypeScript).unwrap();
        fs::write(project.source(&format!("view_{program}")), view).unwrap();
    }
    if !libraries.is_empty() {
        let mut list = String::new();
        for library in libraries {
            writeln!(list, "{}", fs::canonicalize(library).unwrap().display()).unwrap();
        }
        fs::write(source.with_extension("libraries"), list).unwrap();
    }
}

/// The printed specs that failed, or that differ from their originals as
/// syntax trees.
fn compare(out: &Path, specs: &[&Generated], root: &Path) -> Vec<String> {
    let mut differences = Vec::new();
    let mut manifest = String::new();
    for spec in specs {
        let error = out.join(format!("{}.error", spec.program));
        if let Ok(message) = fs::read_to_string(&error) {
            differences.push(format!("{}: builder: {message}", spec.path.display()));
            continue;
        }
        let printed = out.join(format!("{}.iris", spec.program));
        writeln!(manifest, "{}\t{}", spec.path.display(), printed.display()).unwrap();
    }
    let path = root.join("manifest.tsv");
    fs::write(&path, manifest).unwrap();
    let specification = repository().join("spec/1.0");
    let batch = compare_manifest_1_0(&path, &specification).unwrap();
    differences.extend(batch.differences.iter().map(ToString::to_string));
    differences
}

/// Lengths of names and text for every layout form, on either side of the
/// widths where a call, then a line, is full.
const LAYOUT_LENGTHS: &[usize] = &[1, 16, 33, 56, 72, 96];

/// Specs beyond the corpus: every layout form at a few widths, operands that
/// a linter could take for mistakes, names that TypeScript or the program
/// keeps, text that a string or template escapes, and floats that a linter
/// takes for constants of `Math`, escapes in the blanks of patterns, `!`
/// on boolean literals and arms that give a field different types.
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
    specs.push(("text".into(), text()));
    // oxlint's `oxc/approx-constant` refuses the first two.
    let floats = "x = 3.141592653589793\ny = -2.7183\nz = 3.14\n";
    specs.push(("floats".into(), floats.into()));
    specs
}

/// Fields, locals, binders and indices named like JavaScript's reserved
/// words and restricted globals, the builder API, the program's own and
/// numbered names, and names whose handles a view exports under an alias,
/// at the root and in blocks whose functions return them.
fn own_names() -> String {
    let names = [
        "return",
        "in",
        "function",
        "await",
        "yield",
        "undefined",
        "NaN",
        "Infinity",
        "arguments",
        "eval",
        "globalThis",
        "b",
        "s1",
        "a2",
        "e1",
        "k1",
        "o1",
        "t1",
        "h1",
        "p",
        "Int",
        "lit",
        "range",
        "over",
        "sum",
        "Field",
        "SpecBuilder",
        "Handles",
        "handles",
        "builder",
        "process",
        "constructor",
        "toString",
        "__proto__",
        "_name",
        "name_",
        "name",
    ];
    let mut text: String = names.iter().map(|name| format!("{name}: int\n")).collect();
    text.push_str("xs: [2] { a: int, default: int }\n");
    text.push_str("let new = sum(b in xs: b.a + s1)\n");
    text.push_str("ys: [2 as class] { v: 0..class + 1, enum: { var: int } }\n");
    text.push_str("check all(this in ys: this.v >= 0) \"\"\n");
    text
}

/// Strings and patterns with both quotes, backslashes, backticks, `${` and
/// characters beyond ASCII, and a check message wider than a line.
fn text() -> String {
    let mut text = String::from("comment \"#\" \"`\"\n");
    text.push_str("line \"say \\\"hi\\\" it's `x` ${{y}} $5 \\\\ caf\u{e9} \u{1f600} {n:int}\"\n");
    text.push_str("check n != 0 \"`x` ${n} \\\\ caf\u{e9} \u{1f600}\"\n");
    text.push_str("w: word\ncheck w != \"it's \\\"`${x}`\\\"\" \"\\\\\"\n");
    text.push_str(&format!(
        "check n > 0 \"{}\"\n",
        "a message wider than a line ".repeat(5)
    ));
    text
}

/// The limit specs whose programs are type-checked only.
const UNRUN: &[&str] = &["limit_blocks"];

/// Specs at the nesting limits of the syntax, whose builder programs must
/// still type-check and, but for those of `UNRUN`, print them.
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

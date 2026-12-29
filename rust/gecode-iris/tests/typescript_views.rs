//! Generates a TypeScript view of every 1.0 case spec that `iris check`
//! accepts, with its libraries, plus specs of unusual names, open depths and
//! every width of declaration, and holds them to what they promise:
//!
//! - every view passes oxfmt's check and oxlint as generated, with the
//!   settings of `typescript/`;
//! - tsc, with the settings of `typescript/`, accepts the views and a program
//!   that pins, with a type equality, what `data.get(handle)` and
//!   `data.get(handle, { bigint: true })` give for each handle;
//! - that program reads each case that gives data and compares what every
//!   handle gives with untyped access to the same entry, checks each
//!   position's presence and value type, and that every root field has a
//!   handle.
//!
//! It is ignored by default, as the TypeScript builder round trip is, since
//! it needs Node 22.18 or later, `npm ci` and `npm run build` in
//! `typescript/`; CI runs it with `--ignored` after that build.
mod round_trip;
mod typescript_project;

use gecode_iris::Spec;
use gecode_iris_cli::{CheckedSpec, check_spec_with_libraries};
use gecode_iris_conformance::case::{Operation, Selector};
use gecode_iris_gen::program::{Cell, Value};
use gecode_iris_gen::view::{HandleSpec, handles, view};
use gecode_iris_gen::{Language, view_code};
use round_trip::{ARM_TYPES, ARM_TYPES_INPUTS, corpus, outcome};
use std::{fmt::Write as _, fs, path::Path};
use typescript_project::TypeScriptProject;

/// A view module and the handles it declares, by export name.
struct Module {
    name: String,
    handles: Vec<HandleSpec>,
}

/// JavaScript's reserved and strict-mode words that Iris allows, globals
/// that a declaration would hide, the fields of a handle and names of
/// `Object.prototype`, and names that start or end with underscores.
const SPELLINGS: &[&str] = &[
    "break",
    "case",
    "class",
    "const",
    "default",
    "delete",
    "enum",
    "export",
    "function",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "this",
    "typeof",
    "void",
    "with",
    "yield",
    "static",
    "implements",
    "interface",
    "package",
    "await",
    "arguments",
    "eval",
    "globalThis",
    "undefined",
    "NaN",
    "Infinity",
    "Handle",
    "path",
    "valueType",
    "depth",
    "presence",
    "any",
    "string",
    "number",
    "constructor",
    "toString",
    "hasOwnProperty",
    "__proto__",
    "_a",
    "a_",
    "_a_b_",
    "aB",
];

/// Reaches beyond the widest identifier and past a full line.
const LONGEST_NAME: usize = 130;

/// The names of [`SPELLINGS`] as fields of the root.
fn spellings() -> (String, String) {
    let spec: String = SPELLINGS
        .iter()
        .map(|name| format!("{name}: int\n"))
        .collect();
    let input = vec!["1"; SPELLINGS.len()].join(" ");
    (spec, format!("{input}\n"))
}

/// Depths beyond the deepest that a handle states, required and optional,
/// and arms of a choice that disagree.
fn deep() -> (String, String) {
    let arrays = "[1] ".repeat(9);
    let spec = format!(
        "v: {arrays}int\nm: choice {{\n  \"a\" => a {{ x: int }}\n  \"b\" => b {{ x: word }}\n}}\n\
         sections until eof {{\n  optional w: after \"W\" {arrays}word\n}}\n"
    );
    (spec, "1\na 2\nW\nx\n".to_owned())
}

/// Names of every length around the widths where a declaration changes
/// layout, for each kind of handle type, the widest among them.
fn widths() -> (String, String) {
    let mut spec = String::new();
    let mut input = String::new();
    for length in 1..=LONGEST_NAME {
        let name = "n".repeat(length);
        writeln!(spec, "{name}_i: int").unwrap();
        writeln!(spec, "{name}_f: [1] [1] [1] float").unwrap();
        writeln!(spec, "{name}_o: {}word", "[1] ".repeat(9)).unwrap();
        input.push_str("1 1.5 o\n");
    }
    spec.push_str("sections until eof {\n");
    for length in 1..=LONGEST_NAME {
        let name = "n".repeat(length);
        writeln!(spec, "  optional {name}_s: \"S{length}\" word").unwrap();
        writeln!(
            spec,
            "  optional {name}_d: after \"D{length}\" [1] [1] [1] float"
        )
        .unwrap();
    }
    spec.push_str("}\n");
    input.push_str("S1 w\nD2\n1.5\n");
    (spec, input)
}

#[test]
#[ignore = "needs Node and the built package in typescript/"]
fn typescript_views_type_check_and_read_the_same_data_as_untyped_access() {
    let project = TypeScriptProject::new("typescript-views", &["extra"]);
    let mut modules = Vec::new();
    let mut manifest = Vec::new();
    let mut expected_reads = 0;
    for spec in corpus() {
        let Some(libraries) = spec.libraries() else {
            continue;
        };
        let origin = spec.path.to_string_lossy();
        let Ok(checked) = check_spec_with_libraries(&spec.bytes, &origin, &libraries) else {
            continue;
        };
        let parsed = Spec::parse_with_libraries(&spec.bytes, &origin, &libraries).unwrap();
        let module = write_view(&project, &format!("view{}", modules.len()), &checked);
        let library_paths: Vec<String> = spec
            .library_paths
            .iter()
            .map(|path| canonical(path))
            .collect();
        for case in &spec.cases {
            if case.operation == Operation::Catalog {
                continue;
            }
            let (_, data) = outcome(&parsed, case);
            let Some(input) = case.input.as_ref().filter(|_| !data.is_empty()) else {
                continue;
            };
            expected_reads += data.len();
            let params: serde_json::Value =
                serde_json::from_str(case.params.as_deref().unwrap_or("{}")).unwrap();
            manifest.push(serde_json::json!({
                "module": module.name,
                "spec": canonical(&spec.path),
                "libraries": library_paths,
                "input": canonical(input),
                "params": params,
                "selector": case.selector.as_ref().map(selector),
                "all": case.operation == Operation::ReadAll,
            }));
        }
        modules.push(module);
    }
    let corpus_modules = modules.len();
    assert!(
        corpus_modules >= 130,
        "too few accepted specs: {corpus_modules}"
    );
    assert!(expected_reads >= 100, "too few reads: {expected_reads}");
    let mut extras = vec![
        ("spellings".to_owned(), spellings()),
        ("deep".to_owned(), deep()),
        ("widths".to_owned(), widths()),
    ];
    for (number, input) in ARM_TYPES_INPUTS.iter().enumerate() {
        let name = format!("arm_types_{number}");
        extras.push((name, (ARM_TYPES.to_owned(), (*input).to_owned())));
    }
    for (name, (spec, input)) in extras {
        let name = name.as_str();
        let checked = check_spec_with_libraries(spec.as_bytes(), name, &[])
            .unwrap_or_else(|error| panic!("extra spec {name}: {error}\n{spec}"));
        let spec_path = project.root.join("extra").join(format!("{name}.iris"));
        let input_path = project.root.join("extra").join(format!("{name}.txt"));
        fs::write(&spec_path, &spec).unwrap();
        fs::write(&input_path, &input).unwrap();
        let module = write_view(&project, &format!("view_{name}"), &checked);
        expected_reads += 1;
        manifest.push(serde_json::json!({
            "module": module.name,
            "spec": canonical(&spec_path),
            "libraries": [],
            "input": canonical(&input_path),
            "params": {},
            "selector": null,
            "all": false,
        }));
        modules.push(module);
    }

    let views: Vec<_> = modules
        .iter()
        .map(|module| project.source(&module.name))
        .collect();
    project.check_style(&views);
    write_compare(&project, &modules);
    project.check_types();
    let manifest_path = project.root.join("manifest.json");
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();
    let summary = project.node("compare", &project.source("compare"), &[&manifest_path]);
    let summary = summary.trim();
    println!("TypeScript views: {} modules, {summary}", modules.len());
    assert!(
        summary.starts_with(&format!("{expected_reads} reads, ")),
        "{summary}"
    );
}

fn canonical(path: &Path) -> String {
    fs::canonicalize(path).unwrap().display().to_string()
}

/// A case's selector as the TypeScript package takes it.
fn selector(selector: &Selector) -> serde_json::Value {
    match selector {
        Selector::Index(index) => serde_json::json!({ "index": index }),
        Selector::KeyInt(key) => serde_json::json!({ "key": key }),
        Selector::KeyString(key) => serde_json::json!({ "key": key }),
    }
}

fn write_view(project: &TypeScriptProject, name: &str, checked: &CheckedSpec) -> Module {
    let code = view_code(&checked.parsed, &checked.analysis, Language::TypeScript).unwrap();
    fs::write(project.source(name), code).unwrap();
    Module {
        name: name.to_owned(),
        handles: handles(view(&checked.analysis).unwrap().schema),
    }
}

/// What `data.get(handle)` gives for `handle`, with integers as `bigint`
/// when `bigint` is set, as a TypeScript type.
fn value_type(handle: &HandleSpec, bigint: bool) -> String {
    let (integer, open) = if bigint {
        ("bigint", "BigIntValue")
    } else {
        ("number", "Value")
    };
    let leaf = match handle.value {
        Value::Int | Value::BigInt => integer.to_owned(),
        Value::Float => "number".to_owned(),
        Value::Bool => "boolean".to_owned(),
        Value::Str => "string".to_owned(),
        Value::Record if bigint => "BigIntRecordValue".to_owned(),
        Value::Record => "RecordValue".to_owned(),
        Value::Matrix(Cell::Float) => "number[][]".to_owned(),
        Value::Matrix(_) => format!("{integer}[][]"),
        Value::Dyn => open.to_owned(),
    };
    let nested = match handle.depth {
        None => open.to_owned(),
        Some(depth) => (0..depth).fold(leaf, |inner, _| {
            if handle.maybe {
                format!("({inner} | null)[]")
            } else {
                format!("{inner}[]")
            }
        }),
    };
    if handle.maybe {
        format!("{nested} | undefined")
    } else {
        nested
    }
}

/// The comparison program: it reads each read of the manifest and compares
/// every handle of its view with untyped access, checks the presence and
/// value type of each position, and that every root field has a handle.
const COMPARE: &str = r#"import { readFileSync } from "node:fs";
import { inspect, isDeepStrictEqual } from "node:util";
import {
  type BigIntRecordValue,
  type BigIntValue,
  type Data,
  type Handle,
  Library,
  type RecordValue,
  type Selector,
  Spec,
  type Value,
} from "gecode-iris";
// IMPORTS

type IsAny<T> = 0 extends 1 & T ? true : false;
type Equal<A, B> =
  IsAny<A> extends IsAny<B> ? ([A] extends [B] ? ([B] extends [A] ? true : false) : false) : false;
function same<A, B>(check: Equal<A, B>): void {
  void check;
}

/** What `access` gives: its value, or that it fails. */
function outcome(access: () => unknown): { value: unknown } | "fails" {
  try {
    return { value: access() };
  } catch {
    return "fails";
  }
}

interface Read {
  readonly module: string;
  readonly spec: string;
  readonly libraries: string[];
  readonly input: string;
  readonly params: Record<string, string>;
  readonly selector: Selector | undefined;
  readonly all: boolean;
}

function field(value: object, name: string): unknown {
  return Reflect.get(value, name);
}

function text(value: unknown, what: string): string {
  if (typeof value !== "string") {
    throw new TypeError(`${what} is not a string`);
  }
  return value;
}

/** The reads of the manifest that the test wrote. */
function reads(path: string): Read[] {
  const manifest: unknown = JSON.parse(readFileSync(path, "utf8"));
  if (!Array.isArray(manifest)) {
    throw new TypeError("the manifest is not an array");
  }
  return manifest.map((item: unknown): Read => {
    if (typeof item !== "object" || item === null) {
      throw new TypeError("a read is not an object");
    }
    const libraries: unknown = field(item, "libraries");
    const params: unknown = field(item, "params");
    if (!Array.isArray(libraries) || typeof params !== "object" || params === null) {
      throw new TypeError("a read has no libraries or params");
    }
    return {
      module: text(field(item, "module"), "module"),
      spec: text(field(item, "spec"), "spec"),
      libraries: libraries.map((library: unknown) => text(library, "library")),
      input: text(field(item, "input"), "input"),
      params: Object.fromEntries(
        Object.entries(params).map(([name, value]: [string, unknown]) => [name, text(value, name)]),
      ),
      selector: selectorOf(field(item, "selector")),
      all: field(item, "all") === true,
    };
  });
}

function selectorOf(selector: unknown): Selector | undefined {
  if (typeof selector !== "object" || selector === null) {
    return undefined;
  }
  const index: unknown = field(selector, "index");
  if (typeof index === "number") {
    return { index };
  }
  const key: unknown = field(selector, "key");
  if (typeof key === "number" || typeof key === "string") {
    return { key };
  }
  throw new TypeError("a selector has neither index nor key");
}

/** The data of each instance that `entry` reads. */
function read(entry: Read): Data[] {
  const libraries = entry.libraries.map((path) => Library.parse(readFileSync(path), path));
  const spec = Spec.parse(readFileSync(entry.spec), entry.spec, { libraries });
  const input = readFileSync(entry.input);
  if (entry.all) {
    return [...spec.readAll(input, entry.input, { params: entry.params })];
  }
  const options =
    entry.selector === undefined
      ? { params: entry.params }
      : { params: entry.params, selector: entry.selector };
  return [spec.read(input, entry.input, options)];
}

/**
 * The entry at `names` from `value` without a handle: one array for each
 * array on the way, `null` for an absent position below an array, and
 * `undefined` for an absent entry.
 */
function untyped(value: unknown, names: readonly string[], below: boolean): unknown {
  if (value === null || value === undefined) {
    return below ? null : undefined;
  }
  const [name, ...rest] = names;
  if (name === undefined) {
    return value;
  }
  if (Array.isArray(value)) {
    return value.map((item: unknown) => untyped(item, names, true));
  }
  if (typeof value !== "object" || !Object.hasOwn(value, name)) {
    return below ? null : undefined;
  }
  return untyped(field(value, name), rest, below);
}

/**
 * `value` with each `bigint` as a `number`, which fails beyond the safe
 * integers, as a copy without `bigint` does.
 */
function narrowed(value: unknown): unknown {
  if (typeof value === "bigint") {
    const number = Number(value);
    if (!Number.isSafeInteger(number)) {
      throw new RangeError(`${value} is beyond the safe integers`);
    }
    return number;
  }
  if (Array.isArray(value)) {
    return value.map((item: unknown) => narrowed(item));
  }
  if (typeof value === "object" && value !== null) {
    return Object.fromEntries(
      Object.entries(value).map(([name, item]: [string, unknown]) => [name, narrowed(item)]),
    );
  }
  return value;
}

/** Whether `value` is a leaf of `valueType`. */
function isLeaf(value: unknown, valueType: string, bigint: boolean): boolean {
  const integer = bigint ? "bigint" : "number";
  const matrix = (cell: string): boolean =>
    Array.isArray(value) &&
    value.every(
      (row: unknown) => Array.isArray(row) && row.every((item: unknown) => typeof item === cell),
    );
  switch (valueType) {
    case "int":
    case "bigint":
      return typeof value === integer;
    case "float":
      return typeof value === "number";
    case "bool":
      return typeof value === "boolean";
    case "string":
      return typeof value === "string";
    case "record":
      return typeof value === "object" && value !== null && !Array.isArray(value);
    case "intMatrix":
    case "bigintMatrix":
      return matrix(integer);
    case "floatMatrix":
      return matrix("number");
    default:
      return true;
  }
}

/** Why `value` does not keep the promises of `handle` at each position. */
function broken(value: unknown, handle: Handle, bigint: boolean): string | undefined {
  if (value === undefined) {
    return handle.presence === "maybe" ? undefined : "the entry is absent";
  }
  if (handle.depth === null) {
    return undefined;
  }
  let positions: unknown[] = [value];
  for (let level = 0; level < handle.depth; level++) {
    const next: unknown[] = [];
    for (const position of positions) {
      if (position === null && handle.presence === "maybe") {
        continue;
      }
      if (!Array.isArray(position)) {
        return `level ${level} holds ${inspect(position)}`;
      }
      next.push(...position);
    }
    positions = next;
  }
  for (const position of positions) {
    if (position === null && handle.presence === "maybe") {
      continue;
    }
    if (!isLeaf(position, handle.valueType, bigint)) {
      return `${inspect(position)} is no ${handle.valueType}`;
    }
  }
  return undefined;
}

function compare(path: string, views: Record<string, Record<string, Handle>>): void {
  let count = 0;
  let compared = 0;
  for (const entry of reads(path)) {
    const handles = Object.values(views[entry.module] ?? {});
    const first = new Set(handles.map((handle) => handle.path[0]));
    for (const data of read(entry)) {
      count += 1;
      for (const [name] of data.schema.fields) {
        if (!first.has(name)) {
          throw new Error(`${entry.module}: the field ${name} has no handle`);
        }
      }
      for (const handle of handles) {
        const [name = "", ...rest] = handle.path;
        const where = `${entry.module} ${entry.input} ${handle.path.join(".")}`;
        // The whole field as bigints, which never fails: without them a
        // value beside the entry could.
        const whole = data.has(name) ? data.get([name], { bigint: true }) : undefined;
        for (const bigint of [false, true]) {
          const options = { bigint } as const;
          const plain = outcome(() => {
            const value = untyped(whole, rest, false);
            return bigint ? value : narrowed(value);
          });
          const typed = outcome(() => data.get(handle, options));
          if (!isDeepStrictEqual(typed, plain)) {
            throw new Error(`${where} (bigint ${bigint}): ${inspect(typed)} != ${inspect(plain)}`);
          }
          if (typed === "fails") {
            if (bigint) {
              throw new Error(`${where} fails as bigint`);
            }
            continue;
          }
          const reason = broken(typed.value, handle, bigint);
          if (reason !== undefined) {
            throw new Error(`${where} (bigint ${bigint}): ${reason}`);
          }
        }
        compared += 1;
      }
    }
  }
  console.log(`${count} reads, ${compared} entries compared`);
}

// Types that only some pins use.
export type Pinned = [BigIntRecordValue, BigIntValue, RecordValue, Value];
"#;

/// The comparison program, `src/compare.ts`, with a function per module that
/// pins the type of `data.get` for every handle.
fn write_compare(project: &TypeScriptProject, modules: &[Module]) {
    let mut imports = String::new();
    for module in modules {
        writeln!(imports, "import * as {0} from \"./{0}.ts\";", module.name).unwrap();
    }
    let mut text = COMPARE.replacen("// IMPORTS\n", &imports, 1);
    for module in modules {
        let name = &module.name;
        writeln!(text, "\nexport function pin_{name}(data: Data): void {{").unwrap();
        for handle in &module.handles {
            let access = format!("{name}.{}", handle.name);
            for (bigint, options) in [(false, ""), (true, ", { bigint: true }")] {
                let expected = value_type(handle, bigint);
                writeln!(
                    text,
                    "  {{\n    const got = data.get({access}{options});\n    \
                     same<typeof got, {expected}>(true);\n  }}"
                )
                .unwrap();
            }
        }
        text.push_str("}\n");
    }
    let views: Vec<String> = modules.iter().map(|module| module.name.clone()).collect();
    writeln!(
        text,
        "\ncompare(process.argv[2] ?? \"manifest.json\", {{ {} }});",
        views.join(", ")
    )
    .unwrap();
    fs::write(project.source("compare"), text).unwrap();
}

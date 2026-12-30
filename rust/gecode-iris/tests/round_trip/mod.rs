//! What the round trip and the view checks share: the 1.0 corpus grouped by
//! spec, the outcome of a case read through any spec, and the check of every
//! handle against a successful read.
#![allow(dead_code)]

pub mod reads;

use gecode_iris::build::{
    BigInt, Bool, D0, D1, D2, D3, D4, D5, D6, D7, D8, Depth, Dyn, DynDepth, Float, Int, Leaf,
    Matrix, Maybe, Presence, Record, Required, Str, Values,
};
use gecode_iris::handle::view;
use gecode_iris::{Data, Failure, Library, ReadOptions, Spec};
use gecode_iris_cli::protocol::{parse_params, parse_selector, parse_success};
use gecode_iris_conformance::canonical::{Outcome, OutcomeKind};
use gecode_iris_conformance::case::{self, Case, Operation, OutputFormat};
use gecode_iris_conformance::report::differences;
use gecode_iris_gen::program::{Cell, Value};
use gecode_iris_gen::view::HandleSpec;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One distinct reader spec of the 1.0 cases, with its libraries and every
/// case that reads through it.
pub struct CorpusSpec {
    /// The first case's spec file.
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub library_paths: Vec<PathBuf>,
    pub cases: Vec<Case>,
}

impl CorpusSpec {
    /// The spec's libraries, or `None` when one of them is rejected.
    pub fn libraries(&self) -> Option<Vec<Library>> {
        self.library_paths
            .iter()
            .map(|path| Library::parse(&fs::read(path).unwrap(), &path.to_string_lossy()).ok())
            .collect()
    }
}

/// The roots of the corpus, from the repository root: the 1.0 cases and the
/// format library.
pub const CORPUS_ROOTS: &[&str] = &["conformance/cases/1.0", "formats"];

/// Escapes in the blanks of patterns, which a builder program must pass on
/// as the blanks they stand for.
pub const BLANK_ESCAPES: &str = "line \"a\\tb\\u{20}c {n:int}\"\n\
                                 sections until \"\\tEND\" {\n  x: \"x\" int\n}\n";

/// `!` on boolean literals, which a builder program must not fold.
pub const NEGATED_LITERALS: &str =
    "n: int\ncheck n != 0 && !(!false) \"z\"\ncheck !true || n > 0 \"t\"\n";

/// Choice arms that give one field another value type, another depth and a
/// record, and nested choices whose inner arms do, so that the field has a
/// dynamic handle and each arm a typed one. No corpus spec has them.
pub const ARM_TYPES: &str = r#"t: choice {
  "a" => a {
    y: int
    check y > 0 "positive"
  }
  "b" => b {
    y: float
    check y > 0.0 "positive"
  }
}
d: [2] choice {
  "a" => a { z: int }
  "b" => b { z: [2] int }
}
r: choice {
  "a" => a { v: int }
  "b" => b { v: { w: int } }
}
n: choice {
  "a" => a { c: choice {
    "x" => x { q: int }
    "y" => y { q: word }
  } }
  "b" => b { c: choice { "x" => x { q: float } } }
}
"#;

/// Inputs that read every arm of [`ARM_TYPES`] between them.
pub const ARM_TYPES_INPUTS: &[&str] = &[
    "a 3 a 1 b 2 3 a 4 a y w\n",
    "b 2.5 b 2 3 a 1 b 4 b x 1.5\n",
    "a 1 a 1 a 2 a 4 a x 7\n",
];

/// Arms with other types at paths of the result, which has the types of the
/// arm that the checks settle: a scalar, an array, a record, a choice and a
/// computed value.
pub const SETTLED_ARMS: &str = r#"t: choice {
  "a" => a { y: int }
  "b" => b {
    y: word
    check y != "x" "not x"
  }
  "c" => c { y: [2] int }
  "d" => d {
    z: choice { "x" => x {} }
    y = z
  }
}
check t is a "not a"
check t.y > 0 "positive"
r: choice {
  "a" => a { v: { w: int } }
  "b" => b { v: choice { "x" => x { w: float } } }
}
check r is a "not a"
check r.v.w > 0 "positive"
d: [2] choice {
  "a" => a { z: [2] int }
  "b" => b { z: int }
}
check all(x in d: x is a) "all a"
"#;

/// Inputs for [`SETTLED_ARMS`]: one that it accepts and one for each arm
/// that a check refuses.
pub const SETTLED_ARMS_INPUTS: &[&str] = &[
    "a 3 a 4 a 1 2 a 3 4\n",
    "b w a 4 a 1 2 a 3 4\n",
    "c 1 2 a 4 a 1 2 a 3 4\n",
    "d x a 4 a 1 2 a 3 4\n",
    "a 3 b x 1.5 a 1 2 a 3 4\n",
    "a 3 a 4 a 1 2 b 3\n",
];

/// Section arms with every reader that one takes, with each modifier, kept
/// and discarded.
pub const SECTION_ARMS: &str = r#"type Pair = [2] int
sections until "END" {
  array: "ARRAY" [2] int
  many deep: "DEEP" [] [2] { x: int }
  optional indexed: "INDEXED" [2 as i] i..9
  many move: "MOVE" choice {
    "left" => turn { degrees: int }
    "go" => walk { distance: 0.. }
  }
  many either: "EITHER" if size(array) > 1 then [2] int else [1] int
  board: "BOARD" matrix[1, 2] int
  cells: "CELLS" chars
  title: "TITLE" raw
  pair: "PAIR" Pair
  slots: "SLOT" keyed 1..3 of [2] int
  pairs: "PAIRS" keyed 1..2 of Pair
  letters: "LETTERS" keyed 1..2 of chars
  forms: "FORM" keyed 1..2 of choice { "n" => n { v: int }, "w" => w { v: word } }
  _: "SKIP" [2] int
  optional _: "SKIP2" choice { "a" => a { v: int } }
  _: after "REST" [2] line int
  _: "KEYED" keyed 1..2 of int
  _: "KEYED2" keyed 1..2 of [2] int
  _: "KEYED3" keyed 1..2 of int default 0
  _: "KEYED4" keyed 1..2 of { v: int }
}
"#;

/// Inputs for [`SECTION_ARMS`]: one that it accepts and one that it refuses.
pub const SECTION_ARMS_INPUTS: &[&str] = &[
    "ARRAY 3 4\nDEEP 1 2 3 4\nDEEP\nINDEXED 5 6\nMOVE left 9\nMOVE go 2\nEITHER 1 2\n\
     BOARD 1 2\nCELLS ab\nTITLE a b\nPAIR 1 2\nSLOT 2 5 6\nPAIRS 1 3 4\nLETTERS 2 xy\n\
     FORM 1 n 3\nFORM 2 w a\nSKIP 1 2\nREST\n1\n2\nKEYED 1 2\nKEYED2 1 2 3\n\
     KEYED3 2 3\nKEYED4 1 3\nEND\n",
    "ARRAY 3 4 5\nEND\n",
];

/// A case that reads each of `inputs` with the spec at `spec`.
pub fn input_cases(spec: &Path, inputs: &[&str]) -> Vec<Case> {
    let name = spec.file_stem().unwrap().to_string_lossy();
    inputs
        .iter()
        .enumerate()
        .map(|(number, text)| {
            let input = spec.with_extension(format!("{number}.txt"));
            fs::write(&input, text).unwrap();
            Case {
                path: spec.to_owned(),
                display_path: format!("{name}/{number}"),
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

/// Every distinct spec under [`CORPUS_ROOTS`], without the cases that
/// request another language version: the same bytes with the same library
/// files are one spec.
pub fn corpus() -> Vec<CorpusSpec> {
    let roots: Vec<PathBuf> = CORPUS_ROOTS
        .iter()
        .map(|root| repository().join(root))
        .collect();
    let mut specs: Vec<CorpusSpec> = Vec::new();
    for path in case::discover_for_version(&roots, "1.0", None).unwrap() {
        let case = Case::load(&path, "1.0").unwrap();
        // A request for another language version never reaches the spec.
        if case.requested_version.is_some() {
            continue;
        }
        let bytes = fs::read(&case.spec).unwrap();
        let libraries: Vec<Vec<u8>> = case
            .libraries
            .iter()
            .map(|path| fs::read(path).unwrap())
            .collect();
        let same = specs.iter_mut().find(|spec| {
            spec.bytes == bytes
                && spec.library_paths.len() == libraries.len()
                && spec
                    .library_paths
                    .iter()
                    .zip(&libraries)
                    .all(|(path, library)| fs::read(path).unwrap() == *library)
        });
        match same {
            Some(spec) => spec.cases.push(case),
            None => specs.push(CorpusSpec {
                path: case.spec.clone(),
                bytes,
                library_paths: case.libraries.clone(),
                cases: vec![case],
            }),
        }
    }
    specs
}

/// What a driver reports for `case` with `spec` in place of the case's own,
/// and the data of each successful read.
pub fn outcome(spec: &Spec, case: &Case) -> (Outcome, Vec<Data>) {
    let Some(input) = &case.input else {
        // The spec parsed, which is all that a parse case asks.
        let outcome = Outcome::decode(OutcomeKind::Parse, &parse_success(), "1.0").unwrap();
        return (outcome, Vec::new());
    };
    let bytes = fs::read(input).unwrap();
    let origin = input.to_string_lossy();
    let params = parse_params(case.params.as_deref().unwrap_or("{}")).unwrap();
    let options = ReadOptions::default().max_work(10_000_000);
    let mut reads = Vec::new();
    let document = match case.operation {
        Operation::Catalog => spec
            .catalog_with_options(&bytes, &origin, &params, &options)
            .map(|catalog| catalog.to_json().unwrap()),
        Operation::ReadAll => spec
            .read_all_with_options(&bytes, &origin, &params, &options)
            .map(|instances| {
                let json = instances.to_json().unwrap();
                reads.extend(instances.into_vec());
                json
            }),
        operation => {
            let data = match &case.selector {
                Some(selector) => {
                    let selector = serde_json::to_string(selector).unwrap();
                    let selector = parse_selector(&selector).unwrap();
                    spec.read_instance(&bytes, &origin, &params, &selector, &options)
                }
                None => spec.read_with_options(&bytes, &origin, &params, &options),
            };
            data.and_then(|data| {
                let document = if operation == Operation::Dzn {
                    data.to_dzn_with_options(&options)?.into_bytes()
                } else {
                    data.to_json().unwrap()
                };
                reads.push(data);
                Ok(document)
            })
        }
    };
    let (kind, document) = match document {
        Ok(document) => (case.success_kind(), document),
        Err(Failure::Language(error)) => (OutcomeKind::Error, error.to_json().unwrap()),
        Err(other) => panic!("{}: {other}", case.display_path),
    };
    (Outcome::decode(kind, &document, "1.0").unwrap(), reads)
}

/// How `actual` differs from what `case` expects, leaving out the positions
/// in the spec, which another layout of the same spec moves. Errors and the
/// rejections of a catalog have them.
pub fn judge(case: &Case, actual: &Outcome) -> Vec<String> {
    match (&case.expected, actual) {
        (Outcome::DraftError(expected), Outcome::DraftError(actual))
        | (Outcome::DraftData(expected), Outcome::DraftData(actual)) => {
            let (mut expected, mut actual) = (expected.clone(), actual.clone());
            without_spec_spans(&mut expected);
            without_spec_spans(&mut actual);
            if expected == actual {
                Vec::new()
            } else {
                vec![format!("document: expected {expected}, actual {actual}")]
            }
        }
        (expected, actual) => differences(expected, actual),
    }
}

fn without_spec_spans(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("spec_span");
            map.values_mut().for_each(without_spec_spans);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(without_spec_spans),
        _ => {}
    }
}

/// Why `handle` does not read `data`: its value type, depth or presence is
/// not what the data has at some position.
pub fn unsound(data: &Data, handle: &HandleSpec) -> Option<String> {
    macro_rules! by_depth {
        ($value:ty, $presence:ty) => {
            match handle.depth {
                Some(0) => check::<$value, D0, $presence>(data, handle),
                Some(1) => check::<$value, D1, $presence>(data, handle),
                Some(2) => check::<$value, D2, $presence>(data, handle),
                Some(3) => check::<$value, D3, $presence>(data, handle),
                Some(4) => check::<$value, D4, $presence>(data, handle),
                Some(5) => check::<$value, D5, $presence>(data, handle),
                Some(6) => check::<$value, D6, $presence>(data, handle),
                Some(7) => check::<$value, D7, $presence>(data, handle),
                Some(8) => check::<$value, D8, $presence>(data, handle),
                Some(depth) => Err(format!("depth {depth} has no type")),
                None => check::<$value, DynDepth, $presence>(data, handle),
            }
        };
    }
    macro_rules! by_presence {
        ($value:ty) => {
            if handle.maybe {
                by_depth!($value, Maybe)
            } else {
                by_depth!($value, Required)
            }
        };
    }
    let result = match handle.value {
        Value::Int => by_presence!(Int),
        Value::BigInt => by_presence!(BigInt),
        Value::Float => by_presence!(Float),
        Value::Bool => by_presence!(Bool),
        Value::Str => by_presence!(Str),
        Value::Record => by_presence!(Record),
        Value::Matrix(Cell::Int) => by_presence!(Matrix<Int>),
        Value::Matrix(Cell::Float) => by_presence!(Matrix<Float>),
        Value::Matrix(Cell::BigInt) => by_presence!(Matrix<BigInt>),
        Value::Dyn => by_presence!(Dyn),
    };
    result
        .err()
        .map(|error| format!("{}: {error}", handle.name))
}

/// The handle's view, then each of its positions: a required handle has a
/// value at every one.
fn check<V: Leaf, D: Depth, O: Presence>(data: &Data, handle: &HandleSpec) -> Result<(), String> {
    let path: Vec<&str> = handle.path.iter().map(String::as_str).collect();
    view::<V, D, O>(data, &path).map_err(|error| error.to_string())?;
    if O::REQUIRED {
        let values = view::<V, DynDepth, O>(data, &path).map_err(|error| error.to_string())?;
        present(values)?;
    }
    Ok(())
}

fn present<V: Leaf>(values: Values<'_, V>) -> Result<(), String> {
    let mut pending = vec![values];
    while let Some(values) = pending.pop() {
        match values.len() {
            Some(len) => pending.extend((0..len).map(|index| values.get(index).unwrap())),
            None if values.value().is_none() => {
                return Err("a required position is absent".into());
            }
            None => {}
        }
    }
    Ok(())
}

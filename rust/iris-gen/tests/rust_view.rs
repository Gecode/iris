//! The handle of each result field, taken from the success schema, and the
//! Rust text of a view: record views and handle constants.
use gecode_iris_gen::program::{Cell, Value};
use gecode_iris_gen::view::{HandleSpec, handles, view};
use gecode_iris_gen::{Language, ViewError, builder_code, rust_view, view_code};
use gecode_iris_sema::{Analysis, analyze};
use gecode_iris_syntax::{LanguageVersion, parse};

fn analysis(source: &str) -> Analysis {
    let parsed = parse(source.as_bytes(), "test.iris", LanguageVersion::V1_0).unwrap();
    analyze(&parsed)
}

fn all_handles(source: &str) -> Vec<HandleSpec> {
    let analysis = analysis(source);
    handles(view(&analysis).expect("the spec is accepted").schema)
}

/// The handle of the field at `path` in the view of `source`.
#[track_caller]
fn handle(source: &str, path: &[&str]) -> HandleSpec {
    let all = all_handles(source);
    let found = all.iter().find(|handle| handle.path == path);
    found
        .unwrap_or_else(|| panic!("no handle for {path:?} in {all:?}"))
        .clone()
}

/// Value type, depth and presence of the handle at `path`.
#[track_caller]
fn shape(source: &str, path: &[&str]) -> (Value, Option<usize>, bool) {
    let handle = handle(source, path);
    (handle.value, handle.depth, handle.maybe)
}

#[test]
fn a_handle_is_named_by_its_result_path() {
    let source = "n: 1..\njobs: [n] line { m: 0.., steps: [m] { machine: 0..<m, duration: 0.. } }";
    let names: Vec<String> = all_handles(source).into_iter().map(|h| h.name).collect();
    assert_eq!(
        names,
        [
            "n",
            "jobs",
            "jobs_m",
            "jobs_steps",
            "jobs_steps_machine",
            "jobs_steps_duration"
        ]
    );
}

#[test]
fn each_value_type_has_its_handle() {
    for (source, expected) in [
        ("x: int", Value::Int),
        ("x: 0..9", Value::Int),
        ("x: decimal places 1", Value::Int),
        ("x: bigint", Value::BigInt),
        ("x: float", Value::Float),
        ("x: word", Value::Str),
        ("x: line rest", Value::Str),
        ("x = 1 < 2", Value::Bool),
        ("x: { y: int }", Value::Record),
        ("x: matrix[2, 2] int", Value::Matrix(Cell::Int)),
        ("x: matrix[2, 2] float", Value::Matrix(Cell::Float)),
        ("x: choice { \"a\" => a {} }", Value::Record),
    ] {
        assert_eq!(
            shape(source, &["x"]),
            (expected, Some(0), false),
            "{source}"
        );
    }
}

#[test]
fn depth_counts_the_arrays_the_path_crosses() {
    for (source, path, depth) in [
        ("x: [2] int", &["x"][..], 1),
        ("x: [2] [3] int", &["x"], 2),
        ("x: [2] { y: [3] int }", &["x", "y"], 2),
        ("x: [2] { y: { z: [3] [4] int } }", &["x", "y", "z"], 3),
        ("x: [2] { y = 1 }", &["x", "y"], 1),
    ] {
        assert_eq!(handle(source, path).depth, Some(depth), "{source}");
    }
}

#[test]
fn a_path_deeper_than_the_depth_types_is_dynamic() {
    let nine = "x: [1] [1] [1] [1] [1] [1] [1] [1] [1] int";
    assert_eq!(shape(nine, &["x"]), (Value::Dyn, None, false));
    let eight = "x: [1] [1] [1] [1] [1] [1] [1] [1] int";
    assert_eq!(shape(eight, &["x"]), (Value::Int, Some(8), false));
}

#[test]
fn presence_comes_from_the_success_schema() {
    let optional = "sections until \"END\" { optional value: \"X\" int }";
    assert_eq!(shape(optional, &["value"]), (Value::Int, Some(0), true));
    let checked = "stations: [2] {\n  sections until \"END\" { optional elevation: \"E\" int }\n  \
                   check present(elevation) \"missing\"\n}";
    assert_eq!(
        shape(checked, &["stations", "elevation"]),
        (Value::Int, Some(1), false)
    );
}

#[test]
fn a_field_of_some_variant_arms_is_maybe_and_disagreeing_arms_are_dynamic() {
    let source =
        "m: choice {\n  \"a\" => a { x: int, y: int }\n  \"b\" => b { x: int, y: word }\n}";
    assert_eq!(shape(source, &["m", "x"]), (Value::Int, Some(0), false));
    assert_eq!(shape(source, &["m", "y"]), (Value::Dyn, None, true));
    let partial = "m: choice {\n  \"a\" => a { x: int }\n  \"b\" => b {}\n}";
    assert_eq!(shape(partial, &["m", "x"]), (Value::Int, Some(0), true));
}

/// Records under one name in several arms have one handle at one depth, and
/// their fields are merged below it, as the fields of the arms are.
#[test]
fn records_of_several_arms_are_merged_below_one_handle() {
    let source = "m: choice {\n  \"a\" => a { rows: [2] { x: int, y: int, z: word } }\n  \
                  \"b\" => b { rows: [] { x: 0.., y: float } }\n}";
    assert_eq!(
        shape(source, &["m", "rows"]),
        (Value::Record, Some(1), false)
    );
    assert_eq!(
        shape(source, &["m", "rows", "x"]),
        (Value::Int, Some(1), false)
    );
    assert_eq!(shape(source, &["m", "rows", "y"]), (Value::Dyn, None, true));
    assert_eq!(
        shape(source, &["m", "rows", "z"]),
        (Value::Str, Some(1), true)
    );
    // Records at different depths, and a record beside a scalar, are left to
    // the data, with nothing below them.
    for other in ["{ x: int }", "[2] [2] { x: int }", "[2] int"] {
        let source = format!(
            "m: choice {{\n  \"a\" => a {{ rows: [2] {{ x: int }} }}\n  \
             \"b\" => b {{ rows: {other} }}\n}}"
        );
        assert_eq!(shape(&source, &["m", "rows"]), (Value::Dyn, None, true));
        assert_eq!(all_handles(&source).len(), 2, "{source}");
    }
}

#[test]
fn locals_parameters_and_binders_have_no_handle() {
    let source =
        "param p: int = 1\nxs: [2] int\nlet twice = p * 2\ntotal = sum(x in xs: x * twice)";
    let paths: Vec<Vec<String>> = all_handles(source).into_iter().map(|h| h.path).collect();
    assert_eq!(paths, [vec!["xs".to_owned()], vec!["total".to_owned()]]);
}

#[test]
fn identifiers_are_raw_keywords_and_leave_data_and_value_free() {
    let source = "fn: int\nself: int\ndata: int\nvalue: [2] int";
    let view = rust_view(&analysis(source)).expect("the spec is accepted");
    let identifiers: Vec<&str> = view.handles.iter().map(|h| h.identifier.as_str()).collect();
    assert_eq!(identifiers, ["r#fn", "self_", "data", "value"]);
    // The record views bind `data_` and `value_`, which no constant has.
    assert!(
        view.records
            .contains("pub fn root(data_: &gecode_iris::Data)")
    );
    assert!(
        view.records
            .contains(".map(|value_| value_.as_int().unwrap())")
    );
}

#[test]
fn a_long_identifier_ends_in_a_hash_of_its_path_whatever_else_the_spec_has() {
    let long = "a".repeat(30);
    let alone = format!("{long}: {{ b_long_name: int }}");
    let beside = format!("{long}: {{ c_other: int, b_long_name: int }}");
    let identifier = |source: &str| -> String {
        let view = rust_view(&analysis(source)).unwrap();
        let handle = view
            .handles
            .iter()
            .find(|h| h.path.len() == 2 && h.path[1] == "b_long_name");
        handle.unwrap().identifier.clone()
    };
    let first = identifier(&alone);
    let (start, hash) = first.rsplit_once('_').unwrap();
    assert!(first.len() <= 40, "{first}");
    assert_eq!(start, long);
    assert!(
        hash.len() == 8 && hash.chars().all(|c| c.is_ascii_hexdigit()),
        "{first}"
    );
    assert_eq!(identifier(&beside), first);
}

#[test]
fn a_name_the_expansion_keeps_is_an_error_naming_the_path() {
    for (source, message) in [
        (
            "spec: int",
            "the handle of 'spec' would be named `spec`, which the generated code keeps for its \
             own member; rename the field",
        ),
        (
            "x: { y: int }\nroot: int",
            "the handle of 'root' would be named `root`, which the generated code keeps for its \
             own member; rename the field",
        ),
    ] {
        let error = rust_view(&analysis(source)).unwrap_err();
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn paths_of_one_identifier_are_an_error_naming_both() {
    // Handles list a record's fields before those of its records, so the
    // order of declaration does not change the message.
    for (source, first, second) in [
        ("a_b: int\na: { b: int }", "a_b", "a.b"),
        ("a: { b: int }\na_b: int", "a_b", "a.b"),
        ("aB: int\na_b: int", "aB", "a_b"),
    ] {
        let error = rust_view(&analysis(source)).unwrap_err();
        assert!(
            matches!(&error, ViewError::HandleName { identifier, path, other: Some(other) }
                if identifier == "a_b" && other == first && path == second),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!(
                "the handles of '{first}' and '{second}' would both be named `a_b`; rename one \
                 of the fields"
            )
        );
        let parsed = parse(source.as_bytes(), "test.iris", LanguageVersion::V1_0).unwrap();
        let analysis = analyze(&parsed);
        assert_eq!(
            builder_code(&parsed, &analysis, Language::Rust).unwrap_err(),
            error
        );
        assert_eq!(
            view_code(&parsed, &analysis, Language::Rust).unwrap_err(),
            error
        );
    }
}

#[test]
fn a_view_prints_record_views_then_handle_constants() {
    let parsed = parse(
        b"n: 1..\nrows: [n] { label: word, cells: [2] float }",
        "test.iris",
        LanguageVersion::V1_0,
    )
    .unwrap();
    let code = view_code(&parsed, &analyze(&parsed), Language::Rust).unwrap();
    for line in [
        "use gecode_iris::handle::{D1, D2, Field, Float, Int, Record, Str};",
        "pub fn root(data_: &gecode_iris::Data) -> Root<'_> {",
        "    pub fn label(self) -> &'a str {",
        "pub const n: Field<Int> = Field::declared(&[\"n\"]);",
        "pub const rows: Field<Record, D1> = Field::declared(&[\"rows\"]);",
        "pub const rows_label: Field<Str, D1> = Field::declared(&[\"rows\", \"label\"]);",
        "pub const rows_cells: Field<Float, D2> = Field::declared(&[\"rows\", \"cells\"]);",
    ] {
        assert!(code.lines().any(|l| l == line), "{line:?} not in:\n{code}");
    }
    let root = code.find("pub fn root").unwrap();
    let first = code.find("pub const").unwrap();
    assert!(root < first);
}

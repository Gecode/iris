//! Libraries, parameters, functions, matrices, defaults, layout paths,
//! check locations and facts, at the boundaries the conformance cases leave
//! open.
use gecode_iris_sema::{
    Library, LibraryValue, analyze, analyze_with_libraries,
    prepare::{Field, Schema},
};
use gecode_iris_syntax::{LanguageVersion, parse};

fn analyzed(source: &str, libraries: &[Library]) -> Result<Schema, (&'static str, String)> {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    let analysis = analyze_with_libraries(&parsed, libraries);
    match analysis.first_error() {
        Some(error) => Err((error.code.as_str(), error.message.clone())),
        None => Ok(analysis.prepared.unwrap().schema),
    }
}
fn code(source: &str) -> Option<&'static str> {
    analyzed(source, &[]).err().map(|(code, _)| code)
}
fn code_with(source: &str, libraries: &[Library]) -> Option<&'static str> {
    analyzed(source, libraries).err().map(|(code, _)| code)
}
/// The public schema of each field of a valid reader spec.
fn fields(source: &str) -> Vec<(String, Schema)> {
    let Schema::Record(fields) = analyzed(source, &[]).unwrap_or_else(|error| panic!("{error:?}"))
    else {
        panic!("a record")
    };
    fields
        .into_iter()
        .map(|Field { name, schema }| (name, schema))
        .collect()
}
fn field(source: &str, name: &str) -> Schema {
    fields(source)
        .into_iter()
        .find(|(field, _)| field == name)
        .unwrap_or_else(|| panic!("no field {name}"))
        .1
}
fn optional(schema: Schema) -> Schema {
    Schema::Optional(Box::new(schema))
}

fn shop() -> Library {
    Library::new(
        "Shop",
        [
            ("max_jobs", LibraryValue::Int(5)),
            ("name", LibraryValue::String("ft06".into())),
        ],
    )
    .unwrap()
}

#[test]
fn library_namespaces_sit_outside_the_spec_and_a_spec_binding_shadows_them() {
    assert_eq!(code_with("n: 0..Shop.max_jobs", &[shop()]), None);
    // A spec binding named like the namespace hides it, and never falls
    // back to the library for a member the binding lacks.
    assert_eq!(
        code_with("Shop: { max_jobs: int }\nn: 0..Shop.max_jobs", &[shop()]),
        None
    );
    // A field of a scalar is a type error.
    assert_eq!(
        code_with("Shop: int\nn: 0..Shop.max_jobs", &[shop()]),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(code("n: 0..Shop.max_jobs"), Some("E-SOURCE-LIBRARY"));
    assert_eq!(
        code_with("n: 0..Shop.min_jobs", &[shop()]),
        Some("E-SOURCE-LIBRARY")
    );
    assert_eq!(
        code_with("n: 0..Shop.name", &[shop()]),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(
        code_with("n: int", &[shop(), shop()]),
        Some("E-SOURCE-LIBRARY")
    );
}

#[test]
fn a_library_or_its_constant_is_no_place_for_a_check() {
    let flags = Library::new("Flags", [("on", LibraryValue::Bool(true))]).unwrap();
    for path in ["Flags", "Flags.on", "iris", "iris.max_int"] {
        assert_eq!(
            code_with(
                &format!("x: int\ncheck x > 0 at {path} \"m\""),
                std::slice::from_ref(&flags)
            ),
            Some("E-SOURCE-TYPE"),
            "{path}"
        );
    }
}

#[test]
fn the_iris_namespace_has_the_float_limits() {
    assert_eq!(code("x: iris.min_float..iris.max_float"), None);
    assert_eq!(code("x: float\ncheck x < iris.max_float \"x\""), None);
    assert_eq!(
        code("x: iris.min_int..iris.max_floats"),
        Some("E-SOURCE-LIBRARY")
    );
}

#[test]
fn a_typed_table_reads_back_from_its_declaration() {
    let library = Library::new(
        "Limits",
        [
            ("small", LibraryValue::Int(-3)),
            (
                "huge",
                LibraryValue::BigInt("123456789012345678901234567890".parse().unwrap()),
            ),
            ("ratio", LibraryValue::Float(0.25)),
            ("label", LibraryValue::String("a \"b\"\n".into())),
            ("strict", LibraryValue::Bool(true)),
        ],
    )
    .unwrap();
    let read = Library::parse(library.declaration().as_bytes(), library.origin()).unwrap();
    assert_eq!(read, library);
    assert_eq!(read.get("ratio"), Some(&LibraryValue::Float(0.25)));
    assert_eq!(
        Library::new("Bad", [("x", LibraryValue::Float(f64::NAN))])
            .unwrap_err()
            .code(),
        "E-LIBRARY-CONSTANT"
    );
}

#[test]
fn parameters_precede_reading_and_defaults_see_earlier_parameters() {
    assert!(
        fields("param n: int = 2\nparam m: int = n * 2\nxs: [m] int")
            .iter()
            .all(|(name, _)| name == "xs")
    );
    assert_eq!(
        code("param m: int = n\nparam n: int = 2\nxs: [m] int"),
        Some("E-SOURCE-NAME")
    );
    assert_eq!(
        code_with("param n: 0..Shop.max_jobs = Shop.max_jobs", &[shop()]),
        None
    );
    assert_eq!(code("param p: one of \"a\" | \"b\" = \"b\""), None);
    assert_eq!(code("param n: int = \"two\""), Some("E-SOURCE-TYPE"));
    assert_eq!(code("x: int\nparam n: int"), Some("E-SOURCE-CONTEXT"));
    assert_eq!(code("rows: [1] { param n: int }"), Some("E-SOURCE-CONTEXT"));
    assert_eq!(code("param n: int subtract 1"), Some("E-SOURCE-CONTEXT"));
    assert_eq!(code("param n: decimal places 1"), Some("E-SOURCE-CONTEXT"));
    assert_eq!(
        code("param n: one of \"a\" as indices from 0"),
        Some("E-SOURCE-CONTEXT")
    );
    assert_eq!(code("param n: [2] int"), Some("E-SOURCE-SYNTAX"));
    assert_eq!(code("type T = [2] int\nparam n: T"), Some("E-SOURCE-TYPE"));
    assert_eq!(
        code("param n: int\nparam n: int"),
        Some("E-SOURCE-DUPLICATE")
    );
}

#[test]
fn extrema_and_distinct_take_the_specified_domains() {
    for source in [
        "xs: [2] int\nm = min(xs)",
        "xs: [2] bigint\nm = max(xs)",
        "xs: [2] float\nm = min(xs)",
        "xs: [2] word\nm = max(xs)",
        "xs: [2] float\ncheck distinct(xs) \"d\"",
        "xs: [2] word\ncheck distinct(xs) \"d\"",
        "xs: [2] bigint\ncheck distinct(xs) \"d\"",
        "s: word\nn = size(s)",
    ] {
        assert_eq!(code(source), None, "{source}");
    }
    for source in [
        "xs: [2] int\nfirst = xs[0] > 0\nm = min(first)",
        "xs: [2] word\nm = sum(xs)",
        "rows: [2] { x: int }\ncheck distinct(rows) \"d\"",
    ] {
        assert_eq!(code(source), Some("E-SOURCE-TYPE"), "{source}");
    }
    assert_eq!(code("xs: [2] int\nm = max(xs, xs)"), Some("E-SOURCE-TYPE"));
    assert_eq!(code("xs: [2] int\nm = count(xs)"), Some("E-SOURCE-NAME"));
    // No token starts with '^', so it is an unrecognized character.
    assert_eq!(code("m = 2 ^ 3"), Some("E-SOURCE-CHARACTER"));
}

#[test]
fn a_matrix_is_indexed_by_rows_and_flattened_in_row_order() {
    let source = "m: matrix[2, 3] int\nrow = m[1]\ncells = flatten(m)\nn = size(m)\ncopy = m";
    let int = || Box::new(Schema::Int);
    assert_eq!(field(source, "row"), Schema::Array(int()));
    assert_eq!(field(source, "cells"), Schema::Array(int()));
    assert_eq!(field(source, "n"), Schema::Int);
    assert_eq!(field(source, "copy"), Schema::Matrix(int()));
    assert_eq!(
        code("ms: [2] matrix[1, 1] int\nx = flatten(ms)"),
        Some("E-SOURCE-TYPE")
    );
}

#[test]
fn float_and_decimal_defaults_convert_as_their_readers_do() {
    let arms = |arm: &str| format!("sections until eof {{ {arm} }}");
    assert_eq!(code(&arms("x: \"X\" float default 1")), None);
    assert_eq!(code(&arms("x: \"X\" float default 2.5e3")), None);
    assert_eq!(code(&arms("x: \"X\" decimal places 2 default 2.25")), None);
    assert_eq!(
        field(&arms("x: \"X\" decimal places 2 default 2.25"), "x"),
        Schema::Decimal { places: 2 }
    );
    for arm in [
        "x: \"X\" decimal places 1 default 2.25",
        "x: \"X\" float default 1n",
        "x: \"X\" float default \"one\"",
    ] {
        assert_eq!(code(&arms(arm)), Some("E-SOURCE-TYPE"), "{arm}");
    }
}

#[test]
fn a_layout_path_runs_through_record_fields() {
    let source = |packing: &str| {
        format!(
            "type Packing = layouts {{
  \"FULL\" => full
  \"LOWER\" => lower by rows
}}
header: {{ n: int, packing: {packing} }}
m: matrix[header.n, header.n] int layout header.packing"
        )
    };
    assert_eq!(code(&source("Packing")), None);
    assert_eq!(code(&source("word")), Some("E-SOURCE-TYPE"));
}

#[test]
fn a_check_can_locate_a_collection_or_a_record() {
    assert_eq!(code("xs: [2] int\ncheck size(xs) > 1 at xs \"few\""), None);
    assert_eq!(
        code("rows: [2] { x: int }\ncheck rows[0].x > 0 at rows[0] \"x\""),
        None
    );
    assert_eq!(
        code("m: matrix[1, 1] int\ncheck m[0][0] > 0 at m[0] \"x\""),
        None
    );
}

const TSP: &str = "sections until \"EOF\" {
  metric: \"TYPE :\" one of \"EXPLICIT\" | \"EUC\" default \"EXPLICIT\"
  required when metric != \"EXPLICIT\" nodes: \"NODES :\" int
  required when metric == \"EXPLICIT\" weights: \"W :\" int
}";

#[test]
fn a_known_required_when_condition_guarantees_its_arm() {
    let int = Schema::Int;
    assert_eq!(field(TSP, "weights"), optional(int.clone()));
    assert_eq!(
        field(
            &format!("{TSP}\ncheck metric == \"EXPLICIT\" \"x\""),
            "weights"
        ),
        int
    );
    // Reversed, through an alias and through a named test.
    assert_eq!(
        field(
            &format!("{TSP}\ncheck \"EXPLICIT\" == metric \"x\""),
            "weights"
        ),
        int
    );
    assert_eq!(
        field(
            &format!("{TSP}\nkind = metric\ncheck kind == \"EXPLICIT\" \"x\""),
            "weights"
        ),
        int
    );
    assert_eq!(
        field(
            &format!("{TSP}\nlet explicit = metric == \"EXPLICIT\"\ncheck explicit \"x\""),
            "weights"
        ),
        int
    );
    // Another literal decides an inequality.
    let euclidean = format!("{TSP}\ncheck metric == \"EUC\" \"x\"");
    assert_eq!(field(&euclidean, "nodes"), int);
    assert_eq!(field(&euclidean, "weights"), optional(int.clone()));
    // The arm says nothing about the metric, and no vocabulary reasoning
    // turns an inequality into an equality.
    let weights = format!("{TSP}\ncheck present(weights) \"x\"");
    assert_eq!(field(&weights, "weights"), int);
    assert_eq!(field(&weights, "nodes"), optional(int.clone()));
    assert_eq!(
        field(&format!("{TSP}\ncheck metric != \"EUC\" \"x\""), "weights"),
        optional(int)
    );
}

#[test]
fn facts_before_the_sections_decide_their_conditions_when_they_close() {
    let source = "param mode: one of \"a\" | \"b\" = \"a\"
check mode == \"a\" \"a\"
sections until eof {
  required when mode == \"a\" x: \"X\" int
  required when mode == \"b\" || mode == \"a\" y: \"Y\" int
  required when mode == \"b\" z: \"Z\" int
}";
    assert_eq!(field(source, "x"), Schema::Int);
    assert_eq!(field(source, "y"), Schema::Int);
    assert_eq!(field(source, "z"), optional(Schema::Int));
}

#[test]
fn analyze_is_analysis_without_libraries() {
    let parsed = parse(b"n: 0..Shop.max_jobs", "reader", LanguageVersion::SUPPORTED).unwrap();
    assert_eq!(
        analyze(&parsed)
            .first_error()
            .map(|error| error.code.as_str()),
        Some("E-SOURCE-LIBRARY")
    );
    assert!(analyze_with_libraries(&parsed, &[shop()]).is_valid());
}

#[test]
fn a_pattern_with_many_captures_prepares_in_linear_time() {
    // Locating each capture by the whole pattern took time quadratic in the
    // pattern: 1,000 captures took five seconds in a release build.
    let captures = vec!["{_:int}"; 3_000].join(" ");
    let source = format!("line \"{captures}\"\n");
    let start = std::time::Instant::now();
    assert_eq!(code(&source), None);
    let elapsed = start.elapsed();
    assert!(elapsed < std::time::Duration::from_secs(10), "{elapsed:?}");
}

#[test]
fn gecode_is_an_ordinary_name() {
    let gecode = Library::new("gecode", [("k", LibraryValue::Int(5))]).unwrap();
    assert_eq!(code_with("x = gecode.k", &[gecode]), None);
    assert_eq!(code("gecode: { k: int }\nx = gecode.k"), None);
    // Without a binding the 0.1 spelling has a hint, after resolution.
    let (code, message) = analyzed("x = gecode.max_int", &[]).unwrap_err();
    assert_eq!(code, "E-SOURCE-LIBRARY");
    assert!(message.contains("'Gecode.max_int'"), "{message}");
}

#[test]
fn float_and_decimal_captures_overlap_words_without_duplicating_them() {
    let choice = |first: &str, second: &str| {
        format!("x: choice {{\n \"{first}\" => a {{}}\n \"{second}\" => b {{}}\n}}")
    };
    assert_eq!(code(&choice("{v:float}", "{w:word}")), None);
    assert_eq!(code(&choice("{v:decimal places 2}", "{w:word}")), None);
    assert_eq!(code(&choice("{v:float}", "{w:decimal places 1}")), None);
    assert_eq!(
        code(&choice("{v:float}", "{w:float}")),
        Some("E-SOURCE-DUPLICATE")
    );
    assert_eq!(
        code(&choice("{v:decimal places 1}", "{w:decimal places 3}")),
        Some("E-SOURCE-DUPLICATE")
    );
}

#[test]
fn a_syntax_error_anywhere_comes_before_other_errors() {
    for source in [
        "let _ = 1\nz: ]",
        "x = gecode.max_int\nz: ]",
        "xs: [1] int\ncheck all(_ in xs: true) \"m\"\nz: ]",
        "instances { x: int }\ny: int\nz: ]",
        "x = 99999999999999999999\ny: int y",
        "x = foo(1)\nz: ]",
        "x: line \"a{\"\ny: int int",
        "x: line \"a{\" }",
        "x: choice {\n  line \"i {id:0x10..}\" => a {}\n}\nz: ]",
        "type wrd = int\ny: (wrd)",
    ] {
        assert_eq!(code(source), Some("E-SOURCE-SYNTAX"), "{source}");
    }
}

#[test]
fn other_errors_are_reported_in_source_order() {
    for (source, expected) in [
        ("a: int\na: int\nlet b = 9223372036854775808", "DUPLICATE"),
        ("let b = 9223372036854775808\na: int\na: int", "NUMBER"),
        (
            "sections until \"{e:9223372036854775808..}\" { x: \"x\" int, x: \"y\" int }",
            "NUMBER",
        ),
        (
            "a: [until 9223372036854775808] { x: int, x: int }",
            "NUMBER",
        ),
        (
            "a: [until -9223372036854775808] { x: int, x: int }",
            "DUPLICATE",
        ),
        ("x = zz, y: line \"a{\"", "NAME"),
        ("x: line \"a{\", y = zz", "PATTERN"),
        ("x = 1e999, y: line \"a{\"", "NUMBER"),
        ("check all(_ in a: true) \"m\"", "NAME"),
        ("instances { xs: [n] int }\nn: int", "CONTEXT"),
        ("y = zz\ninstances { x: int }\nn: int", "NAME"),
        ("format: int", "NAME"),
        ("# \u{c}\nx: int", "CHARACTER"),
        ("# \u{b}\nx: int", "CHARACTER"),
    ] {
        let expected = format!("E-SOURCE-{expected}");
        assert_eq!(code(source), Some(expected.as_str()), "{source:?}");
    }
}

#[test]
fn float_literals_may_underflow_but_not_overflow() {
    assert_eq!(code("x = 1e-310\ny: -5e-324..1e-400"), None);
    assert_eq!(code("x = 1e309"), Some("E-SOURCE-NUMBER"));
    assert_eq!(code("x: -1e999..0.0"), Some("E-SOURCE-NUMBER"));
}

#[test]
fn a_capture_reader_decodes_escapes_in_its_numbers() {
    assert_eq!(code("x: line \"{v:\\u{31}..\\u{39}}\""), None);
    assert_eq!(
        code("x: line \"{v:\\u{31}e999..}\""),
        Some("E-SOURCE-NUMBER")
    );
}

#[test]
fn instances_end_the_spec_and_functions_resolve_after_parsing() {
    assert_eq!(
        code("instances { x: int }\ny: int"),
        Some("E-SOURCE-CONTEXT")
    );
    let (code, message) = analyzed("x = szie(\"ab\")", &[]).unwrap_err();
    assert_eq!(code, "E-SOURCE-NAME");
    assert_eq!(message, "unknown function 'szie' (did you mean 'size'?)");
}

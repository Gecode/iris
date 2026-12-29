use gecode_iris_syntax::{LanguageVersion, parse};
#[test]
fn lexical_names_types_and_line_context_are_checked_during_preparation() {
    for source in [
        "x: int\nx: int",
        "check 1",
        "rows: [0] { value: missing }",
        "rows: line line int",
        "x = 9223372036854775808",
    ] {
        let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
        let analysis = gecode_iris_sema::analyze(&parsed);
        assert!(analysis.first_error().is_some(), "{source}");
    }
}

fn first_code(source: &str) -> Option<&'static str> {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    gecode_iris_sema::analyze(&parsed)
        .first_error()
        .map(|error| error.code.as_str())
}

#[test]
fn a_named_reader_is_checked_in_the_line_context_of_each_use() {
    assert_eq!(first_code("type Text = rest\nx: line Text"), None);
    assert_eq!(
        first_code("type Text = rest\nx: line Text\ny: Text"),
        Some("E-SOURCE-CONTEXT")
    );
    assert_eq!(first_code("type Row = line int\nrows: [2] Row"), None);
    assert_eq!(
        first_code("type Row = line int\nrows: line [2] Row"),
        Some("E-SOURCE-CONTEXT")
    );
}

#[test]
fn a_named_reader_sees_only_the_bindings_visible_at_its_definition() {
    assert_eq!(first_code("n: int\ntype Small = 0..<n\nx: Small"), None);
    assert_eq!(
        first_code("type Small = 0..<n\nn: int\nx: Small"),
        Some("E-SOURCE-NAME")
    );
    assert_eq!(
        first_code("type Small = 0..<n\nrows: [2] { n: int, x: Small }"),
        Some("E-SOURCE-NAME")
    );
}

#[test]
fn open_repetitions_need_a_static_start() {
    assert_eq!(first_code("xs: [] int"), None);
    assert_eq!(first_code("rows: [] line \"r {x:int}\""), None);
    assert_eq!(first_code("xs: [] rest"), Some("E-SOURCE-CONTEXT"));
    assert_eq!(
        first_code("rows: [until blank] int"),
        Some("E-SOURCE-CONTEXT")
    );
}

#[test]
fn matrices_check_their_cells_and_row_boundary() {
    assert_eq!(first_code("x: matrix[1, 1] word"), Some("E-SOURCE-TYPE"));
    assert_eq!(first_code("x: line matrix[1, 1] int"), None);
    assert_eq!(
        first_code("x: line matrix[1, 1] int strict"),
        Some("E-SOURCE-CONTEXT")
    );
    // Strict and wrapped matrices start at a line, free ones at a token.
    assert_eq!(
        first_code("xs: [until blank] matrix[1, 1] int strict"),
        None
    );
    assert_eq!(
        first_code("xs: [until blank] matrix[1, 1] int wrapped"),
        None
    );
    assert_eq!(
        first_code("xs: [until blank] matrix[1, 1] int"),
        Some("E-SOURCE-CONTEXT")
    );
}

#[test]
fn section_labels_must_not_overlap_each_other_or_the_terminator() {
    let arms = |arms: &str| format!("sections until \"END\" {{ {arms} }}");
    assert_eq!(
        first_code(&arms("a: \"rows\" int, b: \"rows 5\" int")),
        Some("E-SOURCE-DUPLICATE")
    );
    assert_eq!(
        first_code(&arms("a: \"x:\" int, b: \"x : y\" int")),
        Some("E-SOURCE-DUPLICATE")
    );
    assert_eq!(first_code(&arms("a: \"row\" int, b: \"rows\" int")), None);
    // An `after` label may equal an inline label: it wins on a bare line.
    assert_eq!(
        first_code(&arms("a: \"rows\" int, b: after \"rows\" int")),
        None
    );
    assert_eq!(
        first_code(&arms("a: \"rows\" int, b: after \"rows 5\" int")),
        Some("E-SOURCE-DUPLICATE")
    );
    assert_eq!(
        first_code(&arms("a: \"END\" int")),
        Some("E-SOURCE-DUPLICATE")
    );
    assert_eq!(
        first_code("sections until \"{n:int} done\" { a: \"-3\" int }"),
        Some("E-SOURCE-DUPLICATE")
    );
    assert_eq!(
        first_code("sections until \"{n:word}\" { a: \"x\" int }"),
        Some("E-SOURCE-PATTERN")
    );
}

#[test]
fn section_arms_check_modifiers_defaults_and_prerequisites() {
    let arms = |arms: &str| format!("sections until eof {{ {arms} }}");
    assert_eq!(
        first_code(&arms("n: \"n\" int default 1, xs: after \"x\" [n] int")),
        None
    );
    assert_eq!(
        first_code(&arms("optional n: \"n\" int, xs: after \"x\" [n] int")),
        Some("E-SOURCE-CONTEXT")
    );
    assert_eq!(
        first_code(&arms(
            "many n: \"n\" int, xs: \"x\" keyed 1..size(n) of int"
        )),
        Some("E-SOURCE-CONTEXT")
    );
    assert_eq!(
        first_code(&arms("optional n: \"n\" int default 1")),
        Some("E-SOURCE-CONTEXT")
    );
    assert_eq!(
        first_code(&arms("many w: \"w\" keyed 1..3 of int")),
        Some("E-SOURCE-CONTEXT")
    );
    assert_eq!(
        first_code(&arms("n: \"n\" word default 1")),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(
        first_code(&arms("n: \"n\" one of \"a\" | \"b\" default \"c\"")),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(
        first_code(&arms("w: \"w\" keyed 1..\"3\" of int")),
        Some("E-SOURCE-TYPE")
    );
}

#[test]
fn optional_values_need_a_present_test_or_flatten() {
    let stations = "stations: [2] { sections until \"END\" { optional e: \"E\" int } }\n";
    assert_eq!(
        first_code(&format!("{stations}x = flatten(stations.e)")),
        None
    );
    assert_eq!(
        first_code(&format!("{stations}x = flatten(stations)")),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(
        first_code(&format!(
            "{stations}check any(s in stations: present(s.e)) \"none\""
        )),
        None
    );
    assert_eq!(first_code("x: int\ncheck present(x) \"x\""), None);
}

#[test]
fn bigints_take_signs_comparisons_sums_and_differences_only() {
    for source in [
        "xs: [2] int\nx = sum(v in xs: v)",
        "m: matrix[1, 1] bigint",
        "x: bigint\ny = -x + 1n - 2n\nz = x < 3n",
        "xs: [2] 1n..<9223372036854775808n\ntotal = sum(xs)",
        "xs: [2] bigint\ntotal = sum(v in xs where v > 0n: v)",
        "xs: [until -1n] bigint",
        "xs: [2] bigint\nm = max(xs)",
    ] {
        assert_eq!(first_code(source), None, "{source}");
    }
    for source in [
        "x = 1n * 2n",
        "x = 1n / 2n",
        "x = 1n % 2n",
        "x = 1n + 1",
        "x: 1n..2",
        "xs: [0n] int",
        "xs: [1] int\nx = xs[0n]",
        "xs: [until 0] bigint",
    ] {
        assert_eq!(first_code(source), Some("E-SOURCE-TYPE"), "{source}");
    }
    assert_eq!(first_code("x: bigint subtract 1"), Some("E-SOURCE-SYNTAX"));
}

#[test]
fn choices_check_their_branches_and_members() {
    for source in [
        "x: choice { \"a\" => a { n: int }, otherwise => b {} }\ncheck x is a \"a\"\ny = x.n",
        "x: choice { \"a\" => a { n: int }, \"b\" => b { n: int } }\ny = x.n + 1",
        "x: [1] choice { \"a\" => a { n: int }, \"b\" => b {} }\ny = flatten(x.n)",
        "x: choice { \"a\" => a { n: int }, \"b\" => b { n: word } }\ny = x is a && x.n > 0",
        "x: choice { line \"p {n:int}\" => p {}, otherwise => q {} }",
        "x: choice { \"{n:int}\" => a {}, \"{w:word}\" => b {} }",
        "x: choice { \"{a:one of \\\"x\\\" | \\\"y\\\"}\" => a {}, \"{b:word}\" => b {} }",
    ] {
        assert_eq!(first_code(source), None, "{source}");
    }
    for (source, code) in [
        ("x: choice {}", "E-SOURCE-SYNTAX"),
        (
            "x: choice { otherwise => a {}, \"b\" => b {} }",
            "E-SOURCE-CONTEXT",
        ),
        (
            "x: choice { \"a\" => a {}, line \"b\" => b {} }",
            "E-SOURCE-CONTEXT",
        ),
        ("x: line choice { line \"a\" => a {} }", "E-SOURCE-CONTEXT"),
        ("x: choice { \"a {r:rest}\" => a {} }", "E-SOURCE-PATTERN"),
        ("x: choice { \"{r:rest}\" => a {} }", "E-SOURCE-CONTEXT"),
        (
            "x: choice { \"a\" => a {}, \"b\" => a {} }",
            "E-SOURCE-DUPLICATE",
        ),
        (
            "x: choice { line \"a :{n:int}\" => a {}, line \"a:{m:bigint}\" => b {} }",
            "E-SOURCE-DUPLICATE",
        ),
        (
            "x: choice { \"a\" => a { n: int }, \"b\" => b { n: word } }\ny = x.n",
            "E-SOURCE-TYPE",
        ),
        (
            "x: choice { \"a\" => a { n: int }, \"b\" => b {} }\ny = x.m",
            "E-SOURCE-NAME",
        ),
        (
            "x: choice { \"a\" => a {}, \"b\" => b {} }\ny = x is c",
            "E-SOURCE-NAME",
        ),
        ("x: int\ny = x is a", "E-SOURCE-TYPE"),
        (
            "x: [1] choice { \"a\" => a {} }\ny = x is a",
            "E-SOURCE-TYPE",
        ),
    ] {
        assert_eq!(first_code(source), Some(code), "{source}");
    }
}

#[test]
fn numeric_readers_and_operators_keep_their_types_apart() {
    assert_eq!(first_code("x: decimal places 18"), None);
    assert_eq!(first_code("x: decimal places 19"), Some("E-SOURCE-NUMBER"));
    assert_eq!(
        first_code("x: decimal places 2 in 0..1.5"),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(first_code("x: float\ny = x % 2.0"), Some("E-SOURCE-TYPE"));
    assert_eq!(first_code("x: float\ny = x + 1"), Some("E-SOURCE-TYPE"));
    assert_eq!(first_code("x: int\ny = round(x)"), Some("E-SOURCE-TYPE"));
    assert_eq!(first_code("x: float\ny = round(x) + 1"), None);
    assert_eq!(first_code("x: 0.0..1.0 subtract 1"), Some("E-SOURCE-TYPE"));
}

#[test]
fn keyed_rows_and_layouts_check_their_parts() {
    assert_eq!(
        first_code("r: keyed 2 by id from 1 line { id: int, v: int }"),
        None
    );
    assert_eq!(
        first_code("r: keyed 2 by id from 1 line { v: int, id: int }"),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(
        first_code("r: keyed 2 by id from 1 line { id: word }"),
        Some("E-SOURCE-TYPE")
    );
    let table = "type P = layouts { \"F\" => full }\n";
    assert_eq!(
        first_code(&format!("{table}p: P\nm: matrix[2, 2] int layout p")),
        None
    );
    assert_eq!(
        first_code("p: word\nm: matrix[2, 2] int layout p"),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(
        first_code(&format!("{table}p: P\nm: matrix[2, 2] float layout p")),
        None
    );
    assert_eq!(
        first_code(&format!("{table}p: P\nm: matrix[2, 2] word layout p")),
        Some("E-SOURCE-TYPE")
    );
    assert_eq!(
        first_code("type P = layouts { \"F\" => full, \"F\" => lower by rows }"),
        Some("E-SOURCE-DUPLICATE")
    );
}

#[test]
fn instances_check_their_count_key_and_start() {
    for (source, code) in [
        ("instances 2 key name { name: word }", None),
        ("n: int\ninstances n { id: int }", None),
        (
            "instances key shop.seed { shop: line \"{seed:int}\" }",
            None,
        ),
        (
            "instances key id { sections until eof { optional id: \"id\" word } }",
            None,
        ),
        ("instances key k { k: decimal places 2 }", None),
        ("instances key k { k: float }", Some("E-SOURCE-TYPE")),
        (
            "instances key k { x: int\nk = x > 0 }",
            Some("E-SOURCE-TYPE"),
        ),
        ("instances 1.5 { x: int }", Some("E-SOURCE-TYPE")),
        ("instances key missing { x: int }", Some("E-SOURCE-NAME")),
        ("x: int\ninstances { x: int }", Some("E-SOURCE-DUPLICATE")),
        ("instances { n = 1 }", Some("E-SOURCE-CONTEXT")),
        ("instances 0 { n = 1 }", None),
    ] {
        assert_eq!(first_code(source), code, "{source}");
    }
}

#[test]
fn characters_and_vocabulary_indices_check_their_alphabets() {
    for (source, code) in [
        ("x: line chars", None),
        ("x: line chars \".#\" as indices from 1", None),
        ("x: one of \"a\" | \"b\" as indices from 0", None),
        ("x: chars", Some("E-SOURCE-CONTEXT")),
        ("x: line [] chars", Some("E-SOURCE-CONTEXT")),
        ("x: line chars \"\"", Some("E-SOURCE-TYPE")),
        ("x: line chars \"aba\"", Some("E-SOURCE-DUPLICATE")),
        (
            "x: line chars \"ab\" as indices from 9223372036854775807",
            Some("E-SOURCE-NUMBER"),
        ),
        (
            "x: one of \"a\" | \"b\" as indices from 9223372036854775807",
            Some("E-SOURCE-NUMBER"),
        ),
    ] {
        assert_eq!(first_code(source), code, "{source}");
    }
}

#[test]
fn a_binder_ranges_over_matrix_rows() {
    assert_eq!(
        first_code("m: matrix[2, 2] int\ncheck all(r in m: distinct(r)) \"repeated\""),
        None
    );
    assert_eq!(
        first_code("m: matrix[2, 2] int\ntotal = sum(r in m: sum(r))"),
        None
    );
    assert_eq!(
        first_code("m: matrix[2, 2] int\ncheck all(r in m: r > 0) \"row\""),
        Some("E-SOURCE-TYPE")
    );
}

/// The code of the first error of `source` and the source text it selects.
fn first_selection(source: &str) -> Option<(&'static str, &str)> {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    gecode_iris_sema::analyze(&parsed)
        .first_error()
        .map(|error| (error.code.as_str(), &source[error.range]))
}

#[test]
fn misplaced_items_are_context_errors_at_their_keyword() {
    assert_eq!(
        first_selection("x: int\ny: [2] { param n: int }"),
        Some(("E-SOURCE-CONTEXT", "param"))
    );
    assert_eq!(
        first_selection("y: [2] { comment \"#\" }"),
        Some(("E-SOURCE-CONTEXT", "comment"))
    );
    assert_eq!(
        first_selection("x: line { instances { a: int } }"),
        Some(("E-SOURCE-CONTEXT", "instances"))
    );
    assert_eq!(
        first_selection("instances { a: int }\ninstances { b: int }"),
        Some(("E-SOURCE-CONTEXT", "instances"))
    );
}

#[test]
fn prefixes_are_nonempty_and_do_not_overlap() {
    assert_eq!(
        first_selection("stop \"\"\nx: int"),
        Some(("E-SOURCE-PATTERN", "\"\""))
    );
    assert_eq!(
        first_selection("comment \"#\" \"\"\nx: int"),
        Some(("E-SOURCE-PATTERN", "\"\""))
    );
    assert_eq!(
        first_selection("comment \"#\"\nstop \"#!\"\nx: int"),
        Some(("E-SOURCE-DUPLICATE", "\"#!\""))
    );
}

#[test]
fn incompatible_schemas_select_the_construct_that_requires_them() {
    assert_eq!(
        first_selection("x: int subtract 1.5"),
        Some(("E-SOURCE-TYPE", "subtract"))
    );
    assert_eq!(
        first_selection("a: [2] int\ncheck all(x in a: x) \"m\""),
        Some(("E-SOURCE-TYPE", "all"))
    );
    assert_eq!(
        first_selection("a: [2] int\nlet s = sum(x in a: x > 0)"),
        Some(("E-SOURCE-TYPE", "sum"))
    );
    assert_eq!(
        first_selection("a: [2] int\nlet s = size(a, a)"),
        Some(("E-SOURCE-TYPE", "size"))
    );
    assert_eq!(
        first_selection("a: int\nlet b = a.x"),
        Some(("E-SOURCE-TYPE", "x"))
    );
    assert_eq!(
        first_selection("a: { b: int }\nlet c = a.x"),
        Some(("E-SOURCE-NAME", "x"))
    );
    assert_eq!(
        first_selection("a: [2] int\nlet b = a[\"x\"]"),
        Some(("E-SOURCE-TYPE", "[\"x\"]"))
    );
}

#[test]
fn a_malformed_capture_selects_the_whole_pattern() {
    for source in [
        "line \"{x:[2] int}\"",
        "line \"{x:raw}\"",
        "line \"{x:int,}\"",
    ] {
        let pattern = &source[5..];
        assert_eq!(
            first_selection(source),
            Some(("E-SOURCE-PATTERN", pattern)),
            "{source}"
        );
    }
    assert_eq!(first_selection("type b = 1..9\nline \"{x:b}\""), None);
}

#[test]
fn an_instance_body_shadows_a_prefix_binding_but_not_a_prefix_field() {
    assert_eq!(
        first_selection("let n = 3\ninstances { let n = 4, a: int }"),
        None
    );
    assert_eq!(
        first_selection("n: int\ninstances { n: int }"),
        Some(("E-SOURCE-DUPLICATE", "n"))
    );
}

#[test]
fn a_backslash_before_a_line_break_is_an_invalid_escape() {
    assert_eq!(
        first_selection("expect \"a\\\nb\"").map(|(code, _)| code),
        Some("E-SOURCE-STRING")
    );
}

#[test]
fn a_key_path_is_resolved_after_the_body_and_names_a_field() {
    for (source, code, start, end) in [
        (
            "instances key k { x: int, stop \"a\" }",
            "E-SOURCE-CONTEXT",
            26,
            30,
        ),
        ("instances key f(1) { x: int }", "E-SOURCE-SYNTAX", 15, 16),
        ("instances key true { x: int }", "E-SOURCE-NAME", 14, 18),
        (
            "x: int\ncheck x > 1 at x(1) \"m\"",
            "E-SOURCE-SYNTAX",
            23,
            24,
        ),
        ("x: int\ncheck x > 1 at true \"m\"", "E-SOURCE-NAME", 22, 26),
    ] {
        assert_first_error(source, code, start, end);
    }
}

fn assert_first_error(source: &str, code: &str, start: u32, end: u32) {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    let analysis = gecode_iris_sema::analyze(&parsed);
    let error = analysis.first_error().unwrap();
    assert_eq!(error.code.as_str(), code, "{source}");
    assert_eq!(
        (u32::from(error.range.start()), u32::from(error.range.end())),
        (start, end),
        "{source}"
    );
}

/// The grammar lexes `true` and `false` as literals where an expression can
/// start and as names where only a name can.
#[test]
fn booleans_are_literals_in_expressions_and_names_in_paths() {
    for (source, code, start, end) in [
        ("x = true(1)", "E-SOURCE-SYNTAX", 8, 9),
        ("x = false.a", "E-SOURCE-SYNTAX", 9, 10),
        ("x = true[1]", "E-SOURCE-SYNTAX", 8, 9),
        ("x: [true.a] int", "E-SOURCE-SYNTAX", 8, 9),
        ("x: int subtract true.a", "E-SOURCE-SYNTAX", 20, 21),
        ("instances true.a { a: int }", "E-SOURCE-SYNTAX", 14, 15),
        ("x: 0..true", "E-SOURCE-TYPE", 3, 10),
        ("true: int", "E-SOURCE-NAME", 0, 4),
        ("x: matrix[2, 2] int layout true", "E-SOURCE-NAME", 27, 31),
        (
            "x: matrix[2, 2] int layout true.a",
            "E-SOURCE-LIBRARY",
            27,
            31,
        ),
        (
            "x: int\ncheck x > 1 at true[0] \"m\"",
            "E-SOURCE-NAME",
            22,
            26,
        ),
        ("x: matrix[2, 2] int layout 1", "E-SOURCE-SYNTAX", 27, 28),
    ] {
        assert_first_error(source, code, start, end);
    }
}

/// A word before `:` or `=` starts a declaration only at the start of a
/// statement, and never across a line break.
#[test]
fn a_bound_or_an_option_before_a_colon_is_no_declaration() {
    for (source, start, end) in [
        ("a: 0..n\n= 1", 8, 9),
        ("a: 0.. n: int", 7, 8),
        ("x: matrix[2, 2] int layout: int", 26, 27),
        ("x: matrix[2, 2] int strict = 1", 27, 28),
        ("n: int\nx = n is: int", 15, 16),
    ] {
        assert_first_error(source, "E-SOURCE-SYNTAX", start, end);
    }
}

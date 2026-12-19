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

fn first_message(source: &str) -> Option<String> {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    gecode_iris_sema::analyze(&parsed)
        .first_error()
        .map(|error| error.message.clone())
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
fn later_forms_are_rejected_with_their_owning_task() {
    for (source, task) in [
        (
            "sections until eof { x: \"x\" float default 1.5 }",
            "v1-027",
        ),
        ("m: matrix[1, 1] int\nx = flatten(m)", "v1-027"),
    ] {
        let message = first_message(source).unwrap_or_default();
        assert!(
            message.contains(&format!("not implemented yet ({task})")),
            "{source}: {message}"
        );
    }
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
        "xs: [2] bigint\nm = max(xs)",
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
            Some("E-SOURCE-TYPE"),
        ),
        (
            "x: one of \"a\" | \"b\" as indices from 9223372036854775807",
            Some("E-SOURCE-TYPE"),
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

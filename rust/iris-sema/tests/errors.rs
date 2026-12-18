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
        ("x: one of \"a\" | \"b\" as indices from 0", "v1-026"),
        ("xs: [2] int\nx = sum(v in xs: v)", "v1-025"),
        ("m: matrix[1, 1] int\nx = flatten(m)", "v1-027"),
        ("m: matrix[1, 1] bigint", "v1-025"),
    ] {
        let message = first_message(source).unwrap_or_default();
        assert!(
            message.contains(&format!("not implemented yet ({task})")),
            "{source}: {message}"
        );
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

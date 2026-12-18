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

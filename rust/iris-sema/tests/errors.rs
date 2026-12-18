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

//! Nested supported readers remain usable. Unbounded 0.1 spine tests run in the archive.
#[test]
fn nested_readers_preserve_source() {
    let source = format!("values: {}int", "[1] ".repeat(32));
    let parsed = gecode_iris_syntax::parse(
        source.as_bytes(),
        "nested",
        gecode_iris_syntax::LanguageVersion::SUPPORTED,
    )
    .unwrap();
    assert!(parsed.diagnostics().is_empty());
    assert_eq!(parsed.syntax().to_string(), source);
}

use gecode_iris_gen::{Language, ViewError, builder_code, view_code};
use gecode_iris_sema::analyze;
use gecode_iris_syntax::{LanguageVersion, parse};

#[test]
fn views_use_the_prepared_schema_even_when_arrays_are_empty() {
    let parsed = parse(
        b"jobs: [0] { steps: [0] { duration: int } }",
        "reader",
        LanguageVersion::SUPPORTED,
    )
    .unwrap();
    let analysis = analyze(&parsed);
    let source = view_code(&parsed, &analysis, Language::Rust).unwrap();
    assert!(source.contains("fn duration(self) -> i64"));
    assert!(source.contains("fn jobs(self) -> impl ExactSizeIterator"));
    for language in Language::ALL {
        assert!(matches!(
            builder_code(&parsed, &analysis, *language),
            Err(ViewError::Unsupported(_))
        ));
        if *language != Language::Rust {
            assert!(matches!(
                view_code(&parsed, &analysis, *language),
                Err(ViewError::NoPrinter(_))
            ));
        }
    }
}

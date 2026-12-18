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

#[test]
fn matrix_views_borrow_the_cells_of_their_type() {
    let parsed = parse(
        b"ints: matrix[1, 1] int\ndecimals: matrix[1, 1] decimal places 1\nfloats: matrix[1, 1] float",
        "reader",
        LanguageVersion::SUPPORTED,
    )
    .unwrap();
    let source = view_code(&parsed, &analyze(&parsed), Language::Rust).unwrap();
    assert!(source.contains("fn ints(self) -> gecode_iris::record::IntMatrix<'a>"));
    assert!(source.contains("fn decimals(self) -> gecode_iris::record::IntMatrix<'a>"));
    assert!(source.contains("fn floats(self) -> gecode_iris::record::FloatMatrix<'a>"));
    assert!(source.contains(".as_float_matrix()"));
}

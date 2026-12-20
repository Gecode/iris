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
    assert!(builder_code(&parsed, &analysis, Language::Rust).is_ok());
    for language in Language::ALL {
        if !matches!(
            language,
            Language::Rust | Language::Python | Language::TypeScript | Language::Cpp
        ) {
            assert!(matches!(
                builder_code(&parsed, &analysis, *language),
                Err(ViewError::NoBuilder(_))
            ));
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

#[test]
fn variant_views_are_enums_of_arm_payloads_and_bigints_borrow_exact_values() {
    let parsed = parse(
        b"x: choice {\n  \"n\" => number { value: bigint }\n  otherwise => self { cells: matrix[1, 1] bigint }\n}",
        "reader",
        LanguageVersion::SUPPORTED,
    )
    .unwrap();
    let source = view_code(&parsed, &analyze(&parsed), Language::Rust).unwrap();
    assert!(source.contains(
        "pub enum RootX<'a> {\n    Number(RootXNumber<'a>),\n    Self2(RootXSelf<'a>),\n}"
    ));
    assert!(source.contains("\"number\" => Self::Number(RootXNumber(value_)),"));
    assert!(source.contains("_ => Self::Self2(RootXSelf(value_)),"));
    assert!(source.contains("Self::Self2(_) => \"self\","));
    assert!(
        source.contains(
            "fn x(self) -> RootX<'a> {\n        RootX::new(self.0.field(\"x\").unwrap())"
        )
    );
    assert!(source.contains("fn value(self) -> &'a gecode_iris::BigInt"));
    assert!(source.contains("fn cells(self) -> gecode_iris::record::BigIntMatrix<'a>"));
}

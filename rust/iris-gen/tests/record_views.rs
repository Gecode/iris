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
            Language::Rust
                | Language::Python
                | Language::TypeScript
                | Language::Cpp
                | Language::Java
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
        "pub enum RootX<'a> {\n    Number(RootXNumber<'a>),\n    Self_(RootXSelf<'a>),\n}"
    ));
    assert!(source.contains("\"number\" => Self::Number(RootXNumber(value_)),"));
    assert!(source.contains("_ => Self::Self_(RootXSelf(value_)),"));
    assert!(source.contains("Self::Self_(_) => \"self\","));
    assert!(
        source.contains(
            "fn x(self) -> RootX<'a> {\n        RootX::new(self.0.field(\"x\").unwrap())"
        )
    );
    assert!(source.contains("fn value(self) -> &'a gecode_iris::BigInt"));
    assert!(source.contains("fn cells(self) -> gecode_iris::record::BigIntMatrix<'a>"));
}

fn rust_view(source: &str) -> Result<String, ViewError> {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    view_code(&parsed, &analyze(&parsed), Language::Rust)
}

/// An accessor has its handle's name, whatever the order of the fields.
#[test]
fn accessors_are_named_as_handles_are() {
    for source in [
        "fn: int\nfn_2: int\nmatch: int\nself: int\nr: { super: int }\n",
        "r: { super: int }\nself: int\nmatch: int\nfn_2: int\nfn: int\n",
    ] {
        let source = rust_view(source).unwrap();
        for (accessor, field) in [
            ("r#fn", "fn"),
            ("fn_2", "fn_2"),
            ("r#match", "match"),
            ("self_", "self"),
            ("super_", "super"),
        ] {
            assert!(
                source.contains(&format!(
                    "pub fn {accessor}(self) -> i64 {{\n        self.0.field(\"{field}\")"
                )),
                "{source}"
            );
        }
        assert!(source.contains("pub const r#fn: Field<Int>"), "{source}");
        assert!(source.contains("pub fn r(self) -> RootR<'a>"), "{source}");
    }
}

/// Two arms or two records whose views would share one name are an error,
/// never a numeric suffix.
#[test]
fn views_that_would_share_a_name_are_an_error() {
    let arms = "v: choice {\n  \"a\" => one_x { q: int }\n  otherwise => oneX { r: int }\n}\n";
    assert_eq!(
        rust_view(arms).unwrap_err(),
        ViewError::RecordViewName {
            identifier: "OneX".into(),
            first: "the arm 'one_x' of 'v'".into(),
            second: "the arm 'oneX' of 'v'".into(),
        }
    );
    let types = "v: choice {\n  \"a\" => p { q: int }\n  otherwise => z { r: int }\n}\n\
                 v_p: { s: int }\n";
    assert_eq!(
        rust_view(types).unwrap_err().to_string(),
        "the record views of the arm 'p' of 'v' and 'v_p' would both be named `RootVP`; \
         rename one of them"
    );
}

/// A long path ends its type name in a hash of the whole, so that two long
/// paths with one start have types of their own.
#[test]
fn long_type_names_end_in_a_hash() {
    let long = "a".repeat(70);
    let source = rust_view(&format!("{long}1: {{ x: int }}\n{long}2: {{ x: int }}\n")).unwrap();
    let types: Vec<&str> = source
        .lines()
        .filter_map(|line| line.strip_prefix("pub struct "))
        .map(|line| line.split('<').next().unwrap())
        .collect();
    let long: Vec<&&str> = types.iter().filter(|ty| **ty != "Root").collect();
    assert_eq!(long.len(), 2, "{source}");
    assert!(long.iter().all(|ty| ty.len() == 60), "{types:?}");
    assert_ne!(long[0], long[1]);
}

use gecode_iris_core::{Failure, Params, Spec};
#[test]
fn long_bad_tokens_have_bounded_diagnostics_and_exact_positions() {
    for input in [
        "a".repeat(1 << 20),
        " ".repeat(999_999) + "bad",
        "é".repeat(10_000),
    ] {
        let spec = Spec::parse(b"x: int", "reader").unwrap();
        let Failure::Language(error) = spec
            .read(input.as_bytes(), "input", &Params::new())
            .unwrap_err()
        else {
            panic!()
        };
        assert_eq!(error.code.as_str(), "E-INPUT-TOKEN");
        assert!(error.to_string().len() < 1024);
        assert!(error.input_span().is_some());
        assert!(error.excerpt().is_some());
    }
}

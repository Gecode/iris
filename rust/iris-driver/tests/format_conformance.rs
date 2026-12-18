use gecode_iris_syntax::{FormatOptions, LanguageVersion, format};
use std::path::PathBuf;
#[test]
fn formatting_preserves_supported_reads_at_every_width() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let paths = gecode_iris_conformance::case::discover_for_version(
        &[repo.join("conformance/cases/1.0")],
        "1.0",
        None,
    )
    .unwrap();
    let mut checked = 0;
    for path in paths {
        let case = gecode_iris_conformance::case::Case::load(&path, "1.0").unwrap();
        let source = std::fs::read(&case.spec).unwrap();
        let Ok(spec) = gecode_iris_core::Spec::parse(&source, "reader") else {
            continue;
        };
        let Some(input) = case.input else { continue };
        if case.operation != gecode_iris_conformance::case::Operation::Read || case.params.is_some()
        {
            continue;
        }
        let input = std::fs::read(input).unwrap();
        let before = spec.read(&input, "input", &gecode_iris_core::Params::new());
        for width in [40, 80, 100] {
            let options = FormatOptions { line_width: width };
            let formatted = format(&source, "reader", LanguageVersion::SUPPORTED, options).unwrap();
            assert_eq!(
                format(
                    formatted.as_bytes(),
                    "reader",
                    LanguageVersion::SUPPORTED,
                    options
                )
                .unwrap(),
                formatted
            );
            let after = gecode_iris_core::Spec::parse(formatted.as_bytes(), "reader")
                .unwrap()
                .read(&input, "input", &gecode_iris_core::Params::new());
            match (&before, after) {
                (Ok(before), Ok(after)) => {
                    assert_eq!(before.to_json().unwrap(), after.to_json().unwrap())
                }
                (
                    Err(gecode_iris_core::Failure::Language(before)),
                    Err(gecode_iris_core::Failure::Language(after)),
                ) => {
                    assert_eq!(before.code, after.code);
                    let before_json: serde_json::Value =
                        serde_json::from_slice(&before.to_json().unwrap()).unwrap();
                    let after_json: serde_json::Value =
                        serde_json::from_slice(&after.to_json().unwrap()).unwrap();
                    assert_eq!(before_json["path"], after_json["path"]);
                    assert_eq!(
                        before.input_span().map(|s| &s.bytes),
                        after.input_span().map(|s| &s.bytes)
                    );
                }
                other => panic!("{} {other:?}", path.display()),
            }
        }
        checked += 1;
    }
    assert!(checked >= 20, "{checked}");
}

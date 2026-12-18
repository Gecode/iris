use gecode_iris_syntax::{LanguageVersion, parse};

#[test]
fn reports_and_validates_the_supported_version() {
    assert_eq!(LanguageVersion::SUPPORTED.as_str(), "1.0");
    let version = "1.0".parse::<LanguageVersion>().unwrap();
    let parsed = parse(b"x:int", "x.iris", version).unwrap();
    assert_eq!(parsed.version(), LanguageVersion::V1_0);
    for value in ["0.1", "99.0"] {
        let error = value.parse::<LanguageVersion>().unwrap_err();
        assert_eq!(error.0, value);
        assert_eq!(
            error.to_string(),
            format!("unsupported language version {value}; supported: 1.0")
        );
    }
}

use gecode_iris_syntax::{LanguageVersion, parse};

#[test]
fn reports_and_validates_the_supported_version() {
    assert_eq!(LanguageVersion::SUPPORTED.as_str(), "0.1");
    let version = "0.1".parse::<LanguageVersion>().unwrap();
    let parsed = parse(b"x:int", "x.iris", version).unwrap();
    assert_eq!(parsed.version(), LanguageVersion::V0_1);
    for value in ["1.0", "99.0"] {
        let error = value.parse::<LanguageVersion>().unwrap_err();
        assert_eq!(error.0, value);
        assert_eq!(
            error.to_string(),
            format!("unsupported language version {value}; supported: 0.1")
        );
    }
}

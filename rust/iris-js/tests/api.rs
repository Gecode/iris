use iris_js::{SpecHandle, language_version};
#[test]
fn schema_preparation_is_live_and_binary_record_transport_is_explicitly_pending() {
    assert_eq!(language_version(), "1.0");
    let handle = SpecHandle::parse(b"rows: [0] { duration: int }", "reader").unwrap();
    let error = handle.read(b"", "input", vec![]).unwrap_err();
    let error: serde_json::Value = serde_json::from_str(&error).unwrap();
    assert_eq!(error["kind"], "host");
    assert_eq!(error["category"], "unsupported");
    assert!(error["message"].as_str().unwrap().contains("v1-053"));
    assert!(SpecHandle::parse(b"rows: [0] { x: 0..<missing }", "reader").is_err());
}

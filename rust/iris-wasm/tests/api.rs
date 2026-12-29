use serde_json::{Value, json};
#[test]
fn preparation_and_formatting_report_the_actual_language() {
    let request =
        json!({"language":"1.0","spec":"rows:[0]{duration:int}","specOrigin":"reader"}).to_string();
    let checked: Value = serde_json::from_str(&iris_wasm::check(&request)).unwrap();
    assert_eq!(checked["kind"], "checked");
    let formatted: Value = serde_json::from_str(&iris_wasm::format(&request)).unwrap();
    assert_eq!(formatted["kind"], "formatted");
    let spec =
        gecode_iris_core::Spec::parse(formatted["spec"].as_str().unwrap().as_bytes(), "reader")
            .unwrap();
    assert!(
        spec.read(b"", "input", &gecode_iris_core::Params::new())
            .is_ok()
    );
    let refused: Value =
        serde_json::from_str(&iris_wasm::check(&request.replace("1.0", "0.1"))).unwrap();
    assert_eq!(refused["kind"], "host");
    let read = json!({"language":"1.0","spec":"x: int","specOrigin":"reader","input":"7","inputOrigin":"input","params":[]}).to_string();
    let output: Value = serde_json::from_str(&iris_wasm::read(&read)).unwrap();
    assert_eq!(output["category"], "unsupported");
    assert!(output["message"].as_str().unwrap().contains("v1-072"));
}

#[test]
fn nesting_beyond_the_maximum_is_a_resource_stop() {
    let spec = format!("{}y: int{}", "x: {".repeat(257), "}".repeat(257));
    let request = json!({"language":"1.0","spec":spec,"specOrigin":"reader"}).to_string();
    let checked: Value = serde_json::from_str(&iris_wasm::check(&request)).unwrap();
    assert_eq!(checked["kind"], "host", "{checked}");
    assert_eq!(checked["category"], "resource");
    assert!(
        checked["message"]
            .as_str()
            .unwrap()
            .contains("nested too deeply for this implementation")
    );
}

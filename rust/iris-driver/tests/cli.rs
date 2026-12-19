use std::process::Command;
#[test]
fn version_refusal_and_unavailable_operations_have_distinct_statuses() {
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris");
    let refusal = Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .arg("parse")
        .arg(&source)
        .args(["--version", "9.9"])
        .output()
        .unwrap();
    assert_eq!(refusal.status.code(), Some(1));
    let error: serde_json::Value = serde_json::from_slice(&refusal.stdout).unwrap();
    assert_eq!(error["code"], "E-CALL-VERSION");
    assert_eq!(error["class"], "caller");
    let unavailable = Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .arg("dzn")
        .arg(&source)
        .arg(source.with_file_name("input.bin"))
        .output()
        .unwrap();
    assert_eq!(unavailable.status.code(), Some(2));
    assert!(unavailable.stdout.is_empty());
    assert!(String::from_utf8_lossy(&unavailable.stderr).contains("v1-027"));

    let dir = tempfile::tempdir().unwrap();
    let reader = dir.path().join("reader.iris");
    let input = dir.path().join("input.txt");
    std::fs::write(&reader, "rows: [9223372036854775807] {}").unwrap();
    std::fs::write(&input, "").unwrap();
    let limited = Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .arg("read")
        .arg(&reader)
        .arg(&input)
        .args(["--version", "1.0"])
        .output()
        .unwrap();
    assert_eq!(limited.status.code(), Some(3));
    assert!(limited.stdout.is_empty());
    assert!(String::from_utf8_lossy(&limited.stderr).contains("resource"));
}

#[test]
fn whole_file_operations_and_selectors_follow_the_protocol() {
    let dir = tempfile::tempdir().unwrap();
    let reader = dir.path().join("reader.iris");
    let input = dir.path().join("input.txt");
    std::fs::write(&reader, "instances key name { name: word }").unwrap();
    std::fs::write(&input, "a b").unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_iris-driver"))
            .arg(args[0])
            .arg(&reader)
            .arg(&input)
            .args(&args[1..])
            .output()
            .unwrap()
    };
    let document = |output: &std::process::Output| -> serde_json::Value {
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let all = document(&run(&["read_all"]));
    assert_eq!(
        all["data"],
        serde_json::json!([{"name": "a"}, {"name": "b"}])
    );
    let catalog = document(&run(&["catalog", "--format", "json"]));
    assert_eq!(catalog["catalog"][1]["key"]["value"], "b");
    for selector in [r#"{"index":1}"#, r#"{"key_string":"b"}"#] {
        let selected = document(&run(&["read", "--selector", selector]));
        assert_eq!(selected["data"], serde_json::json!({"name": "b"}));
    }
    let wrong_type = run(&["read", "--selector", r#"{"key_int":1}"#]);
    assert_eq!(wrong_type.status.code(), Some(1));
    let error: serde_json::Value = serde_json::from_slice(&wrong_type.stdout).unwrap();
    assert_eq!(error["code"], "E-CALL-SELECTOR");

    // Malformed selectors and selectors where none belongs are misuse.
    for args in [
        &["read", "--selector", "{}"][..],
        &["read", "--selector", r#"{"index":-1}"#],
        &["read", "--selector", r#"{"index":1,"key_int":1}"#],
        &["read", "--selector", r#"{"key_string":1}"#],
        &["read", "--selector", r#"{"position":1}"#],
        &[
            "read",
            "--selector",
            r#"{"index":1}"#,
            "--selector",
            r#"{"index":0}"#,
        ],
        &["read_all", "--selector", r#"{"index":0}"#],
        &["catalog", "--selector", r#"{"index":0}"#],
        &["read_all", "--format", "json"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
    // Catalog dzn and dzn with a selector are later work.
    for args in [
        &["catalog", "--format", "dzn"][..],
        &["dzn", "--selector", r#"{"index":0}"#],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("v1-027"));
    }
}

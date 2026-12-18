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

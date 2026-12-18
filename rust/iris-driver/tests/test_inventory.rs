use std::{collections::BTreeSet, path::PathBuf};
#[test]
fn every_test_target_is_active_or_explicitly_archived() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(repo.join("conformance/gaps/rust-tests.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        manifest["revision"],
        "e32d9f308c9593116505843ef1f3cb432250cd56"
    );
    let mut remaining = manifest["families"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    for (component, active) in manifest["active"].as_object().unwrap() {
        let directory = repo.join("rust").join(component);
        let cargo = std::fs::read_to_string(directory.join("Cargo.toml")).unwrap();
        for path in active.as_array().unwrap() {
            let path = path.as_str().unwrap();
            assert!(directory.join(path).is_file());
            assert!(cargo.contains(&format!("path = {path:?}")));
        }
        for file in std::fs::read_dir(directory.join("tests"))
            .unwrap()
            .map(Result::unwrap)
        {
            let file = file.path();
            if file.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let relative = format!("tests/{}", file.file_name().unwrap().to_string_lossy());
            if active
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry == &relative)
            {
                continue;
            }
            let path = format!("rust/{component}/{relative}");
            let entry = &manifest["families"][&path];
            assert!(!entry["reason"].as_str().unwrap().is_empty());
            assert!(entry["task"].as_str().unwrap().starts_with("v1-"));
            assert!(remaining.remove(&path), "unlisted inactive test {path}");
        }
    }
    assert!(
        remaining.is_empty(),
        "stale archived families {remaining:?}"
    );
}

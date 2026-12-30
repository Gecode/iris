//! Draft documents and transport are checked without a 1.0 reader.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gecode_iris_conformance::canonical::{Outcome, OutcomeKind};
use gecode_iris_conformance::case::{Case, Operation, discover_for_version};
use gecode_iris_conformance::driver::DriverCommand;
use gecode_iris_conformance::report::differences;
use serde_json::{Value, json};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every 1.0 case: the suite and the format library.
fn draft_cases() -> Vec<PathBuf> {
    let roots = [
        repository().join("conformance/cases/1.0"),
        repository().join("formats"),
    ];
    discover_for_version(&roots, "1.0", None).unwrap()
}
fn decode(kind: OutcomeKind, value: &Value) -> Result<Outcome, String> {
    Outcome::decode(kind, value.to_string().as_bytes(), "1.0")
}
fn data(schema: Value, value: Value) -> Value {
    json!({"iris":"1.0","schema":schema,"data":value})
}

#[test]
fn recursive_shapes_are_checked_even_when_empty() {
    let valid = data(
        json!({"record":[
            ["xs",{"array":{"variant":[["n",{"record":[["v","bigint"]]}],["s",{"record":[["v","string"]]}]]}}],
            ["m",{"matrix":{"type":"int","places":1}}],
            ["name",{"optional":"string"}],
            ["slots",{"array":{"optional":"int"}}]
        ]}),
        json!({"xs":[],"m":{"shape":[0,3],"rows":[]},"slots":[1,null,0]}),
    );
    decode(OutcomeKind::Data, &valid).unwrap();
    for (pointer, replacement) in [
        ("/iris", json!("0.1")),
        ("/data/m/shape", json!([1, 3])),
        ("/data/slots/0", json!("1")),
        ("/data/name", Value::Null),
        (
            "/schema/record/0/1/array/variant/0/1",
            json!({"record":[["v","unknown"]]}),
        ),
        ("/schema/record/1/1/matrix/places", json!(19)),
    ] {
        let mut bad = valid.clone();
        if pointer == "/data/name" {
            bad["data"]["name"] = replacement;
        } else {
            *bad.pointer_mut(pointer).unwrap() = replacement;
        }
        assert!(decode(OutcomeKind::Data, &bad).is_err(), "{bad}");
    }
    let mut unknown = valid.clone();
    unknown["extra"] = json!(0);
    assert!(decode(OutcomeKind::Data, &unknown).is_err());
    assert!(
        Outcome::decode(
            OutcomeKind::Data,
            br#"{"iris":"1.0","schema":{"record":[]},"data":{},"data":{}}"#,
            "1.0"
        )
        .is_err()
    );
    for digits in ["+1", "01", "-0", "1n", ""] {
        assert!(
            decode(
                OutcomeKind::Data,
                &data(json!({"record":[["v","bigint"]]}), json!({"v":digits}))
            )
            .is_err()
        );
    }
}

/// The readers accept `_` as the tag of a choice arm (question 11 of
/// docs/1.0-open-questions.md), but give no field that name.
#[test]
fn a_discard_name_is_a_tag_and_no_field() {
    let schema = json!({"record":[["v",{"variant":[["_",{"record":[]}]]}]]});
    let tagged = data(schema, json!({"v":{"$tag":"_"}}));
    decode(OutcomeKind::Data, &tagged).unwrap();
    let field = data(json!({"record":[["_","int"]]}), json!({"_":1}));
    assert!(decode(OutcomeKind::Data, &field).is_err());
    let within = data(
        json!({"record":[["v",{"variant":[["_",{"record":[["_","int"]]}]]}]]}),
        json!({"v":{"$tag":"_","_":1}}),
    );
    assert!(decode(OutcomeKind::Data, &within).is_err());
}

#[test]
fn numeric_comparison_follows_the_schema_and_keeps_dimensions() {
    let schema = json!({"record":[["x","float"],["n","int"],["m",{"matrix":"int"}]]});
    let a = data(
        schema.clone(),
        json!({"x":1,"n":9223372036854775807_i64,"m":{"shape":[0,3],"rows":[]}}),
    );
    let mut b = a.clone();
    b["data"]["x"] = json!(1.0);
    assert_eq!(decode(OutcomeKind::Data, &a), decode(OutcomeKind::Data, &b));
    b["data"]["n"] = json!(9223372036854775806_i64);
    assert_ne!(decode(OutcomeKind::Data, &a), decode(OutcomeKind::Data, &b));
    b = a.clone();
    b["data"]["m"]["shape"][1] = json!(4);
    assert_ne!(decode(OutcomeKind::Data, &a), decode(OutcomeKind::Data, &b));
    let mut a = a;
    a["data"]["x"] = json!(-0.0);
    b = a.clone();
    b["data"]["x"] = json!(0);
    assert_ne!(decode(OutcomeKind::Data, &a), decode(OutcomeKind::Data, &b));
    assert!(Outcome::decode(OutcomeKind::Data, a.to_string().as_bytes(), "0.1").is_err());
}

#[test]
fn errors_compare_both_spans_paths_instance_and_ordered_context() {
    let span = json!({"origin":null,"start":1,"end":2,"line":1,"column":2});
    let a = json!({"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"a",
        "spec_span":span,"input_span":span,"path":["xs",0],"instance":1,
        "context":[{"path":["x"],"input_span":span},{"path":["y"],"input_span":span}]});
    let mut b = a.clone();
    b["spec_span"]["origin"] = json!("test.iris");
    assert_eq!(
        decode(OutcomeKind::Error, &a),
        decode(OutcomeKind::Error, &b)
    );
    // The message of a check is the reader spec's own text; the wording of
    // any other message is the implementation's.
    b["message"] = json!("different");
    assert_ne!(
        decode(OutcomeKind::Error, &a),
        decode(OutcomeKind::Error, &b)
    );
    let mut other = a.clone();
    other["code"] = json!("E-INPUT-MISSING");
    other["class"] = json!("input");
    let mut reworded = other.clone();
    reworded["message"] = json!("different");
    assert_eq!(
        decode(OutcomeKind::Error, &other).unwrap(),
        decode(OutcomeKind::Error, &reworded).unwrap()
    );
    for pointer in [
        "/input_span/start",
        "/spec_span/start",
        "/instance",
        "/path/1",
        "/context/0/input_span/start",
    ] {
        let mut b = a.clone();
        *b.pointer_mut(pointer).unwrap() = if pointer == "/path/1" {
            json!(1)
        } else {
            json!(0)
        };
        assert!(
            !differences(
                &decode(OutcomeKind::Error, &a).unwrap(),
                &decode(OutcomeKind::Error, &b).unwrap()
            )
            .is_empty()
        );
    }
    let mut b = a.clone();
    b["context"].as_array_mut().unwrap().reverse();
    assert_ne!(
        decode(OutcomeKind::Error, &a),
        decode(OutcomeKind::Error, &b)
    );
    for (member, value) in [
        ("class", json!("input")),
        ("code", json!("E-EXPECTED-VALUE")),
        ("instance", json!(-1)),
        ("path", json!([true])),
    ] {
        let mut b = a.clone();
        b[member] = value;
        assert!(decode(OutcomeKind::Error, &b).is_err());
    }
}

#[test]
fn every_draft_case_loads_and_every_registry_code_has_a_reproducer() {
    let cases = draft_cases();
    let mut codes = std::collections::BTreeSet::new();
    for path in &cases {
        let case = Case::load(path, "1.0").unwrap();
        if let Some(code) = case.expected.error_code() {
            codes.insert(code.to_owned());
        }
    }
    let registry = include_str!("../embedded/1.0/error-codes.txt");
    for row in registry.lines() {
        assert!(codes.contains(row.split_once(' ').unwrap().0), "{row}");
    }
    println!(
        "Draft: {} cases, {} reproduced codes",
        cases.len(),
        codes.len()
    );
}

#[test]
fn draft_inputs_reach_the_driver_without_changing_the_old_protocol() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path();
    fs::write(path.join("spec.iris"), "x: int\n").unwrap();
    fs::write(path.join("input.txt"), "1\n").unwrap();
    fs::write(path.join("lib.iris-library"), "library Test\nlet n = 1\n").unwrap();
    fs::write(
        path.join("case.toml"),
        "selector = { key_int = 7 }\nlibraries = [\"lib.iris-library\"]\n",
    )
    .unwrap();
    fs::write(
        path.join("expected.json"),
        data(json!({"record":[["x","int"]]}), json!({"x":1})).to_string(),
    )
    .unwrap();
    let case = Case::load(path, "1.0").unwrap();
    assert!(Case::load(path, "0.1").is_err());
    let script = path.join("args.py");
    fs::write(
        &script,
        "import json,sys\nprint(json.dumps(sys.argv[1:]))\n",
    )
    .unwrap();
    let driver = DriverCommand::parse(&format!(
        "python3 {}",
        shell_words::quote(&script.to_string_lossy())
    ))
    .unwrap();
    let output = driver.invoke(&case, "1.0", Duration::from_secs(5)).unwrap();
    let args: Vec<String> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(args[0], "read");
    assert!(
        args.windows(2)
            .any(|p| p == ["--selector", r#"{"key_int":7}"#])
    );
    assert!(
        args.windows(2)
            .any(|p| p[0] == "--library" && p[1].ends_with("lib.iris-library"))
    );
    fs::write(path.join("case.toml"), "operation = \"read_all\"\n").unwrap();
    fs::write(
        path.join("expected.json"),
        data(
            json!({"array":{"record":[["x","int"]]}}),
            json!([{ "x":1 }]),
        )
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        Case::load(path, "1.0").unwrap().operation,
        Operation::ReadAll
    );
}

#[test]
fn expected_spans_use_the_original_example_bytes() {
    fn matches_span(span: &Value, bytes: &[u8]) -> bool {
        let start = span["start"].as_u64().unwrap() as usize;
        let end = span["end"].as_u64().unwrap() as usize;
        if start > end || end > bytes.len() {
            return false;
        }
        let before = &bytes[..start];
        let line = before.iter().filter(|b| **b == b'\n').count() + 1;
        let column = start
            - before
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |p| p + 1)
            + 1;
        span["line"] == line && span["column"] == column
    }
    let cases = draft_cases();
    for path in cases {
        let case = Case::load(&path, "1.0").unwrap();
        let document = if path.join("error.json").exists() {
            path.join("error.json")
        } else {
            path.join("expected.json")
        };
        if !document.exists() {
            continue;
        }
        let value: Value = serde_json::from_slice(&fs::read(document).unwrap()).unwrap();
        let errors: Vec<&Value> = if value.get("code").is_some() {
            vec![&value]
        } else {
            value["catalog"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| &e["rejection"])
                .filter(|e| !e.is_null())
                .collect()
        };
        let sources: Vec<Vec<u8>> = std::iter::once(&case.spec)
            .chain(case.libraries.iter())
            .map(|p| fs::read(p).unwrap())
            .collect();
        let input = case.input.map(|p| fs::read(p).unwrap()).unwrap_or_default();
        for error in errors {
            let spec_span = &error["spec_span"];
            assert!(
                spec_span.is_null() || sources.iter().any(|source| matches_span(spec_span, source)),
                "{}: {spec_span}",
                path.display()
            );
            for span in std::iter::once(&error["input_span"]).chain(
                error["context"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| &c["input_span"]),
            ) {
                assert!(
                    span.is_null() || matches_span(span, &input),
                    "{}: {span}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn draft_registry_and_all_old_code_dispositions_match_the_documents() {
    let errors = fs::read_to_string(repository().join("spec/1.0/errors.md")).unwrap();
    let registered: Vec<String> = errors
        .split("## Mapping from 0.1")
        .next()
        .unwrap()
        .lines()
        .filter_map(|line| {
            line.strip_prefix("| `E-")
                .map(|line| format!("E-{}", line.split('`').next().unwrap()))
        })
        .collect();
    let embedded: Vec<_> = include_str!("../embedded/1.0/error-codes.txt")
        .lines()
        .map(|line| line.split_once(' ').unwrap().0)
        .collect();
    assert_eq!(registered, embedded);
    let mapping = errors
        .split("## Mapping from 0.1")
        .nth(1)
        .unwrap()
        .split("## Resource")
        .next()
        .unwrap();
    let mapped: std::collections::BTreeSet<_> = mapping
        .lines()
        .filter_map(|line| {
            line.strip_prefix("| `")
                .map(|line| line.split('`').next().unwrap())
        })
        .collect();
    let old: std::collections::BTreeSet<_> = include_str!("../embedded/0.1/error-codes.txt")
        .lines()
        .collect();
    assert_eq!(old.len(), 65);
    assert_eq!(mapped, old);
}

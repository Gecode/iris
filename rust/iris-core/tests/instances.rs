//! Whole files: selection, read-all and catalog over one instance loop.
use gecode_iris_core::{Data, Error, Failure, InstanceKey, Params, ReadOptions, Selector, Spec};
use serde_json::{Value, json};

const KEYED: &str = "n: int\ninstances n key name {\n  name: word\n  xs: [2] int\n  \
                     check xs[0] > 0 \"first is zero\"\n}\n";
const THREE: &[u8] = b"3\na 1 2\nb 0 5\nc 3 4\n";

fn select(spec: &Spec, input: &[u8], selector: &Selector) -> Result<Data, Failure> {
    spec.read_instance(
        input,
        "input",
        &Params::new(),
        selector,
        &ReadOptions::default(),
    )
}

fn data(result: Result<Data, Failure>) -> Value {
    let document: Value = serde_json::from_slice(&result.unwrap().to_json().unwrap()).unwrap();
    document["data"].clone()
}

fn error<T: std::fmt::Debug>(result: Result<T, Failure>) -> Error {
    match result {
        Err(Failure::Language(error)) => error,
        other => panic!("expected a language error, got {other:?}"),
    }
}

fn key(text: &str) -> Selector {
    Selector::Key(InstanceKey::String(text.into()))
}

#[test]
fn a_selector_reads_one_instance_with_the_shared_prefix() {
    let spec = Spec::parse(KEYED.as_bytes(), "spec").unwrap();
    assert_eq!(
        data(select(&spec, THREE, &Selector::Index(0))),
        json!({"n": 3, "name": "a", "xs": [1, 2]})
    );
    assert_eq!(
        data(select(&spec, THREE, &key("c"))),
        json!({"n": 3, "name": "c", "xs": [3, 4]})
    );
    let rejected = error(select(&spec, THREE, &Selector::Index(1)));
    assert_eq!(rejected.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(rejected.instance(), Some(1));
    for selector in [Selector::Index(3), key("d")] {
        let missing = error(select(&spec, THREE, &selector));
        assert_eq!(missing.code.as_str(), "E-CALL-SELECTION");
        assert_eq!(missing.instance(), None);
        assert!(missing.input_span().is_none());
    }
    let ambiguous = error(spec.read(THREE, "input", &Params::new()));
    assert_eq!(ambiguous.code.as_str(), "E-CALL-SELECTION");
    let typed = error(select(
        &spec,
        b"not even input",
        &Selector::Key(InstanceKey::Int(1)),
    ));
    assert_eq!(typed.code.as_str(), "E-CALL-SELECTOR");
    assert_eq!(
        spec.key_schema(),
        Some(&gecode_iris_core::record::Schema::String)
    );
}

#[test]
fn a_selected_instance_outlives_later_reads() {
    let spec = Spec::parse(KEYED.as_bytes(), "spec").unwrap();
    let first = select(&spec, THREE, &Selector::Index(0)).unwrap();
    let before = first.to_json().unwrap();
    select(&spec, b"1\nz 9 9\n", &Selector::Index(0)).unwrap();
    assert_eq!(first.to_json().unwrap(), before);
}

#[test]
fn a_duplicate_key_is_ambiguous_only_when_selected() {
    let spec = Spec::parse(KEYED.as_bytes(), "spec").unwrap();
    let input = b"2\na 1 2\na 3 4\n";
    assert_eq!(
        error(select(&spec, input, &key("a"))).code.as_str(),
        "E-CALL-SELECTION"
    );
    assert_eq!(
        data(select(&spec, input, &Selector::Index(1))),
        json!({"n": 2, "name": "a", "xs": [3, 4]})
    );
}

#[test]
fn read_all_and_catalog_report_the_first_rejection() {
    let spec = Spec::parse(KEYED.as_bytes(), "spec").unwrap();
    let rejection = error(spec.read_all(THREE, "input", &Params::new()));
    assert_eq!(rejection.instance(), Some(1));
    let catalog = spec.catalog(THREE, "input", &Params::new()).unwrap();
    let keys: Vec<_> = catalog.entries().iter().map(|e| e.key().cloned()).collect();
    assert_eq!(
        keys,
        ["a", "b", "c"].map(|k| Some(InstanceKey::String(k.into())))
    );
    let rejected: Vec<_> = catalog
        .entries()
        .iter()
        .map(|entry| entry.rejection().map(|r| (entry.index(), r.instance())))
        .collect();
    assert_eq!(rejected, [None, Some((1, Some(1))), None]);
    let document: Value = serde_json::from_slice(&catalog.to_json().unwrap()).unwrap();
    assert_eq!(
        document["catalog"][0],
        json!({"index": 0, "key": {"type": "string", "value": "a"}, "rejection": null})
    );
    assert_eq!(document["catalog"][1]["rejection"]["instance"], 1);
    let all = spec
        .read_all(b"2\na 1 2\nc 3 4\n", "input", &Params::new())
        .unwrap();
    assert_eq!(all.len(), 2);
    let document: Value = serde_json::from_slice(&all.to_json().unwrap()).unwrap();
    assert_eq!(
        document["data"][1],
        json!({"n": 2, "name": "c", "xs": [3, 4]})
    );
}

#[test]
fn a_fatal_error_after_a_rejection_takes_precedence() {
    let spec = Spec::parse(KEYED.as_bytes(), "spec").unwrap();
    let truncated = b"3\na 1 2\nb 0 5\nc 3\n";
    let fatal = error(spec.catalog(truncated, "input", &Params::new()));
    assert_eq!(fatal.code.as_str(), "E-INPUT-MISSING");
    assert_eq!(fatal.instance(), Some(2));
    let fatal = error(select(&spec, truncated, &Selector::Index(0)));
    assert_eq!(fatal.code.as_str(), "E-INPUT-MISSING");
    let trailing = error(select(&spec, b"1\na 1 2\nb 3 4\n", &Selector::Index(0)));
    assert_eq!(trailing.code.as_str(), "E-TRAILING-INPUT");
    assert_eq!(trailing.instance(), None);
}

#[test]
fn a_rejection_skips_later_checks_but_not_later_reads() {
    let spec = Spec::parse(
        b"instances {\n  xs: line [] int\n  check size(xs) > 0 \"empty\"\n  \
          check min(xs) >= 0 \"negative\"\n  tail: line int\n}\n",
        "spec",
    )
    .unwrap();
    let catalog = spec
        .catalog(b"\n1\n-1\n2\n", "input", &Params::new())
        .unwrap();
    let messages: Vec<_> = catalog
        .entries()
        .iter()
        .map(|entry| entry.rejection().map(Error::message))
        .collect();
    assert_eq!(messages, [Some("empty"), Some("negative")]);
    // The tail of a rejected instance is still read.
    let bad_tail = error(spec.catalog(b"\nx\n", "input", &Params::new()));
    assert_eq!(bad_tail.code.as_str(), "E-INPUT-TOKEN");
    assert_eq!(bad_tail.instance(), Some(0));
}

#[test]
fn a_key_may_be_absent_on_some_instances() {
    let spec = Spec::parse(
        b"instances key name {\n  sections until \"data\" { optional name: \"name\" word }\n  \
          v: int\n}\n",
        "spec",
    )
    .unwrap();
    let input = b"name a\ndata\n1\ndata\n2\n";
    let catalog = spec.catalog(input, "input", &Params::new()).unwrap();
    let keys: Vec<_> = catalog.entries().iter().map(|e| e.key().cloned()).collect();
    assert_eq!(keys, [Some(InstanceKey::String("a".into())), None]);
    assert_eq!(
        data(select(&spec, input, &key("a"))),
        json!({"name": "a", "v": 1})
    );
    assert_eq!(
        data(select(&spec, input, &Selector::Index(1))),
        json!({"v": 2})
    );
}

#[test]
fn an_uncounted_instance_that_reads_nothing_makes_no_progress() {
    let spec = Spec::parse(b"on: 0..1\ninstances { xs: [on] int }", "spec").unwrap();
    let stuck = error(spec.catalog(b"0 7", "input", &Params::new()));
    assert_eq!(stuck.code.as_str(), "E-NO-PROGRESS");
    assert_eq!(stuck.instance(), Some(0));
    assert_eq!(stuck.path(), Some(&[][..]));
    assert_eq!(
        stuck.spec_span().map(|span| u32::from(span.start())),
        Some(9)
    );
    assert_eq!(stuck.input_span().unwrap().bytes, 2..2);
}

#[test]
fn zero_instances_read_as_an_empty_array_with_their_schema() {
    let spec = Spec::parse(b"instances { x: int }", "spec").unwrap();
    let all = spec.read_all(b"", "input", &Params::new()).unwrap();
    assert!(all.is_empty());
    let document: Value = serde_json::from_slice(&all.to_json().unwrap()).unwrap();
    assert_eq!(
        document,
        json!({"iris": "1.0", "schema": {"array": {"record": [["x", "int"]]}}, "data": []})
    );
    assert!(
        spec.catalog(b"", "input", &Params::new())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        error(spec.read(b"", "input", &Params::new())).code.as_str(),
        "E-CALL-SELECTION"
    );
}

#[test]
fn a_file_without_instances_is_one_instance_at_index_zero() {
    let spec = Spec::parse(b"x: int", "spec").unwrap();
    assert_eq!(
        data(select(&spec, b"5", &Selector::Index(0))),
        json!({"x": 5})
    );
    assert_eq!(
        error(select(&spec, b"5", &Selector::Index(1)))
            .code
            .as_str(),
        "E-CALL-SELECTION"
    );
    assert_eq!(
        error(select(&spec, b"5", &key("a"))).code.as_str(),
        "E-CALL-SELECTOR"
    );
    assert_eq!(spec.key_schema(), None);
    let catalog = spec.catalog(b"5", "input", &Params::new()).unwrap();
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog.entries()[0].key(), None);
    assert_eq!(
        spec.read_all(b"5", "input", &Params::new()).unwrap().len(),
        1
    );
}

#[test]
fn characters_split_a_line_into_unicode_scalars() {
    let spec = Spec::parse(b"rows: [2] line chars", "spec").unwrap();
    assert_eq!(
        data(spec.read("\n\u{1F600}a\n".as_bytes(), "input", &Params::new())),
        json!({"rows": [[], ["\u{1F600}", "a"]]})
    );
    let spec = Spec::parse(b"x: line chars \"ab\" as indices from 1", "spec").unwrap();
    assert_eq!(
        data(spec.read(b"bab", "input", &Params::new())),
        json!({"x": [2, 1, 2]})
    );
    let symbol = error(spec.read("a\u{1F600}".as_bytes(), "input", &Params::new()));
    assert_eq!(symbol.code.as_str(), "E-INPUT-SYMBOL");
    assert_eq!(symbol.input_span().unwrap().bytes, 1..5);
    assert_eq!(
        symbol.path(),
        Some(
            &[
                gecode_iris_core::PathElement::Field("x".into()),
                gecode_iris_core::PathElement::Index(1)
            ][..]
        )
    );
}

#[test]
fn a_vocabulary_index_may_end_at_the_int_bound() {
    let spec = Spec::parse(
        b"x: one of \"a\" | \"b\" as indices from 9223372036854775806",
        "spec",
    )
    .unwrap();
    assert_eq!(
        data(spec.read(b"b", "input", &Params::new())),
        json!({"x": i64::MAX})
    );
}

#[test]
fn keys_display_as_iris_list_writes_them_and_convert_into_selectors() {
    assert_eq!(InstanceKey::Int(-7).to_string(), "-7");
    assert_eq!(InstanceKey::from("ta01").to_string(), "ta01");
    assert_eq!(InstanceKey::from(String::from("b")), key_of("b"));
    assert_eq!(Selector::key(3_i64), Selector::Key(InstanceKey::Int(3)));
    assert_eq!(Selector::key("b"), key("b"));
    // A key never selects by position: "1" is the key `"1"`, not index 1.
    assert_ne!(Selector::key("1"), Selector::Index(1));
    let spec = Spec::parse(KEYED.as_bytes(), "reader").unwrap();
    assert_eq!(
        data(select(&spec, THREE, &Selector::key("c")))["name"],
        json!("c")
    );
}

fn key_of(text: &str) -> InstanceKey {
    InstanceKey::String(text.into())
}

#[test]
fn a_selected_instance_reads_from_a_path() {
    let spec = Spec::parse(KEYED.as_bytes(), "reader").unwrap();
    let path = std::env::temp_dir().join(format!("iris-instances-{}.txt", std::process::id()));
    std::fs::write(&path, THREE).unwrap();
    let selected = spec.read_instance_path(
        &path,
        &Params::new(),
        &Selector::Index(2),
        &ReadOptions::default(),
    );
    let rejected = error(spec.read_instance_path(
        &path,
        &Params::new(),
        &Selector::key("b"),
        &ReadOptions::default(),
    ));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(data(selected)["name"], json!("c"));
    assert_eq!(rejected.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(
        rejected.input_location().unwrap().origin.as_deref(),
        Some(path.to_string_lossy().as_ref())
    );
    let missing = spec.read_instance_path(
        path.with_extension("missing"),
        &Params::new(),
        &Selector::Index(0),
        &ReadOptions::default(),
    );
    assert!(matches!(
        missing,
        Err(Failure::Host(gecode_iris_core::HostError::File { .. }))
    ));
}

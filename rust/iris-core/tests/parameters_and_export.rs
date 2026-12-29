//! Parameters, libraries, dzn export, facts and check context, at the
//! boundaries the conformance cases leave open.
use gecode_iris_core::{
    Data, Failure, HostError, Library, LibraryValue, Params, PathElement, ReadOptions, Spec,
};

fn spec(source: &str) -> Spec {
    Spec::parse(source.as_bytes(), "reader").unwrap()
}
fn params(pairs: &[(&str, &str)]) -> Params {
    let mut params = Params::new();
    for (name, value) in pairs {
        params.set(*name, *value);
    }
    params
}
fn failure(result: Result<Data, Failure>) -> gecode_iris_core::Error {
    match result {
        Err(Failure::Language(error)) => error,
        other => panic!("expected a language error, got {other:?}"),
    }
}
fn data(spec: &Spec, input: &str, pairs: &[(&str, &str)]) -> Data {
    spec.read(input.as_bytes(), "input", &params(pairs))
        .unwrap()
}
fn json(data: &Data) -> serde_json::Value {
    let document: serde_json::Value = serde_json::from_slice(&data.to_json().unwrap()).unwrap();
    document["data"].clone()
}

#[test]
fn a_supplied_parameter_is_one_token_of_its_reader() {
    let spec = spec("param n: 0..5 = 2\nxs: [n] int");
    assert_eq!(
        json(&data(&spec, "7 8", &[])),
        serde_json::json!({"xs": [7, 8]})
    );
    assert_eq!(
        json(&data(&spec, "7", &[("n", "1")])),
        serde_json::json!({"xs": [7]})
    );
    for (text, reason) in [
        ("6", "out of bounds"),
        ("1 2", "two tokens"),
        ("x", "not an int"),
    ] {
        let error = failure(spec.read(b"7", "input", &params(&[("n", text)])));
        assert_eq!(error.code.as_str(), "E-CALL-PARAMETER", "{reason}");
        assert_eq!(error.path(), None, "{reason}");
        assert!(error.spec_span().is_some(), "{reason}");
    }
    let error = failure(spec.read(b"7", "input", &params(&[("m", "1")])));
    assert_eq!(error.code.as_str(), "E-CALL-PARAMETER");
    assert_eq!(error.spec_span(), None);
}

#[test]
fn a_default_is_evaluated_only_when_its_parameter_is_missing() {
    let spec = spec("param d: int = 0\nparam n: int = 1 / d\nxs: [n] int");
    assert_eq!(
        json(&data(&spec, "4", &[("n", "1")])),
        serde_json::json!({"xs": [4]})
    );
    let error = failure(spec.read(b"4", "input", &Params::new()));
    assert_eq!(error.code.as_str(), "E-EVAL-DIVISION");
    assert_eq!(error.path(), Some(&[PathElement::Field("n".into())][..]));
    // A later default sees an earlier supplied parameter.
    let spec = self::spec("param n: int = 1\nparam m: int = n * 2\nxs: [m] int");
    assert_eq!(
        json(&data(&spec, "1 2 3 4", &[("n", "2")])),
        serde_json::json!({"xs": [1, 2, 3, 4]})
    );
    // Without it the default of m is 2.
    let short = failure(spec.read(b"1", "input", &Params::new()));
    assert_eq!(short.code.as_str(), "E-INPUT-MISSING");
    let spec = self::spec("param n: int\nxs: [n] int");
    assert_eq!(
        failure(spec.read(b"1", "input", &Params::new()))
            .code
            .as_str(),
        "E-CALL-PARAMETER"
    );
}

#[test]
fn parameter_defaults_charge_the_work_budget_before_input() {
    let spec = spec("param n: int = 1 + 2 + 3 + 4 + 5 + 6 + 7 + 8\nx: int");
    let limited = ReadOptions::default().max_work(4);
    // The input does not hold an int, but the stop comes first.
    assert!(matches!(
        spec.read_with_options(b"word", "input", &Params::new(), &limited),
        Err(Failure::Host(HostError::ResourceLimit))
    ));
}

/// The least work budget with which `spec` reads `input`.
fn least_work(spec: &Spec, input: &str) -> u64 {
    let reads = |max_work| {
        let options = ReadOptions::default().max_work(max_work);
        spec.read_with_options(input.as_bytes(), "input", &Params::new(), &options)
            .is_ok()
    };
    let (mut low, mut high) = (0, 1_000_000);
    while low < high {
        let middle = (low + high) / 2;
        if reads(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

#[test]
fn size_and_distinct_charge_a_string_by_its_length() {
    let word = "x".repeat(8000);
    let base = least_work(&spec("s: word\nt: word"), &format!("{word} y"));
    let size = least_work(
        &spec("s: word\nt: word\ncheck size(s) > 0 \"some\""),
        &format!("{word} y"),
    );
    let distinct = least_work(
        &spec("s: [2] word\ncheck distinct(s) \"distinct\""),
        &format!("{word} y"),
    );
    assert!(size >= base + 1000, "{base} {size}");
    assert!(distinct >= base + 1000, "{base} {distinct}");
}

#[test]
fn a_typed_library_bounds_a_read_and_its_constants_are_checked() {
    let shop = Library::new("Shop", [("max_jobs", LibraryValue::Int(2))]).unwrap();
    let spec = Spec::parse_with_libraries(b"n: 0..Shop.max_jobs", "reader", &[shop]).unwrap();
    assert_eq!(json(&data(&spec, "2", &[])), serde_json::json!({"n": 2}));
    assert_eq!(
        failure(spec.read(b"3", "input", &Params::new()))
            .code
            .as_str(),
        "E-INPUT-BOUNDS"
    );
    let duplicate = Library::new(
        "Shop",
        [("x", LibraryValue::Int(1)), ("x", LibraryValue::Int(2))],
    )
    .unwrap_err();
    assert_eq!(duplicate.code(), "E-LIBRARY-CONSTANT");
    let syntax = Library::parse(b"library Shop\nlet x = 1 + 1\n", "shop").unwrap_err();
    assert_eq!(syntax.code(), "E-LIBRARY-SYNTAX");
}

#[test]
fn record_dzn_follows_the_translation_and_fails_before_writing() {
    let spec =
        spec("n: int\nweights: [n] bigint\nratio: float\nrows: [2] { len: int, xs: [len] int }");
    let data = data(&spec, "2 1 123456789012345678901 -0.0 1 5 0", &[]);
    assert_eq!(
        data.to_dzn().unwrap(),
        "n = 2;\nweights = [\"1\", \"123456789012345678901\"];\nratio = -0.0;\n\
         rows_len = [1, 0];\nrows_xs_offsets = [0, 1, 1];\nrows_xs_values = [5];\n"
    );
    let spec = self::spec("items: [0] choice { \"a\" => a { xs: [0] int } }");
    let rejected = data_of(&spec, "");
    let mut out = Vec::new();
    let Err(Failure::Language(error)) = rejected.write_dzn(&mut out) else {
        panic!("an export error")
    };
    assert_eq!(error.code.as_str(), "E-EXPORT-SCHEMA");
    assert_eq!(error.spec_span(), None);
    assert!(out.is_empty());
}
/// The code and path of the export error of `source` read from `input`.
fn export_error(source: &str, input: &str) -> (String, Option<Vec<PathElement>>) {
    let error = data_of(&spec(source), input).to_dzn().unwrap_err();
    (
        error.code.as_str().to_owned(),
        error.path().map(<[PathElement]>::to_vec),
    )
}
fn fields(names: &[&str]) -> Option<Vec<PathElement>> {
    Some(
        names
            .iter()
            .map(|name| PathElement::Field((*name).into()))
            .collect(),
    )
}

#[test]
fn an_empty_record_and_a_nonscalar_top_level_record_are_outside_the_subset() {
    let schema = "E-EXPORT-SCHEMA".to_owned();
    assert_eq!(export_error("e: {}", ""), (schema.clone(), fields(&["e"])));
    assert_eq!(
        export_error("xs: [2] {}", ""),
        (schema.clone(), fields(&["xs"]))
    );
    assert_eq!(
        export_error("rows: [1] { a: [1] int, e: {} }", "5"),
        (schema.clone(), fields(&["rows", "e"]))
    );
    // Only a record of scalars has a native form at the top level.
    assert_eq!(
        export_error("h: { n: int, xs: [n] int }", "1 5"),
        (schema, fields(&["h"]))
    );
    assert_eq!(
        data_of(&spec("h: { a: int, b: word }"), "1 x")
            .to_dzn()
            .unwrap(),
        "h = (a: 1, b: \"x\");\n"
    );
}

#[test]
fn a_string_that_holds_nul_fails_at_its_path_before_any_text() {
    let value = "E-EXPORT-VALUE".to_owned();
    let index = |name: &str, index| {
        Some(vec![
            PathElement::Field(name.into()),
            PathElement::Index(index),
        ])
    };
    assert_eq!(
        export_error("n: int\nws: [2] word\nx: word", "1 a b\0 \0"),
        (value.clone(), index("ws", 1))
    );
    // Columns are written after one another, but values fail in result order.
    let mut path = index("rows", 0).unwrap();
    path.push(PathElement::Field("b".into()));
    assert_eq!(
        export_error("rows: [2] { a: word, b: word }", "a b\0 c\0 d"),
        (value.clone(), Some(path))
    );
    let mut path = index("cs", 1).unwrap();
    path.push(PathElement::Field("w".into()));
    assert_eq!(
        export_error(
            "cs: [2] choice { \"s\" => some { w: word }, \"n\" => none {} }",
            "n s \0"
        ),
        (value, Some(path))
    );
    // A name error comes first, wherever it stands.
    assert_eq!(
        export_error("x: word\nvar: int", "\0 1"),
        ("E-EXPORT-NAME".to_owned(), fields(&["var"]))
    );
    let data = data_of(&spec("a: int\nx: word"), "1 \0");
    let mut out = Vec::new();
    assert!(data.write_dzn(&mut out).is_err());
    assert!(out.is_empty());
}

#[test]
fn an_exponent_float_keeps_a_fractional_digit() {
    let data = data_of(&spec("x: float\nys: [2] float"), "1e300 1e17 -1e-5");
    assert_eq!(
        data.to_dzn().unwrap(),
        "x = 1.0e+300;\nys = [1.0e+17, -1.0e-05];\n"
    );
}

#[test]
fn rendering_continues_the_read_budget_and_obeys_cancellation() {
    let spec = spec("n: int\nxs: [n] { a: int, b: int }");
    let mut input = String::from("2000");
    for value in 0..2000 {
        input.push_str(&format!(" {value} {value}"));
    }
    let read = |max_work| {
        let options = ReadOptions::default().max_work(max_work);
        let data = spec.read_with_options(input.as_bytes(), "input", &Params::new(), &options);
        (data, options)
    };
    // The smallest budget that reads the input leaves nothing to render.
    let low = least_work(&spec, &input);
    let (data, options) = read(low);
    let data = data.unwrap();
    assert!(matches!(
        data.to_dzn_with_options(&options),
        Err(Failure::Host(HostError::ResourceLimit))
    ));
    // Rendering 2000 records charges at most a few units per value.
    let (data, options) = read(low + 3 * 4000 + 2000);
    assert_eq!(
        data.unwrap().to_dzn_with_options(&options).unwrap(),
        data_of(&spec, &input).to_dzn().unwrap()
    );
    let token = gecode_iris_core::CancellationToken::default();
    let options = ReadOptions::default().cancellation(token.clone());
    let data = spec
        .read_with_options(input.as_bytes(), "input", &Params::new(), &options)
        .unwrap();
    token.cancel();
    assert!(matches!(
        data.to_dzn_with_options(&options),
        Err(Failure::Host(HostError::Cancelled))
    ));
}

#[test]
fn a_wide_choice_renders_in_time_linear_in_its_output() {
    let arm: Vec<String> = (0..2000).map(|index| format!("f{index}: int")).collect();
    let source = format!(
        "n: int\nitems: [n] choice {{ \"a\" => a {{ {} }} }}",
        arm.join(", ")
    );
    let mut input = String::from("200");
    for _ in 0..200 {
        input.push_str(" a");
        input.push_str(&" 1".repeat(2000));
    }
    let data = data_of(&spec(&source), &input);
    let start = std::time::Instant::now();
    let dzn = data.to_dzn().unwrap();
    assert!(dzn.starts_with("n = 200;\nitems = [(tag: \"a\", f0: 1, f1: 1"));
    // Planning the fields per element, and finding each by name, took
    // minutes at this size; rendering takes about a second.
    assert!(start.elapsed() < std::time::Duration::from_secs(60));
}
fn data_of(spec: &Spec, input: &str) -> Data {
    data(spec, input, &[])
}

#[test]
fn a_failed_check_names_the_inputs_of_dynamic_subscripts_as_context() {
    let spec = spec("k: int\nj: int\nm: [2] [2] int\ncheck m[k][j] > 0 \"positive\"");
    let error = failure(spec.read(b"1 0\n5 6\n0 7", "input", &Params::new()));
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    let context: Vec<_> = error
        .context_witnesses()
        .iter()
        .map(|witness| witness.path.clone())
        .collect();
    assert_eq!(
        context,
        [
            vec![PathElement::Field("k".into())],
            vec![PathElement::Field("j".into())]
        ]
    );
    // Binder elements come first, and a repeated path appears once.
    let spec = self::spec("ks: [2] int\nxs: [3] int\ncheck all(k in ks: xs[k] > 0) \"positive\"");
    let error = failure(spec.read(b"0 2\n5 0 0", "input", &Params::new()));
    let context: Vec<_> = error
        .context_witnesses()
        .iter()
        .map(|witness| witness.path.clone())
        .collect();
    assert_eq!(
        context,
        [vec![PathElement::Field("ks".into()), PathElement::Index(1)]]
    );
}

#[test]
fn an_evaluation_failure_in_a_check_stops_the_read() {
    let spec = spec("k: int\nxs: [2] int\ncheck xs[k] > 0 \"positive\"");
    let error = failure(spec.read(b"5 1 2", "input", &Params::new()));
    assert_eq!(error.code.as_str(), "E-EVAL-INDEX");
}

#[test]
fn only_an_unfiltered_all_makes_an_element_field_required() {
    let schema = |check: &str| {
        let spec = spec(&format!(
            "stations: [2] {{ sections until \"END\" {{ optional elevation: \"E\" int }} }}\n{check}"
        ));
        let document: serde_json::Value =
            serde_json::from_slice(&data_of(&spec, "E 1\nEND\nE 2\nEND").to_json().unwrap())
                .unwrap();
        document["schema"]["record"][0][1]["array"]["record"][0][1].clone()
    };
    assert_eq!(
        schema("check all(s in stations: present(s.elevation)) \"missing\""),
        "int"
    );
    for check in [
        "check present(stations[0].elevation) \"missing\"",
        "check all(s in stations where s.elevation > 0: present(s.elevation)) \"missing\"",
    ] {
        assert_eq!(
            schema(check),
            serde_json::json!({"optional": "int"}),
            "{check}"
        );
    }
}

#[test]
fn a_failing_destination_of_dzn_is_a_host_error() {
    struct Full;
    impl std::io::Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::StorageFull.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let data = data(&spec("n: int"), "7", &[]);
    let Err(Failure::Host(HostError::Io(error))) = data.write_dzn(&mut Full) else {
        panic!("expected an I/O failure");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::StorageFull);
}

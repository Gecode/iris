use gecode_iris_core::{CancellationToken, Failure, HostError, Params, ReadOptions, Spec};
use std::ops::Range;
#[test]
fn limits_and_cancellation_are_host_stops_and_counts_do_not_reserve_storage() {
    let spec = Spec::parse(b"n: int\nrows: [n] int", "reader").unwrap();
    let huge = spec.read(b"9223372036854775807", "input", &Params::new());
    assert!(matches!(huge, Err(Failure::Language(_))));
    let token = CancellationToken::default();
    token.cancel();
    let options = ReadOptions {
        max_work: None,
        cancellation: Some(token),
    };
    assert!(matches!(
        spec.read_with_options(b"1 7", "input", &Params::new(), &options),
        Err(Failure::Host(HostError::Cancelled))
    ));
    let options = ReadOptions {
        max_work: Some(1),
        cancellation: None,
    };
    assert!(matches!(
        spec.read_with_options(b"1 7", "input", &Params::new(), &options),
        Err(Failure::Host(HostError::ResourceLimit))
    ));
    assert!(spec.read(b"1 7", "input", &Params::new()).is_ok());
}
#[test]
fn bounded_rows_do_not_borrow_tokens_from_the_next_row() {
    let spec = Spec::parse(b"rows: [2] line { x: int\ny: int }", "reader").unwrap();
    let Failure::Language(error) = spec.read(b"1\n2 3\n", "input", &Params::new()).unwrap_err()
    else {
        panic!()
    };
    assert_eq!(error.code.as_str(), "E-INPUT-MISSING");
    assert_eq!(error.input_span().unwrap().bytes, 1..1);
    let extra = spec
        .read(b"1 2 3\n4 5\n", "input", &Params::new())
        .unwrap_err();
    let Failure::Language(error) = extra else {
        panic!()
    };
    assert_eq!(error.code.as_str(), "E-INPUT-LINE-EXTRA");
}

#[test]
fn integer_overflow_requires_a_complete_integer_token() {
    let spec = Spec::parse(b"x: 0..", "reader").unwrap();
    for (input, code) in [
        ("9223372036854775808", "E-INPUT-OVERFLOW"),
        ("-9223372036854775809", "E-INPUT-OVERFLOW"),
        ("92233720368547758080x", "E-INPUT-TOKEN"),
        ("-9223372036854775808", "E-INPUT-BOUNDS"),
    ] {
        let Err(Failure::Language(error)) = spec.read(input.as_bytes(), "input", &Params::new())
        else {
            panic!("expected {code} for {input}");
        };
        assert_eq!(error.code.as_str(), code);
        assert_eq!(error.input_span().unwrap().bytes, 0..input.len());
    }
}

#[test]
fn a_repeated_token_after_empty_rows_keeps_its_record_path() {
    let spec = Spec::parse(
        include_bytes!(
            "../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris"
        ),
        "reader",
    )
    .unwrap();
    let Failure::Language(error) = spec
        .read(b"3\n0\n0\n2 0 7 0 9\n", "input", &Params::new())
        .unwrap_err()
    else {
        panic!()
    };
    let document: serde_json::Value = serde_json::from_slice(&error.to_json().unwrap()).unwrap();
    assert_eq!(document["code"], "E-CHECK-FAILED");
    assert_eq!(
        document["path"],
        serde_json::json!(["jobs", 2, "steps", 1, "machine"])
    );
    assert_eq!(error.input_span().unwrap().bytes, 12..13);
    use gecode_iris_core::PathElement::{Field, Index};
    assert_eq!(
        error.path().unwrap(),
        [
            Field("jobs".into()),
            Index(2),
            Field("steps".into()),
            Index(1),
            Field("machine".into())
        ]
    );
}

#[test]
fn field_iteration_preserves_declaration_order_and_the_selected_row() {
    let spec = Spec::parse(b"rows: [2] { z: int, _: int, a: int }", "reader").unwrap();
    let data = spec.read(b"1 0 2 3 0 4", "input", &Params::new()).unwrap();
    let rows = data.record().unwrap().root().field("rows").unwrap();
    let second = rows.index(1).unwrap();
    let fields = second
        .fields()
        .unwrap()
        .map(|(field, value)| (field.name.as_str(), value.as_int().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(fields, [("z", 3), ("a", 4)]);
    assert!(data.flat_entries().is_none());
}

#[test]
fn an_empty_array_does_not_hide_an_unknown_projection_field() {
    let spec = Spec::parse(b"rows: [0] { duration: int }", "reader").unwrap();
    let data = spec.read(b"", "input", &Params::new()).unwrap();
    let rows = data.record().unwrap().root().field("rows").unwrap();
    assert_eq!(rows.project(&["duration"]).unwrap().len().unwrap(), 0);
    assert!(matches!(
        rows.project(&["missing"]),
        Err(gecode_iris_core::AccessError::UnknownEntry(_))
    ));
}

#[test]
fn checking_a_boolean_field_preserves_the_selected_input() {
    let spec = Spec::parse(
        b"rows: [2] { _: int, x: int, ok = x > 0 }\ncheck rows[0].ok \"first\"\nsecond = rows[1].ok\ncheck !second \"second\"",
        "reader",
    ).unwrap();
    for (input, start) in [("7 0 8 0", 2), ("7 1 8 1", 6)] {
        let Failure::Language(error) = spec
            .read(input.as_bytes(), "input", &Params::new())
            .unwrap_err()
        else {
            panic!()
        };
        assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
        assert_eq!(error.input_span().unwrap().bytes, start..start + 1);
    }
    spec.read(b"7 1 8 0", "input", &Params::new()).unwrap();
}

#[test]
fn a_check_in_a_discarded_record_keeps_the_witness_path() {
    use gecode_iris_core::PathElement::{Field, Index};

    let spec = Spec::parse(
        b"rows: [2] line { _: { xs: [2] int, check distinct(xs) \"duplicate\" } }",
        "reader",
    )
    .unwrap();
    let Err(Failure::Language(error)) = spec.read(b"1 2\n3 3\n", "input", &Params::new()) else {
        panic!("expected duplicate");
    };
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(error.input_span().unwrap().bytes, 6..7);
    assert_eq!(
        error.path().unwrap(),
        [Field("rows".into()), Index(1), Field("xs".into()), Index(1)]
    );
}

fn language_error(spec: &Spec, input: &[u8]) -> gecode_iris_core::Error {
    match spec.read(input, "input", &Params::new()) {
        Err(Failure::Language(error)) => error,
        other => panic!("expected a language error, got {other:?}"),
    }
}

#[test]
fn a_capture_failure_points_at_the_captured_token() {
    let spec = Spec::parse(b"line \"n : {n:0..} m\"", "reader").unwrap();
    let error = language_error(&spec, b"n : x m\n");
    assert_eq!(error.code.as_str(), "E-INPUT-TOKEN");
    assert_eq!(error.input_span().unwrap().bytes, 4..5);
    let error = language_error(&spec, b"n : 7 k\n");
    assert_eq!(error.code.as_str(), "E-INPUT-LITERAL");
    // The blanks beside a colon are optional.
    let data = spec.read(b"n:7 m\n", "input", &Params::new()).unwrap();
    assert_eq!(
        data.record().unwrap().to_json(),
        serde_json::json!({"n": 7})
    );
}

#[test]
fn comment_lines_and_separators_fall_between_wrapped_tokens() {
    let spec = Spec::parse(b"comment \"c\"\nseparators \",\"\nxs: [4] int", "reader").unwrap();
    let data = spec
        .read(
            b"1,,2\nc 9 9\n  c indented\n3 ,4,\n",
            "input",
            &Params::new(),
        )
        .unwrap();
    assert_eq!(
        data.record().unwrap().to_json(),
        serde_json::json!({"xs": [1, 2, 3, 4]})
    );
    let error = language_error(&spec, b"1 2 3\nc 4\n");
    assert_eq!(error.code.as_str(), "E-INPUT-MISSING");
    assert_eq!(error.message(), "expected an integer");
}

#[test]
fn an_open_repetition_charges_the_work_budget_per_element() {
    let spec = Spec::parse(b"xs: [] int", "reader").unwrap();
    let input = "1 ".repeat(10_000);
    let limited = ReadOptions {
        max_work: Some(1_000),
        cancellation: None,
    };
    assert!(matches!(
        spec.read_with_options(input.as_bytes(), "input", &Params::new(), &limited),
        Err(Failure::Host(HostError::ResourceLimit))
    ));
    let data = spec
        .read(input.as_bytes(), "input", &Params::new())
        .unwrap();
    let xs = data.record().unwrap().root().field("xs").unwrap();
    assert_eq!(xs.len().unwrap(), 10_000);
}

#[test]
fn a_huge_discarded_count_reserves_no_storage() {
    for source in [
        &b"_: [9223372036854775807] int"[..],
        b"n: int\n_: [n] { x: int }",
    ] {
        let spec = Spec::parse(source, "reader").unwrap();
        let error = language_error(&spec, b"9223372036854775807 1 2\n");
        assert_eq!(error.code.as_str(), "E-INPUT-MISSING");
    }
}

#[test]
fn a_negative_matrix_dimension_fails_at_its_expression() {
    use gecode_iris_core::PathElement::Field;

    let spec = Spec::parse(b"n: int\nx: matrix[2, n] int", "reader").unwrap();
    let error = language_error(&spec, b"-1");
    assert_eq!(error.code.as_str(), "E-EVAL-COUNT");
    assert_eq!(error.spec_span().map(Range::<usize>::from), Some(20..21));
    assert!(error.input_span().is_none());
    assert_eq!(error.path().unwrap(), [Field("x".into())]);
}

#[test]
fn a_huge_matrix_of_empty_rows_is_charged_per_row() {
    let spec = Spec::parse(b"x: matrix[9223372036854775807, 0] int", "reader").unwrap();
    let limited = ReadOptions {
        max_work: Some(1_000),
        cancellation: None,
    };
    assert!(matches!(
        spec.read_with_options(b"", "input", &Params::new(), &limited),
        Err(Failure::Host(HostError::ResourceLimit))
    ));
}

#[test]
fn a_check_location_is_evaluated_only_when_the_check_fails() {
    let spec = Spec::parse(
        b"xs: [2] int\ncheck xs[0] < xs[1] at xs[5] \"order\"",
        "reader",
    )
    .unwrap();
    spec.read(b"1 2", "input", &Params::new()).unwrap();
    let error = language_error(&spec, b"2 1");
    assert_eq!(error.code.as_str(), "E-EVAL-INDEX");
}

#[test]
fn a_wrapped_matrix_starts_after_the_line_before_it() {
    use gecode_iris_core::PathElement::{Field, Index};

    let spec = Spec::parse(b"n: int\nx: matrix[1, 2] int wrapped", "reader").unwrap();
    let data = spec.read(b"2\n\n1\n2\n", "input", &Params::new()).unwrap();
    let x = data.record().unwrap().root().field("x").unwrap();
    assert_eq!(x.as_int_matrix().unwrap().cells(), [1, 2]);
    let error = language_error(&spec, b"2 1\n2\n");
    assert_eq!(error.code.as_str(), "E-INPUT-LINE-EXTRA");
    assert_eq!(error.spec_span().map(Range::<usize>::from), Some(27..34));
    assert_eq!(error.input_span().unwrap().bytes, 2..3);
    assert_eq!(error.path().unwrap(), [Field("x".into()), Index(0)]);
}

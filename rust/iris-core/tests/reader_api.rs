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
fn bigint_arithmetic_charges_the_work_budget_by_its_digits() {
    // Each of the 100 additions handles 8,000 digits, about 1,000 units.
    let spec = Spec::parse(
        b"big: bigint\nxs: [100] bigint\nt = sum(x in xs: x + big)",
        "reader",
    )
    .unwrap();
    let input = format!("{} {}", "9".repeat(8_000), "1 ".repeat(100));
    let read = |max_work| {
        let options = ReadOptions {
            max_work: Some(max_work),
            cancellation: None,
        };
        spec.read_with_options(input.as_bytes(), "input", &Params::new(), &options)
    };
    assert!(matches!(
        read(50_000),
        Err(Failure::Host(HostError::ResourceLimit))
    ));
    assert!(read(1_000_000).is_ok());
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

/// The code, spec text, input bytes and path of the failure of reading
/// `input` with `spec`.
fn section_failure(spec: &str, input: &str) -> (String, String, Option<Range<usize>>, String) {
    let parsed = Spec::parse(spec.as_bytes(), "reader").unwrap();
    let Err(Failure::Language(error)) = parsed.read(input.as_bytes(), "input", &Params::new())
    else {
        panic!("{spec} reads {input:?}");
    };
    let at = error.spec_span().map_or(String::new(), |span| {
        spec[usize::from(span.start())..usize::from(span.end())].to_owned()
    });
    let path = serde_json::to_string(&error.path()).unwrap();
    let bytes = error.input_span().map(|span| span.bytes.clone());
    (error.code.as_str().to_owned(), at, bytes, path)
}

fn section_data(spec: &str, input: &str) -> serde_json::Value {
    let parsed = Spec::parse(spec.as_bytes(), "reader").unwrap();
    let data = parsed
        .read(input.as_bytes(), "input", &Params::new())
        .unwrap();
    data.record().unwrap().to_json()
}

#[test]
fn section_headers_match_labels_with_padding_up_to_a_token_boundary() {
    let spec = "sections until eof skip other { n: \"Count:\" int, many xs: \"x y\" int }";
    let data = section_data(spec, "Counts: 9\nCount :4\nx\ty 1\nxy 2\nx y 3\n");
    assert_eq!(data, serde_json::json!({"n": 4, "xs": [1, 3]}));
    // Without `skip other` an unknown line fails at its first token.
    let spec = "sections until \"END\" { n: \"n\" int }";
    assert_eq!(
        section_failure(spec, "n 1\nnn 2\nEND\n"),
        (
            "E-STRUCTURE-UNKNOWN".into(),
            "sections".into(),
            Some(4..6),
            "[]".into()
        )
    );
    // A missing terminator takes precedence over a missing arm.
    assert_eq!(
        section_failure(spec, ""),
        (
            "E-STRUCTURE-TERMINATOR".into(),
            "until".into(),
            Some(0..0),
            "[]".into()
        )
    );
    // A terminator line must match its whole pattern.
    assert_eq!(section_failure(spec, "n 1\nEND now\n").0, "E-INPUT-LITERAL");
}

#[test]
fn a_terminator_commits_on_a_leading_integer_and_binds_its_captures() {
    let spec = "sections until \"{k:1..n} done\" skip other { n: \"n\" int }\nm = k + n";
    assert_eq!(
        section_data(spec, "n 3\nnote\n2 done\n"),
        serde_json::json!({"n": 3, "k": 2, "m": 5})
    );
    // A bad capture fails even with `skip other`.
    assert_eq!(
        section_failure(spec, "n 3\n-4 done\n"),
        (
            "E-INPUT-BOUNDS".into(),
            "1..n".into(),
            Some(4..6),
            "[\"k\"]".into()
        )
    );
}

#[test]
fn a_default_settles_at_its_first_dependent_header() {
    let spec = "sections until eof { n: \"n\" int default 2, xs: after \"xs\" [n] int }";
    assert_eq!(
        section_data(spec, "xs\n4 5\n"),
        serde_json::json!({"n": 2, "xs": [4, 5]})
    );
    assert_eq!(
        section_failure(spec, "xs\n4 5\nn 2\n"),
        (
            "E-STRUCTURE-REPEATED".into(),
            "\"n\"".into(),
            Some(7..8),
            "[\"n\"]".into()
        )
    );
    // A default is checked against its reader's bounds when it settles.
    let spec = "sections until eof { n: \"n\" 1..3 default 7 }";
    assert_eq!(
        section_failure(spec, ""),
        ("E-INPUT-BOUNDS".into(), "7".into(), None, "[\"n\"]".into())
    );
}

#[test]
fn sparse_keys_fill_slots_in_key_order() {
    let spec = "sections until eof { w: \"w\" keyed 2..4 of { a: int, b: word } }";
    assert_eq!(
        section_data(spec, "w 4 1 x\nw 2 3 y\n"),
        serde_json::json!({"w": [{"a": 3, "b": "y"}, null, {"a": 1, "b": "x"}]})
    );
    // A reversed range has no keys, and an unseen arm still yields its array.
    let spec = "sections until eof { w: \"w\" keyed 3..1 of int default 1, many v: \"v\" int }";
    assert_eq!(
        section_data(spec, "v 1\n"),
        serde_json::json!({"w": [], "v": [1]})
    );
    assert_eq!(
        section_failure(spec, "w 2 5\n"),
        (
            "E-STRUCTURE-KEY".into(),
            "keyed".into(),
            Some(2..3),
            "[\"w\"]".into()
        )
    );
    // A payload failure has the path of its slot.
    let spec = "sections until eof { w: \"w\" keyed 1..3 of { a: int } }";
    assert_eq!(
        section_failure(spec, "w 3 x\n"),
        (
            "E-INPUT-TOKEN".into(),
            "int".into(),
            Some(4..5),
            "[\"w\",2,\"a\"]".into()
        )
    );
}

#[test]
fn decimals_drop_only_trailing_zeros_and_take_no_exponent() {
    assert_eq!(
        section_data("x: decimal places 0\ny: decimal places 2", "7.000 -0.5"),
        serde_json::json!({"x": 7, "y": -50})
    );
    assert_eq!(
        section_data("x: decimal places 18", "9.223372036854775807"),
        serde_json::json!({"x": i64::MAX})
    );
    for (spec, input, code) in [
        ("x: decimal places 0", "7.5", "E-INPUT-OVERFLOW"),
        (
            "x: decimal places 18",
            "9.223372036854775808",
            "E-INPUT-OVERFLOW",
        ),
        ("x: decimal places 1", "3.6e1", "E-INPUT-TOKEN"),
        ("x: decimal places 1", "3.", "E-INPUT-TOKEN"),
        ("x: decimal places 1 >= 0", "-0.1", "E-INPUT-BOUNDS"),
    ] {
        let (found, _, bytes, _) = section_failure(spec, input);
        assert_eq!(
            (found.as_str(), bytes),
            (code, Some(0..input.len())),
            "{input}"
        );
    }
}

#[test]
fn rounding_converts_halves_away_from_zero_within_the_int_range() {
    let spec = "x: float\nnear = round(x)\ndown = floor(x)\nup = ceil(x)";
    for (input, near, down, up) in [
        ("0.5", 1, 0, 1),
        ("-0.5", -1, -1, 0),
        ("-1.5", -2, -2, -1),
        ("-9223372036854775808", i64::MIN, i64::MIN, i64::MIN),
    ] {
        assert_eq!(
            section_data(spec, input),
            serde_json::json!({"x": input.parse::<f64>().unwrap(), "near": near, "down": down, "up": up}),
            "{input}"
        );
    }
    let (code, at, _, _) = section_failure(spec, "9223372036854775808");
    assert_eq!((code.as_str(), at.as_str()), ("E-EVAL-OVERFLOW", "round"));
}

#[test]
fn float_operations_keep_negative_zero_and_fail_on_nonfinite_steps() {
    let parsed = Spec::parse(b"x: float\ny = x * 1.0", "reader").unwrap();
    let data = parsed.read(b"-0.0", "input", &Params::new()).unwrap();
    let root = data.record().unwrap().root();
    assert!(
        root.field("y")
            .unwrap()
            .as_float()
            .unwrap()
            .is_sign_negative()
    );
    for (spec, input, code) in [
        // The sum overflows before the subtraction could bring it back.
        (
            "xs: [3] float\nt = sum(xs)",
            "1e308 1e308 -1e308",
            "E-EVAL-NONFINITE",
        ),
        ("x: float\ny = 1.0 / x", "-0.0", "E-EVAL-DIVISION"),
        ("x: float", "1e309", "E-INPUT-OVERFLOW"),
    ] {
        assert_eq!(section_failure(spec, input).0, code, "{spec}");
    }
}

#[test]
fn packed_layouts_mirror_their_triangle_in_traversal_order() {
    let layouts =
        "type P = layouts { \"LC\" => lower by columns, \"UR\" => upper diagonal by rows }";
    let spec = format!("{layouts}\np: P\nm: matrix[3, 3] int layout p");
    assert_eq!(
        section_data(&spec, "LC 1 2 3"),
        serde_json::json!({"p": "LC", "m": [[0, 1, 2], [1, 0, 3], [2, 3, 0]]})
    );
    assert_eq!(
        section_data(&spec, "UR 1 2 3 4 5 6"),
        serde_json::json!({"p": "UR", "m": [[1, 2, 3], [2, 4, 5], [3, 5, 6]]})
    );
    // An unknown word fails at the table, as for a vocabulary.
    let (code, at, bytes, _) = section_failure(&spec, "XX");
    assert_eq!((code.as_str(), bytes), ("E-INPUT-SYMBOL", Some(0..2)));
    assert!(at.starts_with("layouts {"), "{at}");
}

#[test]
fn float_matrices_keep_signed_zeros_and_fill_an_omitted_diagonal_with_positive_zero() {
    let free = Spec::parse(b"m: matrix[2, 2] float", "reader").unwrap();
    let data = free
        .read(b"1.5 -0.0\n2 3e1", "input", &Params::new())
        .unwrap();
    let record = data.record().unwrap();
    let m = record.root().field("m").unwrap().as_float_matrix().unwrap();
    assert_eq!(m.shape(), (2, 2));
    assert!(m.cells()[1].is_sign_negative());
    // serde_json writes the members of each object in key order.
    assert_eq!(
        String::from_utf8(data.to_json().unwrap()).unwrap(),
        concat!(
            r#"{"data":{"m":{"rows":[[1.5,-0.0],[2.0,30.0]],"shape":[2,2]}},"#,
            r#""iris":"1.0","schema":{"record":[["m",{"matrix":"float"}]]}}"#,
            "\n"
        )
    );
    let (code, _, bytes, path) = section_failure("m: matrix[2, 2] float", "1 2\n3 x");
    assert_eq!(
        (code.as_str(), bytes, path.as_str()),
        ("E-INPUT-TOKEN", Some(6..7), r#"["m",1,1]"#)
    );

    // The fill ignores the bounds that every read cell must keep.
    let packed =
        "type P = layouts { \"LC\" => lower by columns }\np: P\nm: matrix[3, 3] 1.0.. layout p";
    let parsed = Spec::parse(packed.as_bytes(), "reader").unwrap();
    let data = parsed.read(b"LC 1.5 2 3", "input", &Params::new()).unwrap();
    let record = data.record().unwrap();
    let m = record.root().field("m").unwrap().as_float_matrix().unwrap();
    assert_eq!(
        m.rows().collect::<Vec<_>>(),
        [[0.0, 1.5, 2.0], [1.5, 0.0, 3.0], [2.0, 3.0, 0.0]]
    );
    assert!((0..3).all(|i| m.row(i).unwrap()[i].is_sign_positive()));
    // The third cell of the column traversal is (2, 1).
    let (code, at, bytes, path) = section_failure(packed, "LC 1.5 2 0.5");
    assert_eq!(
        (code.as_str(), at.as_str(), bytes, path.as_str()),
        ("E-INPUT-BOUNDS", "1.0..", Some(9..12), r#"["m",2,1]"#)
    );
}

#[test]
fn dense_keys_cover_exactly_their_base_and_count() {
    let spec = "rows: keyed 2 by id from 5 line { id: int, v: int }";
    assert_eq!(
        section_data(spec, "6 1\n5 2\n"),
        serde_json::json!({"rows": [{"id": 5, "v": 2}, {"id": 6, "v": 1}]})
    );
    for (input, key) in [("4 1\n5 2\n", 0..1), ("5 1\n7 2\n", 4..5)] {
        assert_eq!(
            section_failure(spec, input),
            (
                "E-STRUCTURE-KEY".into(),
                "keyed".into(),
                Some(key),
                "[\"rows\"]".into()
            )
        );
    }
}

/// The header choice of the Taillard reader, without its instances.
const TAILLARD_SHOP: &str = r#"type Count = 1..
shop: choice {
  line "number of jobs, number of machines, initial seed, upper bound and lower bound :" => flow {
    line "{jobs:Count} {machines:Count} {seed:int} {upper:int} {lower:int}"
    line "processing times :"
    duration_by_machine: matrix[machines, jobs] 0.. strict
  }
  line "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound" => job {
    line "{jobs:Count} {machines:Count} {seed:int} {machine_seed:int} {upper:int} {lower:int}"
    line "Times"
    duration_by_job: matrix[jobs, machines] 0.. strict
    line "Machines"
    order: matrix[jobs, machines] 1..machines subtract 1 strict
  }
}
check shop.lower <= shop.upper "bounds reversed"
"#;

#[test]
fn a_taillard_header_choice_selects_its_arm_and_matrix_axes() {
    use gecode_iris_core::{AccessError, PathElement::Field};
    let spec = Spec::parse(TAILLARD_SHOP.as_bytes(), "taillard").unwrap();
    let flow = "number of jobs, number of machines, initial seed, upper bound and lower bound :\n\
                3 2 873654221 10 9\nprocessing times :\n1 2 3\n4 5 6\n";
    let data = spec.read(flow.as_bytes(), "flow", &Params::new()).unwrap();
    let shop = data.record().unwrap().root().field("shop").unwrap();
    assert_eq!(shop.arm().unwrap().tag, "flow");
    assert_eq!(shop.field("jobs").unwrap().as_int(), Ok(3));
    let durations = shop
        .field("duration_by_machine")
        .unwrap()
        .as_int_matrix()
        .unwrap();
    assert_eq!(durations.shape(), (2, 3));
    assert_eq!(durations.row(1), Some(&[4, 5, 6][..]));
    assert_eq!(
        shop.field("duration_by_job").unwrap_err(),
        AccessError::UnselectedArm("duration_by_job".into())
    );
    assert_eq!(
        shop.field("missing").unwrap_err(),
        AccessError::UnknownEntry("missing".into())
    );

    let job = "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound\n\
               2 3 1 2 10 9\nTimes\n1 2 3\n4 5 6\nMachines\n1 2 3\n3 2 1\n";
    let data = spec.read(job.as_bytes(), "job", &Params::new()).unwrap();
    let shop = data.record().unwrap().root().field("shop").unwrap();
    assert_eq!(shop.arm().unwrap().tag, "job");
    let order = shop.field("order").unwrap().as_int_matrix().unwrap();
    assert_eq!(order.shape(), (2, 3));
    assert_eq!(order.row(1), Some(&[2, 1, 0][..]));
    assert_eq!(
        data.record().unwrap().to_json()["shop"]["$tag"],
        serde_json::json!("job")
    );

    // The check compares a field that both arms supply.
    let reversed = flow.replace("10 9", "9 10");
    let Err(Failure::Language(error)) = spec.read(reversed.as_bytes(), "flow", &Params::new())
    else {
        panic!("reversed bounds")
    };
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(
        error.path().unwrap(),
        [Field("shop".into()), Field("lower".into())]
    );
}

#[test]
fn a_field_of_another_arm_below_an_array_is_absent_through_a_handle() {
    use gecode_iris_core::handle::{D1, DynDepth, Int, Maybe, view};
    let source = b"shape: choice {\n  \"a\" => listed { items: [2] { x: int } }\n  \
                   otherwise => counted { items: [2] { y: int } }\n}";
    let spec = Spec::parse(source, "reader").unwrap();
    let path = ["shape", "items", "y"];

    // The elements of the selected arm's array lack `y`, which only the
    // other arm's elements have.
    let listed = spec.read(b"a 1 2", "input", &Params::new()).unwrap();
    let ys = view::<Int, D1, Maybe>(&listed, &path).unwrap().unwrap();
    assert_eq!(ys.iter().collect::<Vec<_>>(), [None, None]);
    let values = view::<Int, DynDepth, Maybe>(&listed, &path).unwrap();
    assert!(values.get(1).unwrap().is_absent());

    let counted = spec.read(b"3 4", "input", &Params::new()).unwrap();
    let ys = view::<Int, D1, Maybe>(&counted, &path).unwrap().unwrap();
    assert_eq!(ys.iter().collect::<Vec<_>>(), [Some(3), Some(4)]);
}

#[test]
fn bigints_are_exact_beyond_the_int_range() {
    let spec = Spec::parse(
        b"xs: [2] bigint\ntotal = sum(xs)\nnegated = -total + 1n\ncells: matrix[2, 1] bigint strict",
        "reader",
    )
    .unwrap();
    let data = spec
        .read(
            b"9223372036854775807 +9223372036854775807\n-0\n000123456789012345678901234567890\n",
            "input",
            &Params::new(),
        )
        .unwrap();
    let root = data.record().unwrap().root();
    let total = root.field("total").unwrap().as_bigint().unwrap();
    assert_eq!(total.as_str(), "18446744073709551614");
    assert!(i64::try_from(total).is_err());
    assert_eq!(
        root.field("negated").unwrap().as_bigint().unwrap().as_str(),
        "-18446744073709551613"
    );
    let cells = root.field("cells").unwrap().as_bigint_matrix().unwrap();
    assert_eq!(cells.shape(), (2, 1));
    let cells: Vec<_> = cells.cells().iter().map(ToString::to_string).collect();
    assert_eq!(cells, ["0", "123456789012345678901234567890"]);
    assert_eq!(
        data.record().unwrap().canonical()["data"]["cells"],
        serde_json::json!({"shape": [2, 1], "rows": [["0"], ["123456789012345678901234567890"]]})
    );
}

#[test]
fn a_committed_branch_never_retries_a_later_one() {
    let spec = Spec::parse(
        b"x: choice {\n  \"{n:int}\" => number {}\n  otherwise => name { w: word }\n}",
        "reader",
    )
    .unwrap();
    let Err(Failure::Language(error)) = spec.read(b"99999999999999999999", "input", &Params::new())
    else {
        panic!("an overflowing number")
    };
    assert_eq!(error.code.as_str(), "E-INPUT-OVERFLOW");
    let data = spec.read(b"x9", "input", &Params::new()).unwrap();
    let x = data.record().unwrap().root().field("x").unwrap();
    assert_eq!(x.arm().unwrap().tag, "name");
    assert_eq!(x.field("w").unwrap().as_str(), Ok("x9"));
}

#[test]
fn projections_cross_only_a_variant_with_one_arm() {
    use gecode_iris_core::AccessError;
    let source = b"items: [] choice {\n  \"a\" => a { v: int }\n  \"b\" => b { v: int }\n}";
    let spec = Spec::parse(source, "reader").unwrap();
    let data = spec.read(b"a 1 b 2", "input", &Params::new()).unwrap();
    let root = data.record().unwrap().root();
    // Both arms declare `v`, but each value selects its own arm.
    let error = root.project(&["items", "v"]).unwrap_err();
    assert_eq!(error, AccessError::VariantProjection("v".into()));
    assert_eq!(
        error.to_string(),
        "a projection to 'v' cannot pass through a variant of several arms"
    );
    let values: Vec<_> = root
        .field("items")
        .unwrap()
        .iter()
        .unwrap()
        .map(|item| item.field("v").unwrap().as_int().unwrap())
        .collect();
    assert_eq!(values, [1, 2]);

    let narrowed = b"items: [] choice {\n  \"a\" => a { v: int }\n  \"b\" => b { v: int }\n}\n\
                     check all(i in items: i is a) \"only a\"";
    let spec = Spec::parse(narrowed, "reader").unwrap();
    let data = spec.read(b"a 1 a 2", "input", &Params::new()).unwrap();
    let projection = data
        .record()
        .unwrap()
        .root()
        .project(&["items", "v"])
        .unwrap();
    assert_eq!(projection.to_json().unwrap(), serde_json::json!([1, 2]));
}

#[test]
fn a_binder_ranges_over_matrix_rows_with_their_paths() {
    let spec = Spec::parse(
        b"m: matrix[2, 3] int\ntotal = sum(r in m: sum(r))\n\
          check all(r in m: distinct(r)) \"repeated\"",
        "reader",
    )
    .unwrap();
    let data = spec
        .read(b"1 2 3\n4 5 6\n", "input", &Params::new())
        .unwrap();
    let root = data.record().unwrap().root();
    assert_eq!(root.field("total").unwrap().as_int(), Ok(21));
    let error = language_error(&spec, b"1 2 3\n4 6 6\n");
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    let document: serde_json::Value = serde_json::from_slice(&error.to_json().unwrap()).unwrap();
    assert_eq!(document["path"], serde_json::json!(["m", 1, 2]));
    assert_eq!(document["input_span"]["start"], 10);
    assert_eq!(document["context"][0]["path"], serde_json::json!(["m", 1]));
    assert_eq!(document["context"][0]["input_span"]["start"], 6);
    assert_eq!(document["context"][0]["input_span"]["end"], 6);
}

#[test]
fn a_compared_size_locates_its_collection() {
    let spec = Spec::parse(b"xs: line [] int\ncheck size(xs) > 1 \"short\"", "reader").unwrap();
    let error = language_error(&spec, b"7\n");
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(
        error.path(),
        Some(&[gecode_iris_core::PathElement::Field("xs".into())][..])
    );
    assert_eq!(error.input_span().unwrap().bytes, 0..0);
}

/// The path and input bytes of the failed check that `input` gives `spec`.
fn check_location(spec: &str, input: &[u8]) -> (Vec<gecode_iris_core::PathElement>, Range<usize>) {
    let spec = Spec::parse(spec.as_bytes(), "reader").unwrap();
    let error = language_error(&spec, input);
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    (
        error.path().unwrap().to_vec(),
        error.input_span().unwrap().bytes.clone(),
    )
}

#[test]
fn a_witness_does_not_descend_through_negation_or_comparison() {
    // Without a witness the current record locates the failure.
    assert_eq!(
        check_location("a: [2] int\ncheck !(a[0] == 1) \"m\"", b"1 2\n"),
        (vec![], 0..0)
    );
    assert_eq!(
        check_location(
            "a: [2] int\ncheck all(x in a: x > 1) == true \"m\"",
            b"1 2\n"
        ),
        (vec![], 0..0)
    );
}

#[test]
fn a_failing_all_descends_into_a_nested_all_over_another_collection() {
    use gecode_iris_core::PathElement::{Field, Index};

    let spec = Spec::parse(
        b"lim: [2] int\nxs: [2] int\ncheck all(l in lim: all(x in xs: x > 1)) \"m\"",
        "reader",
    )
    .unwrap();
    let error = language_error(&spec, b"1 2 3 1\n");
    assert_eq!(error.path().unwrap(), [Field("xs".into()), Index(1)]);
    assert_eq!(error.input_span().unwrap().bytes, 6..7);
    let context: Vec<_> = error
        .context_witnesses()
        .iter()
        .map(|witness| witness.path.clone())
        .collect();
    assert_eq!(context, [vec![Field("lim".into()), Index(0)]]);
}
#[test]
fn paths_display_as_a_path_writes_them() {
    use gecode_iris_core::PathElement;
    assert_eq!(PathElement::Field("jobs".into()).to_string(), "jobs");
    assert_eq!(PathElement::Index(3).to_string(), "[3]");
    let spec = Spec::parse(b"n: int\njobs: [n] { d: 0..9 }", "reader").unwrap();
    let error = language_error(&spec, b"2 1 10");
    let shown: String = error
        .path()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(shown, "jobs[1]d");
}
#[test]
fn debug_shows_the_values_of_records_and_views() {
    use gecode_iris_core::handle::{self, D1, Int, Required};
    let spec = Spec::parse(b"n: int\nrows: [n] int", "reader").unwrap();
    let data = spec.read(b"3 4 5 6", "input", &Params::new()).unwrap();
    let root = data.record().unwrap().root();
    assert_eq!(format!("{root:?}"), r#"RecordRef({"n":3,"rows":[4,5,6]})"#);
    let rows = handle::view::<Int, D1, Required>(&data, &["rows"]).unwrap();
    assert_eq!(
        format!("{rows:?}"),
        r#"Column { path: [], values: [4, 5, 6] }"#
    );
}
#[test]
fn a_view_iterator_outlives_its_view() {
    use gecode_iris_core::{
        Data,
        handle::{self, D1, Int, Required},
    };
    fn rows(data: &Data) -> impl Iterator<Item = i64> + '_ {
        handle::view::<Int, D1, Required>(data, &["rows"])
            .unwrap()
            .iter()
    }
    let spec = Spec::parse(b"n: int\nrows: [n] int", "reader").unwrap();
    let data = spec.read(b"2 4 5", "input", &Params::new()).unwrap();
    assert_eq!(rows(&data).collect::<Vec<_>>(), [4, 5]);
}
#[test]
fn library_failures_convert_with_their_code_origin_and_span() {
    use gecode_iris_core::{Error, Library};
    let declaration = b"library Gecode\nlet max_int = 2147483646\nlet max_int = 1\n";
    let error: Error = Library::parse(declaration, "gecode.iris")
        .unwrap_err()
        .into();
    assert_eq!(error.code.as_str(), "E-LIBRARY-CONSTANT");
    let location = error.spec_location().unwrap();
    assert_eq!(location.origin.as_deref(), Some("gecode.iris"));
    assert_eq!(location.line, Some(3));
    let span = error.spec_span().unwrap();
    assert_eq!(
        &declaration[usize::from(span.start())..usize::from(span.end())],
        b"max_int"
    );
    let failure: Failure = Library::parse(b"lib", "bad.iris").unwrap_err().into();
    let Failure::Language(error) = failure else {
        panic!("a library failure is a language failure");
    };
    assert_eq!(error.code.as_str(), "E-LIBRARY-SYNTAX");
}
#[test]
fn results_and_failures_are_shared_across_threads() {
    fn shared<T: Send + Sync>() {}
    shared::<Spec>();
    shared::<gecode_iris_core::Data>();
    shared::<gecode_iris_core::Instances>();
    shared::<gecode_iris_core::Catalog>();
    shared::<gecode_iris_core::Error>();
    shared::<Failure>();
    shared::<gecode_iris_core::Library>();
    shared::<gecode_iris_core::NarrowingError>();
}

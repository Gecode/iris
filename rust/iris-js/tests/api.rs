use iris_js::{
    SpecHandle, language_version,
    library::{library_from_constants, parse_library},
    transfer::FORMAT_VERSION,
};

const OPENING: &[u8] = include_bytes!(
    "../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris"
);
const TWO_JOBS: &[u8] = b"2\n2 0 4 1 3\n0\n";

// Schema tags, as transfer.rs numbers them.
const INT: u32 = 0;
const BOOL: u32 = 1;
const STRING: u32 = 2;
const ARRAY: u32 = 3;
const MATRIX: u32 = 4;
const RECORD: u32 = 5;
const OPTIONAL: u32 = 6;
const FLOAT: u32 = 7;
const DECIMAL: u32 = 8;
const BIGINT: u32 = 9;
const VARIANT: u32 = 10;

/// The expected transfer bytes, written with the layout's alignment rules.
#[derive(Default)]
struct Expected(Vec<u8>);
impl Expected {
    fn u32s(mut self, values: &[u32]) -> Self {
        self.0
            .extend(values.iter().flat_map(|value| value.to_le_bytes()));
        self
    }
    fn name(mut self, name: &str) -> Self {
        self = self.u32s(&[name.len().try_into().unwrap()]);
        self.0.extend(name.as_bytes());
        self.pad(4)
    }
    fn pad(mut self, alignment: usize) -> Self {
        self.0.resize(self.0.len().next_multiple_of(alignment), 0);
        self
    }
    fn ints(self, values: &[i64]) -> Self {
        let mut this = self.u32s(&[values.len().try_into().unwrap()]).pad(8);
        this.0
            .extend(values.iter().flat_map(|value| value.to_le_bytes()));
        this
    }
    fn floats(self, values: &[f64]) -> Self {
        let mut this = self.u32s(&[values.len().try_into().unwrap()]).pad(8);
        this.0
            .extend(values.iter().flat_map(|value| value.to_le_bytes()));
        this
    }
    /// A count, then `values` from an 8-byte boundary.
    fn offsets(self, count: u32, values: &[u32]) -> Self {
        self.u32s(&[count]).pad(8).u32s(values)
    }
    /// A string column of `values`.
    fn strings(self, values: &[&str]) -> Self {
        let mut offsets = vec![0];
        for value in values {
            offsets.push(offsets.last().unwrap() + u32::try_from(value.len()).unwrap());
        }
        let mut this = self.offsets(values.len().try_into().unwrap(), &offsets);
        this.0.extend(values.iter().flat_map(|value| value.bytes()));
        this.pad(4)
    }
}

fn envelope(failure: String) -> serde_json::Value {
    serde_json::from_str(&failure).unwrap()
}

/// The canonical error document of a language envelope.
fn error_document(failure: &serde_json::Value) -> serde_json::Value {
    serde_json::from_str(failure["document"].as_str().unwrap()).unwrap()
}

#[test]
fn the_package_reads_iris_1_0() {
    assert_eq!(language_version(), "1.0");
}

#[test]
fn a_read_transfers_the_schema_then_one_column_per_node() {
    let handle = SpecHandle::parse(b"x: int\nok = x < 0\nw: word", "reader", &[]).unwrap();
    let bytes = handle.read(b"-5 hi", "input", vec![], None, None).unwrap();
    let mut expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 3])
        .name("x")
        .u32s(&[INT])
        .name("ok")
        .u32s(&[BOOL])
        .name("w")
        .u32s(&[STRING])
        .ints(&[-5])
        .u32s(&[1]);
    expected.0.push(1);
    expected = expected.pad(4).offsets(1, &[0, 2]);
    expected.0.extend(b"hi");
    assert_eq!(bytes, expected.pad(4).0);
}

#[test]
fn arrays_carry_offsets_into_their_element_columns_including_an_empty_row() {
    let handle = SpecHandle::parse(OPENING, "spec.iris", &[]).unwrap();
    let bytes = handle.read(TWO_JOBS, "input", vec![], None, None).unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 2])
        .name("n")
        .u32s(&[INT])
        .name("jobs")
        .u32s(&[ARRAY, RECORD, 2])
        .name("m")
        .u32s(&[INT])
        .name("steps")
        .u32s(&[ARRAY, RECORD, 2])
        .name("machine")
        .u32s(&[INT])
        .name("duration")
        .u32s(&[INT])
        .ints(&[2])
        .offsets(1, &[0, 2])
        .ints(&[2, 0])
        // The second job's steps start and end at 2.
        .offsets(2, &[0, 2, 2])
        .ints(&[0, 1])
        .ints(&[4, 3]);
    assert_eq!(bytes, expected.0);
}

#[test]
fn matrices_carry_cell_offsets_and_shapes() {
    let handle = SpecHandle::parse(b"cells: matrix[2, 3] int", "reader", &[]).unwrap();
    let bytes = handle
        .read(b"1 2 3\n4 5 6\n", "input", vec![], None, None)
        .unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 1])
        .name("cells")
        .u32s(&[MATRIX, INT])
        .offsets(1, &[0, 6])
        .u32s(&[2, 3])
        .ints(&[1, 2, 3, 4, 5, 6]);
    assert_eq!(bytes, expected.0);
}

#[test]
fn floats_carry_their_bits_and_decimals_their_places_and_units() {
    let handle = SpecHandle::parse(
        b"x: float\ncost: matrix[1, 2] decimal places 1",
        "reader",
        &[],
    )
    .unwrap();
    let bytes = handle
        .read(b"-0.0\n36.6 2\n", "input", vec![], None, None)
        .unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 2])
        .name("x")
        .u32s(&[FLOAT])
        .name("cost")
        .u32s(&[MATRIX, DECIMAL, 1])
        .floats(&[-0.0])
        .offsets(1, &[0, 2])
        .u32s(&[1, 2])
        .ints(&[366, 20]);
    assert_eq!(bytes, expected.0);
}

#[test]
fn float_matrices_carry_their_cell_bits() {
    let handle = SpecHandle::parse(b"m: matrix[1, 2] float", "reader", &[]).unwrap();
    let bytes = handle
        .read(b"-0.0 2.5\n", "input", vec![], None, None)
        .unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 1])
        .name("m")
        .u32s(&[MATRIX, FLOAT])
        .offsets(1, &[0, 2])
        .u32s(&[1, 2])
        .floats(&[-0.0, 2.5]);
    assert_eq!(bytes, expected.0);
}

#[test]
fn bigints_carry_their_canonical_digits_as_strings() {
    let handle = SpecHandle::parse(b"x: bigint\nm: matrix[1, 2] bigint", "reader", &[]).unwrap();
    let bytes = handle
        .read(
            b"-0\n18446744073709551616 -7\n",
            "input",
            vec![],
            None,
            None,
        )
        .unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 2])
        .name("x")
        .u32s(&[BIGINT])
        .name("m")
        .u32s(&[MATRIX, BIGINT])
        .strings(&["0"])
        .offsets(1, &[0, 2])
        .u32s(&[1, 2])
        .strings(&["18446744073709551616", "-7"]);
    assert_eq!(bytes, expected.0);
}

#[test]
fn variants_carry_arm_indices_and_rows_then_each_arm_record_in_order() {
    let handle = SpecHandle::parse(
        b"costs: [] choice { \"h\" => hard {}, otherwise => soft { weight: int } }",
        "reader",
        &[],
    )
    .unwrap();
    let bytes = handle.read(b"4 h 5", "input", vec![], None, None).unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 1])
        .name("costs")
        .u32s(&[ARRAY, VARIANT, 2])
        .name("hard")
        .u32s(&[0])
        .name("soft")
        .u32s(&[1])
        .name("weight")
        .u32s(&[INT])
        .offsets(1, &[0, 3])
        // The arm of each row, then its row in that arm's record.
        .offsets(3, &[1, 0, 1])
        .u32s(&[0, 0, 1])
        .ints(&[4, 5]);
    assert_eq!(bytes, expected.0);
}

const WEIGHTS: &[u8] = b"n 4 2\nn 1 2\nn 2 3\n";

#[test]
fn optional_values_carry_offsets_that_skip_an_absent_slot() {
    let handle = SpecHandle::parse(
        b"sections until eof { weights: \"n\" keyed 1..4 of 1.. }",
        "reader",
        &[],
    )
    .unwrap();
    let bytes = handle.read(WEIGHTS, "input", vec![], None, None).unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 1])
        .name("weights")
        .u32s(&[ARRAY, OPTIONAL, INT])
        .offsets(1, &[0, 4])
        // The third weight is absent, so its row holds no element.
        .offsets(4, &[0, 1, 2, 2, 3])
        .ints(&[2, 3, 2]);
    assert_eq!(bytes, expected.0);
}

#[test]
fn a_default_fills_the_slot_that_would_be_absent() {
    let handle = SpecHandle::parse(
        b"sections until eof { weights: \"n\" keyed 1..4 of 1.. default 1 }",
        "reader",
        &[],
    )
    .unwrap();
    let bytes = handle.read(WEIGHTS, "input", vec![], None, None).unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 1])
        .name("weights")
        .u32s(&[ARRAY, INT])
        .offsets(1, &[0, 4])
        .ints(&[2, 3, 1, 2]);
    assert_eq!(bytes, expected.0);
}

#[test]
fn a_second_read_leaves_the_first_bytes_intact() {
    let handle = SpecHandle::parse(OPENING, "spec.iris", &[]).unwrap();
    let first = handle.read(TWO_JOBS, "input", vec![], None, None).unwrap();
    let copy = first.clone();
    handle
        .read(b"1\n1 0 9\n", "input", vec![], None, None)
        .unwrap();
    assert_eq!(first, copy);
    assert_eq!(
        handle.read(TWO_JOBS, "input", vec![], None, None).unwrap(),
        copy
    );
}

#[test]
fn a_failed_check_is_a_language_envelope_with_its_document() {
    let handle = SpecHandle::parse(OPENING, "spec.iris", &[]).unwrap();
    let failure = envelope(
        handle
            .read(b"1\n2 0 4 0 3\n", "input", vec![], None, None)
            .unwrap_err(),
    );
    assert_eq!(failure["kind"], "language");
    let document = error_document(&failure);
    assert_eq!(document["code"], "E-CHECK-FAILED");
    assert_eq!(
        document["path"],
        serde_json::json!(["jobs", 0, "steps", 1, "machine"])
    );
    assert_eq!(document["input_span"]["start"], 8);
    assert_eq!(document["input_span"]["end"], 9);
    assert!(failure["statement"].is_u64());
    assert_eq!(document["spec_span"]["origin"], "spec.iris");
    assert_eq!(document["input_span"]["origin"], "input");
}

#[test]
fn preparation_errors_have_their_envelopes() {
    let failure = envelope(
        SpecHandle::parse(b"rows: [0] { x: 0..<missing }", "reader", &[])
            .err()
            .unwrap(),
    );
    assert_eq!(failure["kind"], "language");
    let document = error_document(&failure);
    assert_eq!(document["spec_span"]["origin"], "reader");
    assert!(document["input_span"].is_null());
}

const KEYED: &[u8] =
    b"instances key name {\n  name: word\n  n: 0..\n  check n > 0 \"n is zero\"\n}\n";
const THREE: &[u8] = b"a 1\nb 0\nc 2\n";

#[test]
fn a_selector_picks_one_instance_by_index_or_key() {
    let handle = SpecHandle::parse(KEYED, "spec.iris", &[]).unwrap();
    let by_index = handle
        .read(THREE, "input", vec![], Some(r#"{"index":2}"#.into()), None)
        .unwrap();
    let by_key = handle
        .read(
            THREE,
            "input",
            vec![],
            Some(r#"{"key_string":"c"}"#.into()),
            None,
        )
        .unwrap();
    assert_eq!(by_index, by_key);
    let failure = envelope(handle.read(THREE, "input", vec![], None, None).unwrap_err());
    let document: serde_json::Value =
        serde_json::from_str(failure["document"].as_str().unwrap()).unwrap();
    assert_eq!(document["code"], "E-CALL-SELECTION");
    let failure = envelope(
        handle
            .read(
                THREE,
                "input",
                vec![],
                Some(r#"{"key_int":2}"#.into()),
                None,
            )
            .unwrap_err(),
    );
    assert!(
        failure["document"]
            .as_str()
            .unwrap()
            .contains("E-CALL-SELECTOR")
    );
    let failure = envelope(
        handle
            .read(THREE, "input", vec![], Some(r#"{"name":2}"#.into()), None)
            .unwrap_err(),
    );
    assert_eq!(failure["category"], "internal");
}

#[test]
fn read_all_frames_the_schema_and_one_transfer_per_instance() {
    let handle = SpecHandle::parse(KEYED, "spec.iris", &[]).unwrap();
    let bytes = handle
        .read_all(b"a 1\nc 2\n", "input", vec![], None)
        .unwrap();
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!(u32_at(0), 2);
    let schema_length = u32_at(4);
    let schema = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 2])
        .name("name")
        .u32s(&[STRING])
        .name("n")
        .u32s(&[INT]);
    assert_eq!(&bytes[8..8 + schema_length], schema.0.as_slice());
    assert_eq!(handle.schema().unwrap(), schema.0);
    let mut at = 8 + schema_length;
    for selector in [r#"{"index":0}"#, r#"{"index":1}"#] {
        let length = u32_at(at);
        let selected = handle
            .read(b"a 1\nc 2\n", "input", vec![], Some(selector.into()), None)
            .unwrap();
        assert_eq!(&bytes[at + 4..at + 4 + length], selected.as_slice());
        at += 4 + length;
    }
    assert_eq!(at, bytes.len());
    let empty = handle.read_all(b"", "input", vec![], None).unwrap();
    assert_eq!(empty[..4], [0, 0, 0, 0]);
}

#[test]
fn a_catalog_carries_its_document_keys_and_rejection_envelopes() {
    let handle = SpecHandle::parse(KEYED, "spec.iris", &[]).unwrap();
    let catalog: serde_json::Value =
        serde_json::from_str(&handle.catalog(THREE, "input", vec![], None).unwrap()).unwrap();
    let document: serde_json::Value =
        serde_json::from_str(catalog["document"].as_str().unwrap()).unwrap();
    assert_eq!(document["catalog"][1]["rejection"]["instance"], 1);
    let entries = catalog["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0]["key"], serde_json::json!({"string": "a"}));
    assert_eq!(entries[0]["rejection"], serde_json::Value::Null);
    assert_eq!(entries[1]["index"], 1);
    assert_eq!(entries[1]["rejection"]["kind"], "language");
    assert_eq!(
        error_document(&entries[1]["rejection"])["input_span"]["origin"],
        "input"
    );
}

/// The library frame of `parse`: each origin and text with its length.
fn library_frame(libraries: &[(&str, &str)]) -> Vec<u8> {
    let mut frame = Vec::new();
    for (origin, text) in libraries {
        for chunk in [origin.as_bytes(), text.as_bytes()] {
            frame.extend(u32::try_from(chunk.len()).unwrap().to_le_bytes());
            frame.extend(chunk);
        }
    }
    frame
}

#[test]
fn libraries_are_registered_in_frame_order_before_the_spec() {
    let spec = b"param limit: 1.. = Gecode.max_int\nn: 1..limit";
    let small = ("small.iris-library", "library Gecode\nlet max_int = 2\n");
    let handle = SpecHandle::parse(spec, "spec.iris", &library_frame(&[small])).unwrap();
    let failure = envelope(handle.read(b"3", "input", vec![], None, None).unwrap_err());
    assert!(
        failure["document"]
            .as_str()
            .unwrap()
            .contains("E-INPUT-BOUNDS")
    );
    // A later library with the same name is a duplicate, not a replacement.
    let again = ("again.iris-library", "library Gecode\nlet max_int = 3\n");
    let failure = envelope(
        SpecHandle::parse(spec, "spec.iris", &library_frame(&[small, again]))
            .err()
            .unwrap(),
    );
    assert_eq!(failure["kind"], "language");
    // A library that fails to parse fails first, under its own origin.
    let broken = ("broken.iris-library", "library Gecode\nlet max_int =\n");
    let failure = envelope(
        SpecHandle::parse(b"x: int", "spec.iris", &library_frame(&[broken]))
            .err()
            .unwrap(),
    );
    assert!(
        failure["document"]
            .as_str()
            .unwrap()
            .contains("E-LIBRARY-SYNTAX")
    );
    assert_eq!(
        error_document(&failure)["spec_span"]["origin"],
        "broken.iris-library"
    );
    let truncated = &library_frame(&[small])[..10];
    let failure = envelope(
        SpecHandle::parse(spec, "spec.iris", truncated)
            .err()
            .unwrap(),
    );
    assert_eq!(failure["category"], "internal");
}

#[test]
fn dzn_renders_the_selected_instance_or_its_export_error() {
    let handle = SpecHandle::parse(KEYED, "spec.iris", &[]).unwrap();
    assert_eq!(
        handle
            .dzn(THREE, "input", vec![], Some(r#"{"index":2}"#.into()), None)
            .unwrap(),
        "name = \"c\";\nn = 2;\n"
    );
    let failure = envelope(handle.dzn(THREE, "input", vec![], None, None).unwrap_err());
    assert!(
        failure["document"]
            .as_str()
            .unwrap()
            .contains("E-CALL-SELECTION")
    );
    let handle = SpecHandle::parse(
        b"items: [0] choice { \"a\" => a { xs: [0] int } }",
        "spec.iris",
        &[],
    )
    .unwrap();
    let failure = envelope(handle.dzn(b"", "input", vec![], None, None).unwrap_err());
    assert_eq!(failure["kind"], "language");
    assert!(
        failure["document"]
            .as_str()
            .unwrap()
            .contains("E-EXPORT-SCHEMA")
    );
}

#[test]
fn a_spec_gives_its_schema_and_its_key_schema() {
    let handle = SpecHandle::parse(b"x: int\nd: decimal places 2", "reader", &[]).unwrap();
    let expected = Expected::default()
        .u32s(&[FORMAT_VERSION, RECORD, 2])
        .name("x")
        .u32s(&[INT])
        .name("d")
        .u32s(&[DECIMAL, 2]);
    assert_eq!(handle.schema().unwrap(), expected.0);
    assert_eq!(handle.key_schema().unwrap(), None);
    let keyed = SpecHandle::parse(KEYED, "spec.iris", &[]).unwrap();
    assert_eq!(
        keyed.key_schema().unwrap(),
        Some(Expected::default().u32s(&[FORMAT_VERSION, STRING]).0)
    );
}

const RECORDS: &[u8] = b"n: int\nxs: [n] { a: int, b: int }";

fn records_input() -> Vec<u8> {
    let mut input = b"200".to_vec();
    for value in 0..200 {
        input.extend(format!(" {value} {value}").bytes());
    }
    input
}

/// The smallest budget with which `run` completes.
fn least_work(run: impl Fn(u64) -> Result<(), String>) -> u64 {
    let (mut low, mut high) = (0, 1);
    while run(high).is_err() {
        (low, high) = (high, high * 2);
    }
    while low + 1 < high {
        let middle = u64::midpoint(low, high);
        if run(middle).is_ok() {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

#[test]
fn a_spent_budget_is_a_work_stop_for_every_operation() {
    let records = SpecHandle::parse(RECORDS, "spec.iris", &[]).unwrap();
    let shops = SpecHandle::parse(SHOPS, "spec.iris", &[]).unwrap();
    let input = records_input();
    let failures = [
        records.read(&input, "input", vec![], None, Some(1)).err(),
        records.dzn(&input, "input", vec![], None, Some(1)).err(),
        shops.read_all(b"1\n2\n", "input", vec![], Some(1)).err(),
        shops.catalog(SHOP_INPUT, "input", vec![], Some(1)).err(),
    ];
    for failure in failures {
        let failure = envelope(failure.expect("the budget stops the operation"));
        assert_eq!(failure["kind"], "stop");
        assert_eq!(failure["reason"], "work");
        assert!(failure["message"].is_string());
    }
    assert!(
        records
            .read(&input, "input", vec![], None, Some(u64::MAX))
            .is_ok()
    );
}

#[test]
fn rendering_continues_the_budget_of_the_read() {
    let handle = SpecHandle::parse(RECORDS, "spec.iris", &[]).unwrap();
    let input = records_input();
    let read = least_work(|limit| {
        handle
            .read(&input, "input", vec![], None, Some(limit))
            .map(drop)
    });
    let render = least_work(|limit| {
        handle
            .dzn(&input, "input", vec![], None, Some(limit))
            .map(drop)
    });
    assert!(render > read);
}

const SHOPS: &[u8] = b"instances 3 {\n  n: line int\n  check n > 0 \"empty\"\n}\n";
const SHOP_INPUT: &[u8] = b"1\n0\n2\n";

#[test]
fn discarded_instances_count_towards_the_budget_of_a_catalog() {
    let handle = SpecHandle::parse(SHOPS, "spec.iris", &[]).unwrap();
    let catalog = least_work(|limit| {
        handle
            .catalog(SHOP_INPUT, "input", vec![], Some(limit))
            .map(drop)
    });
    let read = least_work(|limit| {
        handle
            .read(
                SHOP_INPUT,
                "input",
                vec![],
                Some(r#"{"index":0}"#.into()),
                Some(limit),
            )
            .map(drop)
            .or_else(|failure| match envelope(failure)["kind"].as_str() {
                Some("language") => Ok(()),
                _ => Err(String::new()),
            })
    });
    assert!(catalog >= read);
}

fn library(description: &str) -> serde_json::Value {
    serde_json::from_str(description).unwrap()
}

#[test]
fn a_typed_table_keeps_every_type_at_its_extremes() {
    let constants = serde_json::json!([
        ["least", {"type": "int", "value": i64::MIN.to_string()}],
        ["most", {"type": "int", "value": i64::MAX.to_string()}],
        ["huge", {"type": "bigint", "value": "-18446744073709551616"}],
        ["zero", {"type": "float", "bits": (-0.0_f64).to_bits().to_string()}],
        ["scale", {"type": "float", "bits": 1.5_f64.to_bits().to_string()}],
        ["label", {"type": "string", "value": "ok \u{1F600}"}],
        ["enabled", {"type": "bool", "value": true}],
    ]);
    let built = library(&library_from_constants("Limits", &constants.to_string()).unwrap());
    assert_eq!(built["namespace"], "Limits");
    assert_eq!(built["origin"], "<library Limits>");
    let values = &built["constants"];
    assert_eq!(
        values[0],
        serde_json::json!(["least", {"type": "int", "value": "-9223372036854775808"}])
    );
    assert_eq!(values[1][1]["value"], "9223372036854775807");
    assert_eq!(
        values[2][1],
        serde_json::json!({"type": "bigint", "value": "-18446744073709551616"})
    );
    let zero = values[3][1]["value"].as_f64().unwrap();
    assert!(zero == 0.0 && zero.is_sign_negative());
    assert_eq!(
        values[4][1],
        serde_json::json!({"type": "float", "value": 1.5})
    );
    assert_eq!(values[5][1]["value"], "ok \u{1F600}");
    assert_eq!(
        values[6][1],
        serde_json::json!({"type": "bool", "value": true})
    );
    // The declaration parses back as the same library.
    let declaration = built["declaration"].as_str().unwrap();
    let parsed = library(&parse_library(declaration.as_bytes(), "<library Limits>").unwrap());
    assert_eq!(parsed, built);
    // And the frame of parse registers it.
    let handle = SpecHandle::parse(
        b"x = Limits.huge\nz = Limits.zero",
        "spec.iris",
        &library_frame(&[("<library Limits>", declaration)]),
    )
    .unwrap();
    let dzn = handle.dzn(b"", "input", vec![], None, None).unwrap();
    assert!(dzn.contains("-18446744073709551616"), "{dzn}");
}

#[test]
fn invalid_tables_and_declarations_are_language_envelopes() {
    for (namespace, constants, code) in [
        (
            "Bad",
            serde_json::json!([["x", {"type": "float", "bits": f64::INFINITY.to_bits().to_string()}]]),
            "E-LIBRARY-CONSTANT",
        ),
        (
            "Bad",
            serde_json::json!([["x", {"type": "float", "bits": f64::NAN.to_bits().to_string()}]]),
            "E-LIBRARY-CONSTANT",
        ),
        (
            "Bad",
            serde_json::json!([["1x", {"type": "int", "value": "1"}]]),
            "E-LIBRARY-CONSTANT",
        ),
        ("a b", serde_json::json!([]), "E-SOURCE-LIBRARY"),
    ] {
        let failure =
            envelope(library_from_constants(namespace, &constants.to_string()).unwrap_err());
        assert_eq!(failure["kind"], "language");
        assert!(
            failure["document"].as_str().unwrap().contains(code),
            "{failure}"
        );
    }
    let failure =
        envelope(parse_library(b"library A\nlet x = 1 + 1\n", "a.iris-library").unwrap_err());
    assert!(
        failure["document"]
            .as_str()
            .unwrap()
            .contains("E-LIBRARY-SYNTAX")
    );
    assert_eq!(
        error_document(&failure)["spec_span"]["origin"],
        "a.iris-library"
    );
    for malformed in [
        "{}",
        r#"[["x", {"type": "int", "value": "9223372036854775808"}]]"#,
        r#"[["x", {"type": "date"}]]"#,
    ] {
        let failure = envelope(library_from_constants("A", malformed).unwrap_err());
        assert_eq!(failure["category"], "internal");
    }
}

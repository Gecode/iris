//! Validates every conformance case in `conformance/cases` and
//! `formats/*/cases` against the schemas of its suite's language in
//! `spec/schema`: `case.toml`
//! against `case.schema.json`, `params.json` against its `params`
//! definition, and each JSON expectation, primary or alternate, against the
//! data, error or parse-success schema of its kind.
//!
//! The validator below knows the keywords these schemas use and panics on
//! any other, so a new constraint in a schema cannot pass unchecked. The CLI's
//! diagnostics test checks `error.schema.json` the same way.

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

use gecode_iris_conformance::case::{Case, discover_for_version};
use serde_json::{Value, json};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The case, data and error schemas.
struct Schemas {
    case: Value,
    data: Value,
    error: Value,
}

impl Schemas {
    fn load_version(version: &str) -> Self {
        let load = |name: &str| -> Value {
            let path = repository()
                .join("spec/schema")
                .join(if version == "0.1" { "" } else { "1.0" })
                .join(name);
            serde_json::from_slice(&fs::read(&path).unwrap())
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        };
        Self {
            case: load("case.schema.json"),
            data: load("data.schema.json"),
            error: load("error.schema.json"),
        }
    }

    fn load() -> Self {
        Self::load_version("0.1")
    }

    fn metadata(&self, value: &Value) -> Result<(), String> {
        validate(value, &self.case, &self.case)
    }

    fn params(&self, value: &Value) -> Result<(), String> {
        validate(value, &self.case["$defs"]["params"], &self.case)
    }

    /// Checks a JSON expectation of an outcome kind: `data`, `parse` or
    /// `error`, as `known_failure.outcome` names them.
    fn expectation(&self, kind: &str, value: &Value) -> Result<(), String> {
        match kind {
            "data" => validate(value, &self.data, &self.data),
            "parse" => validate(value, &self.case["$defs"]["parseSuccess"], &self.case),
            "error" => validate(value, &self.error, &self.error),
            other => panic!("no JSON schema for outcome {other}"),
        }
    }
}

/// Decodes `case.toml` into the JSON data model; an omitted file is `{}`.
fn metadata(case: &Path) -> Result<Value, String> {
    let path = case.join("case.toml");
    if !path.exists() {
        return Ok(json!({}));
    }
    let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let table: toml::Table = toml::from_str(&text).map_err(|error| error.to_string())?;
    serde_json::to_value(table).map_err(|error| error.to_string())
}

fn read_json(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&fs::read(path).map_err(|error| error.to_string())?)
        .map_err(|error| error.to_string())
}

/// Every problem the schemas find in the case at `case`.
fn check_case(schemas: &Schemas, case: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let mut check = |file: &str, result: Result<(), String>| {
        if let Err(problem) = result {
            problems.push(format!("{file}: {problem}"));
        }
    };
    let metadata = match metadata(case) {
        Ok(metadata) => metadata,
        Err(problem) => {
            check("case.toml", Err(problem));
            return problems;
        }
    };
    check("case.toml", schemas.metadata(&metadata));
    if case.join("params.json").exists() {
        let params = read_json(&case.join("params.json"));
        check(
            "params.json",
            params.and_then(|value| schemas.params(&value)),
        );
    }
    let success = if metadata["operation"] == "parse" {
        "parse"
    } else {
        "data"
    };
    for (file, kind) in [("expected.json", success), ("error.json", "error")] {
        if case.join(file).exists() {
            let document = read_json(&case.join(file));
            check(
                file,
                document.and_then(|value| schemas.expectation(kind, &value)),
            );
        }
    }
    for known in metadata["known_failure"].as_array().into_iter().flatten() {
        let (Some(file), Some(kind)) = (known["expected_file"].as_str(), known["outcome"].as_str())
        else {
            continue;
        };
        if kind != "dzn" {
            let document = read_json(&case.join(file));
            check(
                file,
                document.and_then(|value| schemas.expectation(kind, &value)),
            );
        }
    }
    problems
}

#[test]
fn every_case_matches_the_case_schema() {
    // Each selection is discovered with its version, so every root's
    // `suite.toml` must declare the language whose schemas check its cases.
    let selections = [
        ("0.1", vec![repository().join("conformance/cases/0.1")]),
        (
            "1.0",
            vec![
                repository().join("conformance/cases/1.0"),
                repository().join("formats"),
            ],
        ),
    ];
    let mut count = 0;
    let mut problems = Vec::new();
    for (version, roots) in selections {
        let schemas = Schemas::load_version(version);
        let cases = discover_for_version(&roots, version, None).unwrap();
        count += cases.len();
        for case in &cases {
            for problem in check_case(&schemas, case) {
                problems.push(format!("{}: {problem}", case.display()));
            }
        }
    }
    println!("Case schema: cases={count} problems={}", problems.len());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn accounting_metadata_is_specific_to_1_0() {
    let draft = Schemas::load_version("1.0");
    let old = Schemas::load();
    for source in ["read/scalar", "formats/tiny/one"] {
        let carried = json!({"carried_from":source});
        assert!(draft.metadata(&carried).is_ok());
        assert!(old.metadata(&carried).is_err());
        let rewritten = json!({"carried_from":source,
            "change":"spec/1.0/appendix-a-from-0.1.md#records-replace-implicit-columns"});
        assert!(draft.metadata(&rewritten).is_ok());
    }
    for source in [
        "",
        "/absolute",
        "../escape",
        "read/../escape",
        "read//case",
        "read/./case",
        "read/case\n",
        "read\\case",
    ] {
        assert!(
            draft.metadata(&json!({"carried_from":source})).is_err(),
            "{source:?}"
        );
    }
    for metadata in [
        json!({"change":"spec/1.0/appendix-a-from-0.1.md#records-replace-implicit-columns"}),
        json!({"carried_from":"read/scalar", "change":"spec/0.1/errors.md#x"}),
        json!({"carried_from":"read/scalar", "change":"spec/1.0/appendix-a-from-0.1.md"}),
    ] {
        assert!(draft.metadata(&metadata).is_err(), "{metadata}");
    }
}

/// A case directory whose `case.toml` is `metadata`, with a reader spec, an
/// input, an error expectation, which every operation and output allows, and
/// an alternate expectation of each kind in `known`.
fn fixture(metadata: &str) -> tempfile::TempDir {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path();
    fs::write(path.join("spec.iris"), "x: int\n").unwrap();
    fs::write(path.join("input.txt"), "1\n").unwrap();
    fs::write(path.join("case.toml"), metadata).unwrap();
    let error = json!({"code": "E-EXPECTED-VALUE", "message": "", "input_location": null,
        "spec_location": null, "context": null, "record_path": null});
    fs::write(path.join("error.json"), error.to_string()).unwrap();
    fs::create_dir(path.join("known")).unwrap();
    fs::write(
        path.join("known/expected.json"),
        r#"{"iris":"0.1","entries":[]}"#,
    )
    .unwrap();
    fs::write(
        path.join("known/parse.json"),
        r#"{"iris":"0.1","parsed":true}"#,
    )
    .unwrap();
    fs::write(path.join("known/expected.dzn"), "x = 1;\n").unwrap();
    let mut other = error;
    other["code"] = json!("E-CHECK-FAILED");
    fs::write(path.join("known/error.json"), other.to_string()).unwrap();
    scratch
}

/// A known failure of a driver other than Gecode with `outcome` and the
/// alternate in `known/file`.
fn alternate(outcome: &str, file: &str) -> String {
    format!(
        "[[known_failure]]\ndriver = \"other\"\noutcome = \"{outcome}\"\n\
         expected_file = \"known/{file}\"\nreason = \"r\""
    )
}

/// The schema and the runner's case loader agree on these metadata files.
#[test]
fn the_schema_accepts_and_rejects_metadata_as_the_loader_does() {
    let schemas = Schemas::load();
    let gecode = r#"driver = "gecode-6.5.0-599f977b7855""#;
    let c1 = r#"difference = "spec/0.1/appendix-c-differences.md#c1-unicode-strings""#;
    let accepted = [
        String::new(),
        "operation = \"parse\"".into(),
        "operation = \"catalog\"\noutput = \"dzn\"".into(),
        "operation = \"catalog\"\noutput = \"json\"".into(),
        "operation = \"dzn\"\noutput = \"dzn\"".into(),
        "output = \"json\"".into(),
        "title = \"t\"\nsection = \"spec/0.1/06-types-and-values.md#64-integer-ranges\"\n\
         source = \"spec:x\"\ntags = [\"a\", \"b\"]"
            .into(),
        format!(
            "[[known_failure]]\n{gecode}\noutcome = \"data\"\n\
             expected_file = \"known/expected.json\"\nreason = \"r\"\n{c1}"
        ),
        format!("[[known_failure]]\n{gecode}\noutcome = \"unrepresentable\"\nreason = \"r\"\n{c1}"),
        "[[known_failure]]\ndriver = \"other\"\noutcome = \"data\"\n\
         expected_file = \"./known/expected.json\"\nreason = \"r\""
            .into(),
        "title = \"\\uFEFF\"".into(),
        alternate("data", "expected.json"),
        alternate("error", "error.json"),
        format!(
            "operation = \"parse\"\n{}",
            alternate("parse", "parse.json")
        ),
        format!(
            "operation = \"parse\"\n{}",
            alternate("error", "error.json")
        ),
        format!(
            "operation = \"catalog\"\n{}",
            alternate("data", "expected.json")
        ),
        format!(
            "operation = \"catalog\"\noutput = \"dzn\"\n{}",
            alternate("dzn", "expected.dzn")
        ),
        format!("operation = \"dzn\"\n{}", alternate("dzn", "expected.dzn")),
        format!("operation = \"dzn\"\n{}", alternate("error", "error.json")),
    ];
    let rejected = [
        "operation = \"lex\"".into(),
        "unknown = 1".into(),
        "title = \" \"".into(),
        "title = \"\\u0085\"".into(),
        "source = \"\u{3000}\\t\"".into(),
        alternate("parse", "parse.json"),
        alternate("dzn", "expected.dzn"),
        format!("operation = \"read\"\n{}", alternate("parse", "parse.json")),
        format!(
            "operation = \"parse\"\n{}",
            alternate("data", "expected.json")
        ),
        format!(
            "operation = \"parse\"\n{}",
            alternate("dzn", "expected.dzn")
        ),
        format!(
            "operation = \"catalog\"\n{}",
            alternate("dzn", "expected.dzn")
        ),
        format!(
            "operation = \"catalog\"\n{}",
            alternate("parse", "parse.json")
        ),
        format!(
            "operation = \"catalog\"\noutput = \"dzn\"\n{}",
            alternate("data", "expected.json")
        ),
        format!(
            "operation = \"dzn\"\n{}",
            alternate("data", "expected.json")
        ),
        format!("operation = \"dzn\"\n{}", alternate("parse", "parse.json")),
        "source = \"\"".into(),
        "tags = [1]".into(),
        "operation = \"parse\"\noutput = \"dzn\"".into(),
        "output = \"dzn\"".into(),
        "operation = \"dzn\"\noutput = \"json\"".into(),
        format!("[[known_failure]]\n{gecode}\noutcome = \"data\"\nreason = \"r\"\n{c1}"),
        format!(
            "[[known_failure]]\n{gecode}\noutcome = \"data\"\n\
             expected_file = \"known/expected.json\"\nreason = \"r\""
        ),
        format!(
            "[[known_failure]]\n{gecode}\noutcome = \"data\"\n\
             expected_file = \"known/expected.json\"\nreason = \"r\"\n\
             difference = \"spec/0.1/errors.md\""
        ),
        format!(
            "[[known_failure]]\n{gecode}\noutcome = \"data\"\n\
             expected_file = \"../expected.json\"\nreason = \"r\"\n{c1}"
        ),
        format!(
            "[[known_failure]]\n{gecode}\noutcome = \"data\"\n\
             expected_file = \"/known/expected.json\"\nreason = \"r\"\n{c1}"
        ),
        format!("[[known_failure]]\n{gecode}\noutcome = \"unrepresentable\"\nreason = \" \"\n{c1}"),
        format!(
            "[[known_failure]]\n{gecode}\noutcome = \"unrepresentable\"\nreason = \"r\"\n\
             difference = \"spec/0.1/appendix-c-differences.md#c2-reader-spec-source\""
        ),
        format!(
            "[[known_failure]]\n{gecode}\noutcome = \"unrepresentable\"\nreason = \"r\"\n{c1}\n\
             expected_file = \"known/expected.json\""
        ),
        format!(
            "[[known_failure]]\ndriver = \"other\"\noutcome = \"unrepresentable\"\nreason = \"r\"\n{c1}"
        ),
        format!("[[known_failure]]\n{gecode}\noutcome = \"rejected\"\nreason = \"r\"\n{c1}"),
        format!("[[known_failure]]\n{gecode}\noutcome = \"unrepresentable\"\n{c1}"),
        format!(
            "[[known_failure]]\n{gecode}\noutcome = \"unrepresentable\"\nreason = \"r\"\n{c1}\nnote = 1"
        ),
    ];
    for (text, expected) in accepted
        .iter()
        .map(|text| (text, true))
        .chain(rejected.iter().map(|text| (text, false)))
    {
        let scratch = fixture(text);
        let loaded = Case::load(scratch.path(), "0.1");
        let schema = metadata(scratch.path()).and_then(|value| schemas.metadata(&value));
        assert_eq!(loaded.is_ok(), expected, "loader on {text:?}: {loaded:?}");
        assert_eq!(schema.is_ok(), expected, "schema on {text:?}: {schema:?}");
    }
}

/// The 1.0 schema and the loader agree on which operation has which output.
#[test]
fn the_draft_schema_allows_dzn_for_the_dzn_operation_alone() {
    let schemas = Schemas::load_version("1.0");
    for operation in ["parse", "read", "read_all", "catalog", "dzn"] {
        for output in ["", "json", "dzn"] {
            let mut text = format!("operation = \"{operation}\"\n");
            if !output.is_empty() {
                text += &format!("output = \"{output}\"\n");
            }
            let expected = output.is_empty() || (output == "dzn") == (operation == "dzn");
            let scratch = fixture(&text);
            let error = json!({"iris":"1.0","code":"E-INPUT-MISSING","class":"input",
                "message":"","spec_span":null,"input_span":null,"path":null,
                "instance":null,"context":[]});
            fs::write(scratch.path().join("error.json"), error.to_string()).unwrap();
            let loaded = Case::load(scratch.path(), "1.0");
            let schema = metadata(scratch.path()).and_then(|value| schemas.metadata(&value));
            assert_eq!(loaded.is_ok(), expected, "loader on {text:?}: {loaded:?}");
            assert_eq!(schema.is_ok(), expected, "schema on {text:?}: {schema:?}");
        }
    }
    assert!(schemas.metadata(&json!({"output":"dzn"})).is_err());
}

/// The schema is stricter than the loader where conformance/README.md states
/// a rule that the loader does not check: a section is a Specification link.
#[test]
fn the_schema_requires_a_section_to_link_to_the_specification() {
    let schemas = Schemas::load();
    for (section, expected) in [
        ("spec/0.1/03-data-model.md", true),
        (
            "spec/0.1/03-data-model.md#37-canonical-error-document",
            true,
        ),
        ("spec/1.0/README.md#a", true),
        ("conformance/README.md", false),
        ("spec/0.1/03-data-model.md#Upper", false),
        ("https://iris.gecode.dev/spec/0.1/", false),
    ] {
        let result = schemas.metadata(&json!({ "section": section }));
        assert_eq!(result.is_ok(), expected, "{section}: {result:?}");
    }
}

/// The text and section patterns treat exactly Unicode White_Space as space,
/// as the loader's `trim` does, and avoid `\s`, whose meaning differs between
/// ECMA-262 and the `regex` crate at U+FEFF and U+0085.
#[test]
fn the_text_pattern_treats_white_space_as_the_loader_does() {
    let schemas = Schemas::load();
    for (text, expected) in [
        ("\u{feff}", true),
        ("\u{85}", false),
        ("\u{a0}\u{2028}\u{3000}\u{b}", false),
        ("\u{200b}", true),
        (" x ", true),
    ] {
        assert_eq!(text.trim().is_empty(), !expected, "trim on {text:?}");
        let result = schemas.metadata(&json!({ "title": text }));
        assert_eq!(result.is_ok(), expected, "{text:?}: {result:?}");
    }
    for (section, expected) in [
        ("spec/0.1/a\u{feff}b.md", true),
        ("spec/0.1/a\u{85}b.md", false),
    ] {
        let result = schemas.metadata(&json!({ "section": section }));
        assert_eq!(result.is_ok(), expected, "{section:?}: {result:?}");
    }
}

#[test]
#[should_panic(expected = r"\S differs between ECMA-262 and the regex crate")]
fn the_pattern_check_rejects_white_space_classes() {
    matches_pattern(r"\S", "x");
}

#[test]
#[should_panic(expected = ". differs between ECMA-262 and the regex crate")]
fn the_pattern_check_rejects_the_dot() {
    matches_pattern(r"^a.b$", "axb");
}

/// The schema is stricter than the loader on a drive-letter path, which only
/// Windows reads as absolute, so the loader's verdict depends on the platform.
#[test]
fn the_schema_rejects_a_drive_letter_expected_file() {
    let schemas = Schemas::load();
    for (file, expected) in [("known/c:x.json", true), ("c:known.json", false)] {
        let known = json!({"driver": "other", "outcome": "data", "expected_file": file,
            "reason": "r"});
        let result = schemas.metadata(&json!({ "known_failure": [known] }));
        assert_eq!(result.is_ok(), expected, "{file}: {result:?}");
    }
}

#[test]
fn the_params_and_parse_success_definitions_check_their_files() {
    let schemas = Schemas::load();
    schemas.params(&json!({})).unwrap();
    schemas
        .params(&json!({"n": "0007", "label": "a,b"}))
        .unwrap();
    assert!(schemas.params(&json!({"n": 7})).is_err());
    assert!(schemas.params(&json!(["n", "7"])).is_err());
    let parse = |value: Value| schemas.expectation("parse", &value);
    parse(json!({"iris": "0.1", "parsed": true})).unwrap();
    for invalid in [
        json!({"iris": "1.0", "parsed": true}),
        json!({"iris": "0.1", "parsed": false}),
        json!({"iris": "0.1"}),
        json!({"iris": "0.1", "parsed": true, "entries": []}),
        json!({"iris": "0.1", "entries": []}),
    ] {
        assert!(parse(invalid.clone()).is_err(), "{invalid}");
    }
}

/// The data and error schemas reject documents outside them, so the corpus
/// test is not passing because their keywords go unchecked.
#[test]
fn the_expectation_schemas_reject_documents_outside_them() {
    let schemas = Schemas::load();
    let data = |value: Value| schemas.expectation("data", &value);
    data(json!({"iris": "0.1", "entries": [
        {"name": "a", "type": "int", "depth": 1, "value": [1, [2]]},
        {"name": "f", "type": "float", "depth": 0, "value": 1.5},
        {"name": "s", "type": "string", "depth": 0, "value": "x"}
    ]}))
    .unwrap();
    for invalid in [
        json!({"iris": "1.0", "entries": []}),
        json!({"iris": "0.1", "entries": [], "x": 1}),
        json!({"iris": "0.1", "entries": [{"name": "a", "type": "bool", "depth": 0, "value": 1}]}),
        json!({"iris": "0.1", "entries": [{"name": "a", "type": "int", "depth": 0, "value": [1]}]}),
        json!({"iris": "0.1", "entries": [{"name": "a", "type": "int", "depth": 1, "value": 1}]}),
        json!({"iris": "0.1", "entries": [{"name": "a", "type": "int", "depth": 0, "value": 1.5}]}),
        json!({"iris": "0.1", "entries": [{"name": "a", "type": "int", "depth": 0,
            "value": 9_223_372_036_854_775_808_u64}]}),
        json!({"iris": "0.1", "entries": [{"name": "a", "type": "string", "depth": 1, "value": [1]}]}),
        json!({"iris": "0.1", "entries": [{"name": "a", "type": "int", "depth": -1, "value": 1}]}),
    ] {
        assert!(data(invalid.clone()).is_err(), "{invalid}");
    }
    let error = |value: Value| schemas.expectation("error", &value);
    let valid = json!({"code": "E-EXPECTED-VALUE", "message": "", "context": null,
        "input_location": {"origin": null, "line": 1, "column": null},
        "spec_location": null, "record_path": [0]});
    error(valid.clone()).unwrap();
    for (member, value) in [
        ("code", json!("E-range")),
        ("code", json!("E-EXPECTED-VALUE\n")),
        ("record_path", json!([-1])),
        (
            "input_location",
            json!({"origin": null, "line": 0, "column": null}),
        ),
    ] {
        let mut invalid = valid.clone();
        invalid[member] = value;
        assert!(error(invalid.clone()).is_err(), "{invalid}");
    }
}

/// Checks `value` against the JSON Schema `schema`, resolving `$ref` in `root`.
fn validate(value: &Value, schema: &Value, root: &Value) -> Result<(), String> {
    let schema = schema.as_object().expect("a schema is an object");
    for (keyword, argument) in schema {
        match keyword.as_str() {
            "$schema" | "title" | "description" | "$defs" => {}
            // `then` and `else` are applied with their `if`.
            "then" | "else" => assert!(schema.contains_key("if"), "{keyword} without if"),
            "$ref" => {
                let name = argument
                    .as_str()
                    .and_then(|reference| reference.strip_prefix("#/$defs/"))
                    .expect("a local definition");
                validate(value, &root["$defs"][name], root)?;
            }
            "type" => {
                let names: Vec<&str> = match argument {
                    Value::String(name) => vec![name],
                    Value::Array(names) => names.iter().map(|n| n.as_str().unwrap()).collect(),
                    _ => panic!("unexpected type {argument}"),
                };
                if !names.iter().any(|&name| has_type(value, name)) {
                    return Err(format!("{value} is not of type {argument}"));
                }
            }
            "const" => {
                if value != argument {
                    return Err(format!("{value} is not {argument}"));
                }
            }
            "enum" => {
                if !argument.as_array().unwrap().contains(value) {
                    return Err(format!("{value} is not one of {argument}"));
                }
            }
            "required" => {
                for name in argument.as_array().unwrap() {
                    let name = name.as_str().unwrap();
                    if value.as_object().is_some_and(|o| !o.contains_key(name)) {
                        return Err(format!("missing property {name}"));
                    }
                }
            }
            "properties" => {
                for (name, property) in properties(value) {
                    if let Some(property_schema) = argument.get(name) {
                        validate(property, property_schema, root)
                            .map_err(|problem| format!("{name}: {problem}"))?;
                    }
                }
            }
            "additionalProperties" => {
                let declared = schema.get("properties").and_then(Value::as_object);
                for (name, property) in properties(value) {
                    if declared.is_some_and(|declared| declared.contains_key(name)) {
                        continue;
                    }
                    match argument {
                        Value::Bool(false) => return Err(format!("unexpected property {name}")),
                        Value::Object(_) => validate(property, argument, root)
                            .map_err(|problem| format!("{name}: {problem}"))?,
                        _ => panic!("unexpected additionalProperties {argument}"),
                    }
                }
            }
            "items" => {
                for (index, item) in value.as_array().into_iter().flatten().enumerate() {
                    validate(item, argument, root)
                        .map_err(|problem| format!("[{index}]: {problem}"))?;
                }
            }
            "prefixItems" => {
                for (value, schema) in value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .zip(argument.as_array().unwrap())
                {
                    validate(value, schema, root)?;
                }
            }
            "minItems" | "maxItems" => {
                if let Some(items) = value.as_array() {
                    let bound = argument.as_u64().unwrap() as usize;
                    if (keyword == "minItems" && items.len() < bound)
                        || (keyword == "maxItems" && items.len() > bound)
                    {
                        return Err("incorrect array length".into());
                    }
                }
            }
            "minimum" => {
                if compare(value, argument).is_some_and(Ordering::is_lt) {
                    return Err(format!("{value} is below {argument}"));
                }
            }
            "maximum" => {
                if compare(value, argument).is_some_and(Ordering::is_gt) {
                    return Err(format!("{value} is above {argument}"));
                }
            }
            "pattern" => {
                if let Some(string) = value.as_str()
                    && !matches_pattern(argument.as_str().unwrap(), string)
                {
                    return Err(format!("{value} does not match {argument}"));
                }
            }
            "not" => {
                if validate(value, argument, root).is_ok() {
                    return Err(format!("{value} matches the forbidden {argument}"));
                }
            }
            "anyOf" => {
                let options = argument.as_array().unwrap();
                if !options
                    .iter()
                    .any(|option| validate(value, option, root).is_ok())
                {
                    return Err(format!("{value} matches no option of anyOf"));
                }
            }
            "allOf" => {
                for part in argument.as_array().unwrap() {
                    validate(value, part, root)?;
                }
            }
            "if" => {
                let branch = if validate(value, argument, root).is_ok() {
                    schema.get("then")
                } else {
                    schema.get("else")
                };
                if let Some(branch) = branch {
                    validate(value, branch, root)?;
                }
            }
            other => panic!("the schema check does not know the keyword {other}"),
        }
    }
    Ok(())
}

fn has_type(value: &Value, name: &str) -> bool {
    match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        other => panic!("the schema check does not know the type {other}"),
    }
}

/// Compares two JSON numbers, exactly when both are integers; `None` when
/// `value` is not a number.
fn compare(value: &Value, bound: &Value) -> Option<Ordering> {
    let integer = |number: &Value| {
        number
            .as_i64()
            .map(i128::from)
            .or_else(|| number.as_u64().map(i128::from))
    };
    match (integer(value), integer(bound)) {
        (Some(value), Some(bound)) => Some(value.cmp(&bound)),
        _ => value.as_f64()?.partial_cmp(&bound.as_f64().unwrap()),
    }
}

fn properties(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

/// Matches an ECMA-262 `pattern`, which is not anchored, with the `regex`
/// crate. The error schema ends its code pattern with `(?![\s\S])`, the end of
/// the string, which the `regex` crate spells `\z`. Every other construct must
/// mean the same in both dialects, so this panics on lookaround and on the
/// classes whose meaning differs: `\s` and `\S` (ECMA-262 adds U+FEFF and
/// leaves out U+0085), `\w`, `\W`, `\d`, `\D`, `\b` and `\B` (Unicode-aware in
/// the `regex` crate), and `.` outside a class (ECMA-262 also excludes `\r`,
/// U+2028 and U+2029). The schemas spell such classes out instead.
fn matches_pattern(pattern: &str, string: &str) -> bool {
    let translated = pattern.replace(r"(?![\s\S])", r"\z");
    assert_engine_neutral(&translated, pattern);
    regex::Regex::new(&translated).unwrap().is_match(string)
}

fn assert_engine_neutral(translated: &str, pattern: &str) {
    assert!(
        !translated.contains("(?=") && !translated.contains("(?!") && !translated.contains("(?<"),
        "unsupported lookaround in {pattern}"
    );
    let mut characters = translated.chars();
    let mut in_class = false;
    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                let escaped = characters.next().expect("a complete escape");
                assert!(
                    !"sSwWdDbB".contains(escaped),
                    "\\{escaped} differs between ECMA-262 and the regex crate in {pattern}"
                );
            }
            '[' => in_class = true,
            ']' => in_class = false,
            '.' if !in_class => {
                panic!(". differs between ECMA-262 and the regex crate in {pattern}")
            }
            _ => {}
        }
    }
}

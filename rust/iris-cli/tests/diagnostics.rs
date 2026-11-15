//! Error codes in human output, and `--error-format json` checked against the
//! canonical error schema in `spec/schema`.
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
/// Runs `iris` from the repository root, so origins are relative paths.
fn iris(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_iris"))
        .args(args)
        .current_dir(repository())
        .output()
        .unwrap()
}
fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

const DIMACS: &str = "formats/dimacs-cnf/dimacs-cnf.iris";
const OUT_OF_RANGE: &str = "formats/dimacs-cnf/cases/literal-out-of-range/input.txt";
const JOBSHOP: &str = "formats/jobshop/jobshop.iris";
const OR_LIBRARY: &str = "formats/jobshop/cases/or-library/input.txt";

/// A failing command with the error it must report.
struct Failing {
    args: Vec<String>,
    code: &'static str,
    /// The first line of the human-readable text, without its code.
    header: String,
}
fn failing_commands(scratch: &Path) -> Vec<Failing> {
    let bad_spec = scratch.join("bad.iris");
    std::fs::write(&bad_spec, "x: array[k] of int\n").unwrap();
    let bad_spec = bad_spec.to_str().unwrap().to_owned();
    let invalid_utf8 = scratch.join("utf8.iris");
    std::fs::write(&invalid_utf8, b"x: int\n# \xff\n").unwrap();
    let invalid_utf8 = invalid_utf8.to_str().unwrap().to_owned();
    let args = |list: &[&str]| list.iter().map(|&a| a.to_owned()).collect();
    vec![
        Failing {
            args: args(&["check", &bad_spec]),
            code: "E-SPEC-SYNTAX",
            header: format!(
                "{bad_spec}:1: expected '..' or '..<' after the lower bound of a range, found 'of'"
            ),
        },
        Failing {
            args: args(&["check", &invalid_utf8]),
            code: "E-SPEC-UTF8",
            header: format!("{invalid_utf8}:2:3: reader spec is not valid UTF-8"),
        },
        Failing {
            args: args(&["read", DIMACS, OUT_OF_RANGE, "--json"]),
            code: "E-EXPECTED-VALUE",
            header: format!("{OUT_OF_RANGE}:2:3: expected an int in -3..3, found '4'"),
        },
        Failing {
            args: args(&["read", &bad_spec, OUT_OF_RANGE]),
            code: "E-SPEC-SYNTAX",
            header: format!(
                "{bad_spec}:1: expected '..' or '..<' after the lower bound of a range, found 'of'"
            ),
        },
        Failing {
            args: args(&["list", JOBSHOP, OR_LIBRARY, "--param", "nope=1"]),
            code: "E-PARAM-UNKNOWN",
            header: format!("{JOBSHOP}: the spec has no parameter 'nope'"),
        },
    ]
}

#[test]
fn human_output_ends_the_first_line_with_the_code() {
    let scratch = tempfile::tempdir().unwrap();
    for failing in failing_commands(scratch.path()) {
        let args: Vec<&str> = failing.args.iter().map(String::as_str).collect();
        for output in [
            iris(&args),
            iris(&[args.as_slice(), &["--error-format", "human"]].concat()),
        ] {
            assert_eq!(output.status.code(), Some(1), "{args:?}");
            assert!(output.stdout.is_empty(), "{args:?}");
            let stderr = text(&output.stderr);
            let first_line = stderr.lines().next().unwrap();
            assert_eq!(
                first_line,
                format!("{} [{}]", failing.header, failing.code),
                "{args:?}"
            );
        }
    }
}

#[test]
fn json_output_is_one_schema_valid_document_on_standard_error() {
    let schema: Value = serde_json::from_slice(
        &std::fs::read(repository().join("spec/schema/error.schema.json")).unwrap(),
    )
    .unwrap();
    let scratch = tempfile::tempdir().unwrap();
    for failing in failing_commands(scratch.path()) {
        let mut args: Vec<&str> = failing.args.iter().map(String::as_str).collect();
        args.extend(["--error-format", "json"]);
        let output = iris(&args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = text(&output.stderr);
        let line = stderr.strip_suffix('\n').unwrap();
        assert!(!line.contains('\n'), "{args:?}: {stderr}");
        let document: Value = serde_json::from_str(line).unwrap();
        if let Err(problem) = validate(&document, &schema, &schema) {
            panic!("{args:?}: {problem}\n{document}");
        }
        assert_eq!(document["code"], failing.code, "{args:?}");
    }
}

#[test]
fn json_documents_are_the_canonical_error_of_the_library() {
    let output = iris(&["read", DIMACS, OUT_OF_RANGE, "--error-format", "json"]);
    let root = repository();
    let spec =
        gecode_iris_core::Spec::parse(&std::fs::read(root.join(DIMACS)).unwrap(), DIMACS).unwrap();
    let gecode_iris_core::Failure::Language(error) = spec
        .read(
            &std::fs::read(root.join(OUT_OF_RANGE)).unwrap(),
            OUT_OF_RANGE,
            &gecode_iris_core::Params::new(),
        )
        .unwrap_err()
    else {
        panic!("expected a language error")
    };
    let mut expected = error.to_json().unwrap();
    expected.push(b'\n');
    assert_eq!(text(&output.stderr), text(&expected));
}

#[test]
fn failures_outside_the_language_stay_text_with_unchanged_statuses() {
    for format in ["human", "json"] {
        for args in [
            vec!["check", "missing.iris"],
            vec!["read", "missing.iris", OUT_OF_RANGE],
            vec!["list", "missing.iris", OR_LIBRARY],
        ] {
            let output = iris(&[args.as_slice(), &["--error-format", format]].concat());
            assert_eq!(output.status.code(), Some(1), "{args:?}");
            assert!(output.stdout.is_empty());
            let stderr = text(&output.stderr);
            assert!(stderr.starts_with("missing.iris: "), "{stderr}");
            assert!(
                !stderr.contains("[E-") && !stderr.starts_with('{'),
                "{stderr}"
            );
        }
    }
    for args in [
        vec!["check", DIMACS, "--error-format", "xml"],
        vec!["read", DIMACS, OUT_OF_RANGE, "--error-format"],
    ] {
        let output = iris(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
    }
    let output = iris(&["check", DIMACS, "--error-format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!("{DIMACS}: ok (format dimacs-cnf)\n")
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn the_schema_check_rejects_documents_outside_the_schema() {
    let schema: Value = serde_json::from_slice(
        &std::fs::read(repository().join("spec/schema/error.schema.json")).unwrap(),
    )
    .unwrap();
    let valid = json!({
        "code": "E-SPEC-TYPE", "message": "m", "input_location": null,
        "spec_location": {"origin": "a.iris", "line": 1, "column": null},
        "context": null, "record_path": [0, 2],
    });
    validate(&valid, &schema, &schema).unwrap();
    let changes: [(&str, Value); 6] = [
        ("code", json!("E-spec")),
        ("code", json!("E-SPEC\n")),
        ("record_path", json!([-1])),
        (
            "spec_location",
            json!({"origin": "a.iris", "line": 0, "column": null}),
        ),
        ("spec_location", json!({"origin": "a.iris", "line": 1})),
        ("extra", json!(null)),
    ];
    for (field, value) in changes {
        let mut invalid = valid.clone();
        invalid[field] = value;
        assert!(validate(&invalid, &schema, &schema).is_err(), "{invalid}");
    }
    let mut missing = valid.clone();
    missing.as_object_mut().unwrap().remove("context");
    assert!(validate(&missing, &schema, &schema).is_err());
}

/// Checks `value` against the JSON Schema `schema`, resolving `$ref` in `root`.
///
/// It knows the keywords of `spec/schema/error.schema.json` and fails on any
/// other, so a new constraint in the schema cannot pass unchecked.
fn validate(value: &Value, schema: &Value, root: &Value) -> Result<(), String> {
    let schema = schema.as_object().expect("a schema is an object");
    for (keyword, argument) in schema {
        match keyword.as_str() {
            "$schema" | "title" | "$defs" => {}
            "$ref" => {
                let name = argument
                    .as_str()
                    .and_then(|r| r.strip_prefix("#/$defs/"))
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
                assert_eq!(argument, &json!(false), "only false is supported");
                let declared = schema["properties"].as_object().unwrap();
                if let Some((name, _)) =
                    properties(value).find(|(name, _)| !declared.contains_key(*name))
                {
                    return Err(format!("unexpected property {name}"));
                }
            }
            "items" => {
                for item in value.as_array().into_iter().flatten() {
                    validate(item, argument, root)?;
                }
            }
            "minimum" => {
                let minimum = argument.as_i64().unwrap();
                if value.as_i64().is_some_and(|number| number < minimum) {
                    return Err(format!("{value} is below {minimum}"));
                }
            }
            "pattern" => {
                if let Some(string) = value.as_str()
                    && !matches_pattern(argument.as_str().unwrap(), string)
                {
                    return Err(format!("{value} does not match {argument}"));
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
        "integer" => value.is_i64() || value.is_u64(),
        "null" => value.is_null(),
        other => panic!("the schema check does not know the type {other}"),
    }
}
fn properties(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}
/// Matches an ECMA-262 `pattern`, which is not anchored. The schema ends its
/// code pattern with `(?![\s\S])`, the end of the string, which the `regex`
/// crate spells `\z`; it has no other lookaround.
fn matches_pattern(pattern: &str, string: &str) -> bool {
    let translated = pattern.replace(r"(?![\s\S])", r"\z");
    assert!(
        !translated.contains("(?=") && !translated.contains("(?!"),
        "unsupported lookaround in {pattern}"
    );
    regex::Regex::new(&translated).unwrap().is_match(string)
}

#[test]
fn messages_quote_long_spec_and_input_text_in_part() {
    let scratch = tempfile::tempdir().unwrap();
    let path = |name: &str| scratch.path().join(name).to_str().unwrap().to_owned();
    let long = "q".repeat(1 << 20);
    let shown = format!("{}...", "q".repeat(100));
    std::fs::write(path("token.iris"), format!("{long}\n")).unwrap();
    std::fs::write(path("layout.iris"), "f: word  w[2][2]: int layout f\n").unwrap();
    std::fs::write(path("layout.txt"), format!("{long} 1 2 3 4\n")).unwrap();
    for (args, code, message) in [
        (
            vec!["check".to_owned(), path("token.iris")],
            "E-SPEC-SYNTAX",
            format!("unknown statement '{shown}'"),
        ),
        (
            vec!["read".to_owned(), path("layout.iris"), path("layout.txt")],
            "E-LAYOUT",
            format!("unknown matrix layout '{shown}'"),
        ),
    ] {
        let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
        let human = iris(&args);
        let human = text(&human.stderr);
        assert!(human.contains(&message), "{human}");
        assert!(human.len() < 2048, "{} bytes", human.len());
        args.extend(["--error-format", "json"]);
        let output = iris(&args);
        let document: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(document["code"], code);
        assert_eq!(document["message"], message);
        assert!(output.stderr.len() < 2048, "{} bytes", output.stderr.len());
    }
}

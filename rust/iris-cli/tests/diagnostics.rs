//! Error codes in human output, and `--error-format json` checked against the
//! canonical error schema in `spec/schema`.
use serde_json::{Value, json};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
/// Runs `iris` from the repository root, so origins are relative paths.
fn iris(args: &[&str]) -> Output {
    iris_with_stdin(args, b"")
}
/// Runs `iris` as [`iris`] does, with `stdin` on its standard input.
fn iris_with_stdin(args: &[&str], stdin: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_iris"))
        .args(args)
        .current_dir(repository())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The command may fail before it reads, which closes the pipe early.
    let _ = child.stdin.take().unwrap().write_all(stdin);
    child.wait_with_output().unwrap()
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
    /// The bytes on standard input, for an operand `-`.
    stdin: Vec<u8>,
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
            stdin: vec![],
            args: args(&["check", &bad_spec]),
            code: "E-SPEC-SYNTAX",
            header: format!(
                "{bad_spec}:1: expected '..' or '..<' after the lower bound of a range, found 'of'"
            ),
        },
        Failing {
            stdin: vec![],
            args: args(&["check", &invalid_utf8]),
            code: "E-SPEC-UTF8",
            header: format!("{invalid_utf8}:2:3: reader spec is not valid UTF-8"),
        },
        Failing {
            stdin: vec![],
            args: args(&["read", DIMACS, OUT_OF_RANGE, "--json"]),
            code: "E-EXPECTED-VALUE",
            header: format!("{OUT_OF_RANGE}:2:3: expected an int in -3..3, found '4'"),
        },
        Failing {
            stdin: vec![],
            args: args(&["read", &bad_spec, OUT_OF_RANGE]),
            code: "E-SPEC-SYNTAX",
            header: format!(
                "{bad_spec}:1: expected '..' or '..<' after the lower bound of a range, found 'of'"
            ),
        },
        Failing {
            stdin: vec![],
            args: args(&["list", JOBSHOP, OR_LIBRARY, "--param", "nope=1"]),
            code: "E-PARAM-UNKNOWN",
            header: format!("{JOBSHOP}: the spec has no parameter 'nope'"),
        },
        Failing {
            stdin: b"x: array[k] of int\n".to_vec(),
            args: args(&["check", "-"]),
            code: "E-SPEC-SYNTAX",
            header:
                "<stdin>:1: expected '..' or '..<' after the lower bound of a range, found 'of'"
                    .into(),
        },
        Failing {
            stdin: std::fs::read(repository().join(OUT_OF_RANGE)).unwrap(),
            args: args(&["read", DIMACS, "-", "--json"]),
            code: "E-EXPECTED-VALUE",
            header: "<stdin>:2:3: expected an int in -3..3, found '4'".into(),
        },
        Failing {
            stdin: b"x: int\n# \xff\n".to_vec(),
            args: args(&["list", "-", OR_LIBRARY, "--stdin-filepath", "named.iris"]),
            code: "E-SPEC-UTF8",
            header: "named.iris:2:3: reader spec is not valid UTF-8".into(),
        },
    ]
}

#[test]
fn human_output_ends_the_first_line_with_the_code() {
    let scratch = tempfile::tempdir().unwrap();
    for failing in failing_commands(scratch.path()) {
        let args: Vec<&str> = failing.args.iter().map(String::as_str).collect();
        let human = [args.as_slice(), &["--error-format", "human"]].concat();
        for output in [
            iris_with_stdin(&args, &failing.stdin),
            iris_with_stdin(&human, &failing.stdin),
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
        let output = iris_with_stdin(&args, &failing.stdin);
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

/// Writes `spec` and the input `3` into `scratch` and returns their paths.
fn spec_and_input(scratch: &Path, spec: &str) -> (String, String) {
    let spec_path = scratch.join("spec.iris");
    std::fs::write(&spec_path, spec).unwrap();
    let input_path = scratch.join("input.txt");
    std::fs::write(&input_path, "3\n").unwrap();
    let path = |path: PathBuf| path.to_str().unwrap().to_owned();
    (path(spec_path), path(input_path))
}

#[test]
fn read_shows_the_spec_excerpt_that_check_shows() {
    let scratch = tempfile::tempdir().unwrap();
    // The reported line is the token after the type, as in Gecode 6.5.0; the
    // excerpt shows the misspelled name.
    let (spec, input) = spec_and_input(scratch.path(), "x: wrd\n\ny: int\n");
    let expected = format!(
        "{spec}:3: unknown type 'wrd' (did you mean 'word'?) [E-SPEC-UNKNOWN-TYPE]\n\
         1 | x: wrd\n  |    ^\n"
    );
    let check = iris(&["check", &spec]);
    assert_eq!(text(&check.stderr), expected);
    for command in ["read", "list"] {
        let output = iris(&[command, &spec, &input]);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(text(&output.stderr), expected, "{command}");
    }
}

#[test]
fn type_errors_name_the_operand_types_and_mark_the_operator() {
    let scratch = tempfile::tempdir().unwrap();
    let (spec, input) = spec_and_input(scratch.path(), "n: int\nlet m = n + 1.5\n");
    let output = iris(&["read", &spec, &input]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        format!(
            "{input}:1:2: '+' needs integers, found int and float [E-INTEGER-TYPE]\n     \
             1 | 3\n       |  ^\nspec: {spec}:2\n2 | let m = n + 1.5\n  |           ^\n"
        )
    );
}

#[test]
fn misspelled_names_get_a_suggestion() {
    let scratch = tempfile::tempdir().unwrap();
    for (source, command, message) in [
        (
            "n: int\nlet s = smu(n)\n",
            "check",
            "unknown function 'smu' (did you mean 'sum'?)",
        ),
        (
            "reapeat 2 { a: int }\n",
            "check",
            "unknown statement 'reapeat' (did you mean 'repeat'?)",
        ),
        (
            "count: int\ncheck cuont > 0\n",
            "read",
            "'cuont' is not defined yet (did you mean 'count'?)",
        ),
        (
            "check later > 0\nlater: int\n",
            "read",
            "'later' is not defined yet",
        ),
    ] {
        let (spec, input) = spec_and_input(scratch.path(), source);
        let mut args = vec![command, &spec];
        if command == "read" {
            args.push(&input);
        }
        args.extend(["--error-format", "json"]);
        let output = iris(&args);
        let document: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(document["message"], message, "{source}");
    }
}

#[test]
fn read_time_conversions_name_the_found_type_and_mark_the_expression() {
    let scratch = tempfile::tempdir().unwrap();
    // Each spec, the message, and the excerpt line with the caret's column.
    for (source, message, (line, column)) in [
        (
            "n: 0..1.5\n",
            "the bounds of a range must be integers, found float",
            (1, 6),
        ),
        (
            "x[1.0]: int\n",
            "array size must be an integer, found float",
            (1, 2),
        ),
        (
            "m[2][2]: int layout 1\n",
            "matrix layout must be a string, found int",
            (1, 20),
        ),
        (
            "x: int offset 1.0\n",
            "offset must be an integer, found float",
            (1, 14),
        ),
        (
            "list a: int until 3 offset 1.5\n",
            "offset must be an integer, found float",
            (1, 27),
        ),
        (
            "repeat 1.0 {}\n",
            "repeat count must be an integer, found float",
            (1, 7),
        ),
        (
            "t[1]: int\nlist a: int until t\n",
            "list terminator must be a scalar, found array of int",
            (2, 18),
        ),
        (
            "list w: word until 1.5\n",
            "word list terminator must be an integer or string, found float",
            (1, 19),
        ),
        (
            "let x = 1.0\nline \"{$x}\"\n",
            "'x' must be a string or an integer, found float",
            (2, 6),
        ),
    ] {
        let (spec, input) = spec_and_input(scratch.path(), source);
        let output = iris(&["read", &spec, &input]);
        assert_eq!(output.status.code(), Some(1), "{source}");
        let stderr = text(&output.stderr);
        assert!(stderr.contains(&format!(": {message} [")), "{stderr}");
        let shown = source.lines().nth(line - 1).unwrap();
        let excerpt = format!("{line} | {shown}\n  | {}^\n", " ".repeat(column));
        assert!(stderr.ends_with(&excerpt), "{stderr}");
    }
}

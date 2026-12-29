use std::process::Command;
#[test]
fn version_refusal_and_unavailable_operations_have_distinct_statuses() {
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris");
    let refusal = Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .arg("parse")
        .arg(&source)
        .args(["--version", "9.9"])
        .output()
        .unwrap();
    assert_eq!(refusal.status.code(), Some(1));
    let error: serde_json::Value = serde_json::from_slice(&refusal.stdout).unwrap();
    assert_eq!(error["code"], "E-CALL-VERSION");
    assert_eq!(error["class"], "caller");
    let unavailable = Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .arg("catalog")
        .arg(&source)
        .arg(source.with_file_name("input.bin"))
        .args(["--format", "dzn"])
        .output()
        .unwrap();
    assert_eq!(unavailable.status.code(), Some(2));
    assert!(unavailable.stdout.is_empty());
    assert!(String::from_utf8_lossy(&unavailable.stderr).contains("no dzn form"));

    let dir = tempfile::tempdir().unwrap();
    let reader = dir.path().join("reader.iris");
    let input = dir.path().join("input.txt");
    std::fs::write(&reader, "rows: [9223372036854775807] {}").unwrap();
    std::fs::write(&input, "").unwrap();
    let limited = Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .arg("read")
        .arg(&reader)
        .arg(&input)
        .args(["--version", "1.0"])
        .output()
        .unwrap();
    assert_eq!(limited.status.code(), Some(3));
    let message = stop_message(&limited.stdout, "resource");
    assert!(message.contains("resource"), "{message}");
    assert!(String::from_utf8_lossy(&limited.stderr).contains(&message));

    let missing = dir.path().join("missing.txt");
    let unread = Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .arg("read")
        .arg(&reader)
        .arg(&missing)
        .args(["--version", "1.0"])
        .output()
        .unwrap();
    assert_eq!(unread.status.code(), Some(3));
    let message = stop_message(&unread.stdout, "io");
    assert!(message.contains("missing.txt"), "{message}");
}

/// The message of the stop document in `stdout`, whose kind must be `kind`.
fn stop_message(stdout: &[u8], kind: &str) -> String {
    let document: serde_json::Value = serde_json::from_slice(stdout).unwrap();
    let message = document["stop"]["message"].as_str().unwrap().to_owned();
    assert_eq!(
        document,
        serde_json::json!({"iris": "1.0", "stop": {"kind": kind, "message": message}})
    );
    message
}

#[test]
fn nesting_beyond_the_maximum_stops_parse_and_read() {
    let dir = tempfile::tempdir().unwrap();
    let reader = dir.path().join("reader.iris");
    let input = dir.path().join("input.txt");
    let blocks = 257;
    std::fs::write(
        &reader,
        format!("{}y: int{}\n", "x: {".repeat(blocks), "}".repeat(blocks)),
    )
    .unwrap();
    std::fs::write(&input, "1\n").unwrap();
    for operation in ["parse", "read"] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_iris-driver"));
        command.arg(operation).arg(&reader);
        if operation == "read" {
            command.arg(&input);
        }
        let output = command.args(["--version", "1.0"]).output().unwrap();
        assert_eq!(output.status.code(), Some(3), "{operation}: {output:?}");
        let message = stop_message(&output.stdout, "resource");
        let expected = "nested too deeply for this implementation";
        assert!(message.contains(expected), "{operation}: {message}");
    }
}

#[test]
fn whole_file_operations_and_selectors_follow_the_protocol() {
    let dir = tempfile::tempdir().unwrap();
    let reader = dir.path().join("reader.iris");
    let input = dir.path().join("input.txt");
    std::fs::write(&reader, "instances key name { name: word }").unwrap();
    std::fs::write(&input, "a b").unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_iris-driver"))
            .arg(args[0])
            .arg(&reader)
            .arg(&input)
            .args(&args[1..])
            .output()
            .unwrap()
    };
    let document = |output: &std::process::Output| -> serde_json::Value {
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let all = document(&run(&["read_all"]));
    assert_eq!(
        all["data"],
        serde_json::json!([{"name": "a"}, {"name": "b"}])
    );
    let catalog = document(&run(&["catalog", "--format", "json"]));
    assert_eq!(catalog["catalog"][1]["key"]["value"], "b");
    for selector in [r#"{"index":1}"#, r#"{"key_string":"b"}"#] {
        let selected = document(&run(&["read", "--selector", selector]));
        assert_eq!(selected["data"], serde_json::json!({"name": "b"}));
    }
    let wrong_type = run(&["read", "--selector", r#"{"key_int":1}"#]);
    assert_eq!(wrong_type.status.code(), Some(1));
    let error: serde_json::Value = serde_json::from_slice(&wrong_type.stdout).unwrap();
    assert_eq!(error["code"], "E-CALL-SELECTOR");

    // Malformed selectors and selectors where none belongs are misuse.
    for args in [
        &["read", "--selector", "{}"][..],
        &["read", "--selector", r#"{"index":-1}"#],
        &["read", "--selector", r#"{"index":1,"key_int":1}"#],
        &["read", "--selector", r#"{"key_string":1}"#],
        &["read", "--selector", r#"{"position":1}"#],
        &[
            "read",
            "--selector",
            r#"{"index":1}"#,
            "--selector",
            r#"{"index":0}"#,
        ],
        &["read_all", "--selector", r#"{"index":0}"#],
        &["catalog", "--selector", r#"{"index":0}"#],
        &["read_all", "--format", "json"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
    // dzn renders the selected instance; catalog data has no dzn form in
    // the Specification.
    let selected = run(&["dzn", "--selector", r#"{"index":1}"#]);
    assert_eq!(selected.status.code(), Some(0), "{selected:?}");
    assert_eq!(String::from_utf8_lossy(&selected.stdout), "name = \"b\";\n");
    let unselected = run(&["dzn"]);
    assert_eq!(unselected.status.code(), Some(1), "{unselected:?}");
    let error: serde_json::Value = serde_json::from_slice(&unselected.stdout).unwrap();
    assert_eq!(error["class"], "caller");
    let output = run(&["catalog", "--format", "dzn"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no dzn form"));
}

#[test]
fn libraries_are_registered_in_order_for_every_operation() {
    let dir = tempfile::tempdir().unwrap();
    let reader = dir.path().join("reader.iris");
    let input = dir.path().join("input.txt");
    let shop = dir.path().join("shop.iris");
    let again = dir.path().join("again.iris");
    std::fs::write(&reader, "n: 0..Shop.max_jobs\nxs: [n] int").unwrap();
    std::fs::write(&input, "2 7 8").unwrap();
    std::fs::write(&shop, "library Shop\nlet max_jobs = 3\n").unwrap();
    std::fs::write(&again, "library Shop\nlet max_jobs = 9\n").unwrap();
    let run = |operation: &str, libraries: &[&std::path::PathBuf]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_iris-driver"));
        command.arg(operation).arg(&reader);
        if operation != "parse" {
            command.arg(&input);
        }
        for library in libraries {
            command.arg("--library").arg(library);
        }
        command.output().unwrap()
    };
    let parsed = run("parse", &[&shop]);
    assert_eq!(parsed.status.code(), Some(0), "{parsed:?}");
    let dzn = run("dzn", &[&shop]);
    assert_eq!(
        String::from_utf8_lossy(&dzn.stdout),
        "n = 2;\nxs = [7, 8];\n"
    );
    for (operation, libraries) in [("parse", &[][..]), ("read", &[&shop, &again][..])] {
        let output = run(operation, libraries);
        assert_eq!(output.status.code(), Some(1), "{operation}");
        let error: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(error["code"], "E-SOURCE-LIBRARY", "{operation}");
    }
}

/// `iris` answers every case of the 1.0 suite and the format library as the
/// driver does: `check` for a parse, `read --json`, `read --all --json`,
/// `list --json` and `read --dzn` for the other operations, with the case's
/// selector, libraries and parameters as options. Data and catalogs are
/// the driver's documents in their plain form, an Iris error is the
/// driver's document on standard error, a misuse is a usage error, and a
/// host failure is text with status 1.
#[test]
fn cli_matches_the_driver_on_every_1_0_case() {
    use gecode_iris_conformance::{
        case::{self, Case, Operation, OutputFormat},
        driver::DriverCommand,
    };
    use std::collections::BTreeMap;

    let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let roots = [repo.join("conformance/cases/1.0"), repo.join("formats")];
    let paths = case::discover_for_version(&roots, "1.0", None).unwrap();
    let driver = DriverCommand::parse(&format!("'{}'", env!("CARGO_BIN_EXE_iris-driver"))).unwrap();
    let mut compared = BTreeMap::<&str, usize>::new();
    let mut errors = 0;
    let mut skipped = BTreeMap::<&str, usize>::new();
    let mut differences = Vec::new();
    for path in &paths {
        let case = Case::load(path, "1.0").unwrap();
        let name = &case.display_path;
        let arguments = match cli_arguments(&case) {
            Ok(arguments) => arguments,
            Err(reason) => {
                *skipped.entry(reason).or_default() += 1;
                continue;
            }
        };
        let expected = driver
            .invoke(&case, "1.0", std::time::Duration::from_secs(60))
            .unwrap();
        let actual = Command::new(env!("CARGO_BIN_EXE_iris-cli-under-test"))
            .args(&arguments)
            .output()
            .unwrap();
        let status = actual.status.code();
        let difference = match expected.status.code() {
            Some(0) if status != Some(0) => Some("status"),
            Some(0) => match case.operation {
                Operation::Parse => None,
                Operation::Catalog | Operation::Dzn => {
                    (actual.stdout != expected.stdout).then_some("different output")
                }
                Operation::Read | Operation::ReadAll => {
                    let canonical: serde_json::Value =
                        serde_json::from_slice(&expected.stdout).unwrap();
                    let plain = plain_json(&canonical["data"], &canonical["schema"]);
                    let printed: serde_json::Value =
                        serde_json::from_slice(&actual.stdout).unwrap();
                    (printed != plain).then_some("different data")
                }
            },
            Some(1) => {
                errors += 1;
                let document = serde_json::from_slice::<serde_json::Value>(&actual.stderr).ok();
                let expected = serde_json::from_slice::<serde_json::Value>(&expected.stdout).ok();
                (status != Some(1) || document.is_none() || document != expected)
                    .then_some("different error")
            }
            Some(2) => (status != Some(2)).then_some("not a usage error"),
            _ => (status != Some(1)
                || serde_json::from_slice::<serde_json::Value>(&actual.stderr).is_ok())
            .then_some("not a host failure"),
        };
        if let Some(difference) = difference {
            differences.push(format!(
                "{name}: {difference}\n  iris {}\n  driver {:?}: {}\n  cli {status:?}: {}{}",
                arguments.join(" "),
                expected.status.code(),
                String::from_utf8_lossy(&expected.stdout),
                String::from_utf8_lossy(&actual.stdout),
                String::from_utf8_lossy(&actual.stderr),
            ));
        }
        *compared
            .entry(match (case.operation, case.output) {
                (Operation::Parse, _) => "parse",
                (Operation::Read, _) => "read",
                (Operation::ReadAll, _) => "read_all",
                (Operation::Catalog, OutputFormat::Json) => "catalog",
                (Operation::Catalog, OutputFormat::Dzn) => "catalog_dzn",
                (Operation::Dzn, _) => "dzn",
            })
            .or_default() += 1;
    }
    let count = |counts: &BTreeMap<&str, usize>| counts.values().sum::<usize>();
    println!(
        "cli parity: cases={}, compared={}, {}, errors={errors}, skipped={} {skipped:?}",
        paths.len(),
        count(&compared),
        compared
            .iter()
            .map(|(operation, count)| format!("{operation}={count}"))
            .collect::<Vec<_>>()
            .join(", "),
        count(&skipped),
    );
    assert!(
        differences.is_empty(),
        "{} differences:\n{}",
        differences.len(),
        differences.join("\n")
    );
    assert_eq!(count(&compared) + count(&skipped), paths.len());
}

/// The `iris` arguments that pose `case`, or why the command line cannot.
fn cli_arguments(case: &gecode_iris_conformance::case::Case) -> Result<Vec<String>, &'static str> {
    use gecode_iris_conformance::case::{Operation, OutputFormat, Selector};
    use gecode_iris_core::{Library, Spec, record::Schema};

    if case.requested_version.is_some() {
        return Err("requested_version: the CLI reads Iris 1.0 alone");
    }
    let path = |path: &std::path::Path| path.to_string_lossy().into_owned();
    let mut arguments: Vec<String> = match case.operation {
        Operation::Parse => vec!["check".into(), path(&case.spec)],
        operation => {
            let input = path(case.input.as_ref().expect("a read has an input"));
            let mode: &[&str] = match (operation, case.output) {
                (Operation::Read, _) => &["read", "--json"],
                (Operation::ReadAll, _) => &["read", "--all", "--json"],
                (Operation::Catalog, OutputFormat::Json) => &["list", "--json"],
                (Operation::Catalog, OutputFormat::Dzn) => &["list", "--dzn"],
                _ => &["read", "--dzn"],
            };
            let mut arguments = vec![mode[0].into(), path(&case.spec), input];
            arguments.extend(mode[1..].iter().map(|&option| option.into()));
            arguments
        }
    };
    for library in &case.libraries {
        arguments.extend(["--library".into(), path(library)]);
    }
    if let Some(params) = &case.params {
        let params = gecode_iris_cli::protocol::parse_params(params)
            .map_err(|_| "params: not an object of distinct string members")?;
        for (name, value) in params.pairs() {
            if name.is_empty() || name.contains('=') || format!("{name}{value}").contains('\0') {
                return Err("params: a name or value that --param cannot carry");
            }
            arguments.extend(["--param".into(), format!("{name}={value}")]);
        }
    }
    match &case.selector {
        None => {}
        Some(Selector::Index(index)) => arguments.extend(["--index".into(), index.to_string()]),
        Some(selector) => {
            // `--key` takes its type from the declared key, so a key of the
            // other type cannot be posed.
            let libraries: Vec<_> = case
                .libraries
                .iter()
                .filter_map(|library| {
                    Library::parse(&std::fs::read(library).unwrap(), &path(library)).ok()
                })
                .collect();
            let spec =
                Spec::parse_with_libraries(&std::fs::read(&case.spec).unwrap(), "spec", &libraries);
            // The declared key's schema, when the spec prepares and declares
            // one; otherwise both commands fail alike whatever the key's type.
            let declared = spec
                .as_ref()
                .ok()
                .and_then(|spec| spec.key_schema().map(Schema::required));
            let (key, int) = match selector {
                Selector::KeyInt(key) => (key.to_string(), true),
                Selector::KeyString(key) => (key.clone(), false),
                Selector::Index(_) => unreachable!("an index is posed above"),
            };
            let posed_as_int = matches!(declared, Some(Schema::Int)) && key.parse::<i64>().is_ok();
            if declared.is_some() && posed_as_int != int {
                return Err("selector: a key of another type than the declared key");
            }
            arguments.extend(["--key".into(), key]);
        }
    }
    arguments.extend(["--error-format".into(), "json".into()]);
    Ok(arguments)
}

/// The plain JSON of the canonical `data` of `schema`: each matrix is its
/// rows, without its shape.
fn plain_json(data: &serde_json::Value, schema: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    let Some(schema) = schema.as_object() else {
        return data.clone();
    };
    let fields = |data: &Value, fields: &Value| -> Value {
        Value::Object(
            fields
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|field| {
                    let name = field[0].as_str().unwrap();
                    data.get(name)
                        .map(|value| (name.to_owned(), plain_json(value, &field[1])))
                })
                .collect(),
        )
    };
    if let Some(element) = schema.get("array") {
        Value::Array(
            data.as_array()
                .unwrap()
                .iter()
                .map(|value| plain_json(value, element))
                .collect(),
        )
    } else if schema.contains_key("matrix") {
        data["rows"].clone()
    } else if let Some(element) = schema.get("optional") {
        if data.is_null() {
            Value::Null
        } else {
            plain_json(data, element)
        }
    } else if let Some(record) = schema.get("record") {
        fields(data, record)
    } else if let Some(arms) = schema.get("variant") {
        let tag = &data["$tag"];
        let arm = arms
            .as_array()
            .unwrap()
            .iter()
            .find(|arm| &arm[0] == tag)
            .unwrap();
        let mut record = fields(data, &arm[1]["record"]);
        record
            .as_object_mut()
            .unwrap()
            .insert("$tag".into(), tag.clone());
        record
    } else {
        // A decimal is its stored units.
        data.clone()
    }
}

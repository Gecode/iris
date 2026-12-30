//! The driver protocol of `conformance/README.md` as a caller sees it, and
//! the `iris` command line against the driver on every 1.0 case. Every JSON
//! document that either prints is checked against `spec/schema/1.0`.
use schema::Schemas;
use serde_json::{Value, json};
use std::{
    path::Path,
    process::{Command, Output},
};

#[path = "../../iris-conformance/tests/schema/mod.rs"]
mod schema;

const JOBSHOP: &str = "../../conformance/cases/1.0/spec-examples/README--opening-jobshop";

/// Runs the driver with `args` in `directory`.
fn driver(directory: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .current_dir(directory)
        .args(args)
        .output()
        .unwrap()
}

/// The document that `output` holds with exit status `status`, checked
/// against the schema of its `kind`: `data`, `parse` or `error`.
fn document(output: &Output, status: i32, kind: &str) -> Value {
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    let value = serde_json::from_slice(&output.stdout).unwrap();
    Schemas::load_version("1.0")
        .expectation(kind, &value)
        .unwrap_or_else(|problem| panic!("{problem}: {value}"));
    value
}

/// The operations with the operands that each needs.
const OPERATIONS: [&[&str]; 5] = [
    &["parse", "spec.iris"],
    &["read", "spec.iris", "input.txt"],
    &["read_all", "spec.iris", "input.txt"],
    &["catalog", "spec.iris", "input.txt"],
    &["dzn", "spec.iris", "input.txt"],
];

#[test]
fn every_operation_reads_1_0_by_default() {
    let jobshop = Path::new(env!("CARGO_MANIFEST_DIR")).join(JOBSHOP);
    for (operation, kind) in OPERATIONS
        .into_iter()
        .zip(["parse", "data", "data", "data", ""])
    {
        let mut args = operation.to_vec();
        if args.len() == 3 {
            args[2] = "input.bin";
        }
        let implicit = driver(&jobshop, &args);
        let explicit = driver(&jobshop, &[&args[..], &["--version", "1.0"]].concat());
        assert_eq!(implicit, explicit, "{args:?}");
        assert!(implicit.stderr.is_empty(), "{implicit:?}");
        if kind.is_empty() {
            assert_eq!(implicit.status.code(), Some(0), "{implicit:?}");
            assert!(implicit.stdout.starts_with(b"n = "), "{implicit:?}");
        } else {
            let value = document(&implicit, 0, kind);
            assert_eq!(value["iris"], "1.0", "{args:?}");
        }
    }
}

/// A caller learns that a version is not supported, or that its request is
/// malformed, without having any file.
#[test]
fn requests_are_judged_before_any_file_is_read() {
    let empty = tempfile::tempdir().unwrap();
    for operation in OPERATIONS {
        for version in ["0.1", "9.9", ""] {
            let args = [operation, &["--version", version]].concat();
            let error = document(&driver(empty.path(), &args), 1, "error");
            assert_eq!(error["code"], "E-CALL-VERSION", "{args:?}");
            assert_eq!(error["class"], "caller", "{args:?}");
        }
    }
    let misuse = |args: &[&str]| {
        let output = driver(empty.path(), args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
        assert!(!output.stderr.is_empty(), "{args:?}: {output:?}");
    };
    for args in [
        &[][..],
        &["lex", "spec.iris"],
        &["parse"],
        &["parse", "--version", "1.0"],
        &["read", "spec.iris"],
        &["read", "spec.iris", "--version", "1.0"],
        &["parse", "spec.iris", "input.txt"],
        &["parse", "spec.iris", "--params", r#"{"n":"1"}"#],
    ] {
        misuse(args);
    }
    for operation in OPERATIONS {
        for options in [
            &["--unknown"][..],
            &["extra.txt"],
            &["--version"],
            &["--params"],
            &["--library"],
            &["--version", "1.0", "--version", "1.0"],
            &["--params", "{}", "--params", "{}"],
            &["--params", "[]"],
            &["--params", "not json"],
            &["--params", r#"{"n":1}"#],
            &["--params", r#"{"n":"1","n":"2"}"#],
            &["--format", "dzn"],
            &["--format", "text"],
        ] {
            misuse(&[operation, options].concat());
        }
        if operation[0] != "catalog" {
            misuse(&[operation, &["--format", "json"]].concat());
        }
        if !["read", "dzn"].contains(&operation[0]) {
            misuse(&[operation, &["--selector", r#"{"index":0}"#]].concat());
            continue;
        }
        for selector in [
            "",
            "{}",
            "0",
            r#""a""#,
            r#"{"index":-1}"#,
            r#"{"index":1.0}"#,
            r#"{"index":"1"}"#,
            r#"{"index":9223372036854775808}"#,
            r#"{"key_int":"1"}"#,
            r#"{"key_string":1}"#,
            r#"{"position":1}"#,
            r#"{"index":1,"key_int":1}"#,
        ] {
            misuse(&[operation, &["--selector", selector]].concat());
        }
        let twice = ["--selector", r#"{"index":0}"#].repeat(2);
        misuse(&[operation, &twice].concat());
    }
}

/// A host stop is neither data nor an Iris error: it exits 3 with a stop
/// document that names its kind.
#[test]
fn stops_name_their_kind() {
    let directory = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| std::fs::write(directory.path().join(name), text).unwrap();
    // A file the driver cannot read.
    write("input.txt", "");
    for operation in OPERATIONS {
        let output = driver(directory.path(), operation);
        assert!(stop_message(&output, "io").contains("spec.iris"));
    }
    write("spec.iris", "rows: [9223372036854775807] {}");
    for operation in OPERATIONS {
        let args = [operation, &["--library", "missing.iris"]].concat();
        let output = driver(directory.path(), &args);
        assert!(stop_message(&output, "io").contains("missing.iris"));
    }
    // A request above the finite work limit, for every operation that reads.
    for operation in &OPERATIONS[1..] {
        stop_message(&driver(directory.path(), operation), "resource");
    }
    std::fs::remove_file(directory.path().join("input.txt")).unwrap();
    for operation in &OPERATIONS[1..] {
        let output = driver(directory.path(), operation);
        assert!(stop_message(&output, "io").contains("input.txt"));
    }
    // A reader spec that nests one level deeper than the maximum.
    let blocks = 257;
    write(
        "spec.iris",
        &format!("{}y: int{}\n", "x: {".repeat(blocks), "}".repeat(blocks)),
    );
    write("input.txt", "1\n");
    for operation in OPERATIONS {
        stop_message(&driver(directory.path(), operation), "resource");
    }
}

/// The message of the stop document in `output`, whose kind must be `kind`.
fn stop_message(output: &Output, kind: &str) -> String {
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let message = document["stop"]["message"].as_str().unwrap().to_owned();
    assert!(!message.is_empty(), "{output:?}");
    assert_eq!(
        document,
        json!({"iris": "1.0", "stop": {"kind": kind, "message": message}})
    );
    message
}

/// A driver whose answer cannot be written has no outcome to report.
#[cfg(unix)]
#[test]
fn an_unwritable_answer_exits_three() {
    let jobshop = Path::new(env!("CARGO_MANIFEST_DIR")).join(JOBSHOP);
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = Command::new(env!("CARGO_BIN_EXE_iris-driver"))
        .current_dir(jobshop)
        .args(["read", "spec.iris", "input.bin"])
        .stdout(writer.try_clone().unwrap())
        .stderr(writer)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(3));
}

#[test]
fn whole_file_operations_and_selectors_follow_the_protocol() {
    let directory = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| std::fs::write(directory.path().join(name), text).unwrap();
    write("spec.iris", "instances key name { name: word }");
    write("input.txt", "a b");
    let run = |args: &[&str]| {
        let args = [&[args[0], "spec.iris", "input.txt"], &args[1..]].concat();
        driver(directory.path(), &args)
    };
    let all = document(&run(&["read_all"]), 0, "data");
    assert_eq!(all["data"], json!([{"name": "a"}, {"name": "b"}]));
    let catalog = document(&run(&["catalog", "--format", "json"]), 0, "data");
    assert_eq!(catalog["catalog"][1]["key"]["value"], "b");
    assert_eq!(run(&["catalog"]), run(&["catalog", "--format", "json"]));
    // An index counts from zero, and a key is never an index.
    for selector in [r#"{"index":1}"#, r#"{"key_string":"b"}"#] {
        let selected = document(&run(&["read", "--selector", selector]), 0, "data");
        assert_eq!(selected["data"], json!({"name": "b"}));
        let dzn = run(&["dzn", "--selector", selector]);
        assert_eq!(dzn.status.code(), Some(0), "{dzn:?}");
        assert_eq!(String::from_utf8_lossy(&dzn.stdout), "name = \"b\";\n");
    }
    for operation in ["read", "dzn"] {
        for (selector, code) in [
            (Some(r#"{"key_int":1}"#), "E-CALL-SELECTOR"),
            (Some(r#"{"key_string":"1"}"#), "E-CALL-SELECTION"),
            (Some(r#"{"index":2}"#), "E-CALL-SELECTION"),
            (None, "E-CALL-SELECTION"),
        ] {
            let options = selector.map(|selector| ["--selector", selector]);
            let options = options.as_ref().map_or(&[][..], |options| &options[..]);
            let output = run(&[&[operation], options].concat());
            let error = document(&output, 1, "error");
            assert_eq!(error["code"], code, "{operation} {selector:?}");
            assert_eq!(error["class"], "caller", "{operation} {selector:?}");
        }
    }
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
    // Every document must match its schema, and so must each catalog and
    // error document of the command line.
    let schemas = Schemas::load_version("1.0");
    let mut documents = 0;
    let mut check = |name: &str, kind: &str, bytes: &[u8]| {
        documents += 1;
        let result = serde_json::from_slice(bytes)
            .map_err(|error| error.to_string())
            .and_then(|value| schemas.expectation(kind, &value));
        assert_eq!(result, Ok(()), "{name}: {}", String::from_utf8_lossy(bytes));
    };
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
        match (expected.status.code(), case.operation) {
            (Some(0), Operation::Dzn) => {}
            (Some(0), Operation::Parse) => check(name, "parse", &expected.stdout),
            (Some(0), operation) => {
                check(name, "data", &expected.stdout);
                if operation == Operation::Catalog {
                    check(name, "data", &actual.stdout);
                }
            }
            (Some(1), _) => {
                check(name, "error", &expected.stdout);
                check(name, "error", &actual.stderr);
            }
            _ => {}
        }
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
        "cli parity: cases={}, compared={}, {}, errors={errors}, documents={documents}, skipped={} {skipped:?}",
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

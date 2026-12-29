//! The file operations of `iris read` and `iris list`: selection, read-all,
//! catalogs, parameters, libraries and limits, with their usage errors and
//! error documents.
use gecode_iris_conformance::canonical::{Outcome, OutcomeKind};
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

/// A directory of named files, where `iris` runs so that it names them by
/// their relative paths.
struct Files(tempfile::TempDir);
impl Files {
    fn new(files: &[(&str, &str)]) -> Self {
        let directory = tempfile::tempdir().unwrap();
        for (name, text) in files {
            std::fs::write(directory.path().join(name), text).unwrap();
        }
        Self(directory)
    }
    fn path(&self) -> &Path {
        self.0.path()
    }
    fn iris(&self, args: &[&str]) -> Output {
        self.iris_with_stdin(args, b"")
    }
    fn iris_with_stdin(&self, args: &[&str], input: &[u8]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_iris"))
            .args(args)
            .current_dir(self.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(input);
        child.wait_with_output().unwrap()
    }
}

fn stdout(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout.clone()).unwrap()
}
fn json(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).unwrap()
}
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
/// Checks that `output` failed with an Iris error, exit 1 and nothing on
/// standard output, and returns its error document, which must decode as a
/// canonical 1.0 error.
fn error_document(output: &Output) -> serde_json::Value {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    Outcome::decode(OutcomeKind::Error, &output.stderr, "1.0").unwrap();
    serde_json::from_slice(&output.stderr).unwrap()
}
/// Checks that `output` is a usage error: exit 2, nothing on standard output
/// and a message on standard error.
fn assert_usage_error(output: &Output) {
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(!output.stderr.is_empty(), "{output:?}");
}
/// Checks that `output` failed outside the language: exit 1, text naming
/// `subject` and `option`, and no error document.
fn assert_host_stop(output: &Output, subject: &str, option: &str) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let text = stderr(output);
    assert!(serde_json::from_str::<serde_json::Value>(&text).is_err());
    assert!(text.starts_with(&format!("{subject}: ")), "{text}");
    assert!(text.contains(option), "{text}");
}

const STRING_KEYS: &str = "instances key name { name: word\n  v: int }";
const INT_KEYS: &str = "instances key id { id: int\n  v: int }";

#[test]
fn selection_takes_an_index_or_a_key_typed_by_the_declared_key() {
    let files = Files::new(&[
        ("strings.iris", STRING_KEYS),
        ("ints.iris", INT_KEYS),
        ("strings.txt", "A 1\nB 2\n1 3\n"),
        ("ints.txt", "1111 1\n3333 2\n"),
    ]);
    let read = |args: &[&str]| json(&files.iris(&[&["read", "--json"][..], args].concat()));
    let record = |name: &str, v: i64| serde_json::json!({"name": name, "v": v});
    assert_eq!(
        read(&["strings.iris", "strings.txt", "--index", "1"]),
        record("B", 2)
    );
    assert_eq!(
        read(&["strings.iris", "strings.txt", "--key", "B"]),
        record("B", 2)
    );
    // A digit string is a string key, never an index.
    assert_eq!(
        read(&["strings.iris", "strings.txt", "--key", "1"]),
        record("1", 3)
    );
    assert_eq!(
        read(&["ints.iris", "ints.txt", "--key", "3333"]),
        serde_json::json!({"id": 3333, "v": 2})
    );
    // The selector applies to every input.
    let both = files.iris(&[
        "read",
        "strings.iris",
        "strings.txt",
        "strings.txt",
        "--key",
        "A",
        "--json",
    ]);
    assert_eq!(stdout(&both), "{\"name\":\"A\",\"v\":1}\n".repeat(2));
    for conflict in [
        &["--index", "0", "--key", "A"][..],
        &["--all", "--index", "0"],
        &["--all", "--key", "A"],
        &["--all", "--dzn"],
        &["--index", "-1"],
        &["--index", "one"],
    ] {
        let args = [&["read", "strings.iris", "strings.txt"][..], conflict].concat();
        assert_usage_error(&files.iris(&args));
    }
}

#[test]
fn duplicate_keys_select_by_index_and_list_every_instance() {
    let files = Files::new(&[("keys.iris", STRING_KEYS), ("keys.txt", "A 1\nB 2\nA 3\n")]);
    let ambiguous = files.iris(&["read", "keys.iris", "keys.txt", "--key", "A"]);
    assert_eq!(ambiguous.status.code(), Some(1));
    assert_eq!(
        stderr(&ambiguous),
        "keys.txt: 2 instances have the key \"A\"; select one by index [E-CALL-SELECTION]\n"
    );
    let document = error_document(&files.iris(&[
        "read",
        "keys.iris",
        "keys.txt",
        "--key",
        "A",
        "--error-format",
        "json",
    ]));
    assert_eq!(document["code"], "E-CALL-SELECTION");
    assert_eq!(document["class"], "caller");
    let third = files.iris(&["read", "keys.iris", "keys.txt", "--index", "2", "--json"]);
    assert_eq!(json(&third), serde_json::json!({"name": "A", "v": 3}));
    assert_eq!(
        stdout(&files.iris(&["list", "keys.iris", "keys.txt"])),
        "keys.txt: 3 instances\n  0 \"A\"\n  1 \"B\"\n  2 \"A\"\n"
    );
}

#[test]
fn caller_errors_name_the_input_and_keep_their_documents() {
    let files = Files::new(&[
        ("keys.iris", STRING_KEYS),
        ("ints.iris", INT_KEYS),
        ("plain.iris", "v: int"),
        ("keys.txt", "A 1\nB 2\n"),
        ("ints.txt", "1111 1\n"),
        ("plain.txt", "5"),
    ]);
    let unselected = files.iris(&["read", "keys.iris", "keys.txt"]);
    assert_eq!(
        stderr(&unselected),
        "keys.txt: the file has 2 instances, so a read needs a selector [E-CALL-SELECTION]\n"
    );
    for (args, code) in [
        (&["keys.iris", "keys.txt"][..], "E-CALL-SELECTION"),
        (
            &["keys.iris", "keys.txt", "--index", "2"],
            "E-CALL-SELECTION",
        ),
        (&["keys.iris", "keys.txt", "--key", "C"], "E-CALL-SELECTION"),
        (
            &["plain.iris", "plain.txt", "--key", "A"],
            "E-CALL-SELECTOR",
        ),
        // An int key whose text does not fit 64 bits is a string, which the
        // declared int key refuses.
        (
            &["ints.iris", "ints.txt", "--key", "99999999999999999999"],
            "E-CALL-SELECTOR",
        ),
    ] {
        let args = [&["read"][..], args, &["--error-format", "json"]].concat();
        let document = error_document(&files.iris(&args));
        assert_eq!(document["code"], code, "{args:?}");
        assert_eq!(document["class"], "caller", "{args:?}");
    }
    let unkeyed = files.iris(&["read", "plain.iris", "plain.txt", "--key", "A"]);
    assert_eq!(
        stderr(&unkeyed),
        "plain.txt: the reader spec declares no instance key to select by [E-CALL-SELECTOR]\n"
    );
    // A file without instances has one, at index 0.
    let first = files.iris(&["read", "plain.iris", "plain.txt", "--index", "0", "--json"]);
    assert_eq!(json(&first), serde_json::json!({"v": 5}));
}

#[test]
fn overflow_is_a_usage_error_in_options_and_an_input_error_in_files() {
    let files = Files::new(&[
        ("keys.iris", STRING_KEYS),
        ("keys.txt", "A 1\n"),
        ("decimal.iris", "x: decimal places 1"),
        ("decimal.txt", "36.65\n"),
        ("int.iris", "x: int"),
        ("int.txt", "99999999999999999999\n"),
    ]);
    for option in [
        &["--index", "9223372036854775808"][..],
        &["--max-work", "18446744073709551616"],
        &["--max-file-bytes", "18446744073709551616"],
    ] {
        let args = [&["read", "keys.iris", "keys.txt"][..], option].concat();
        assert_usage_error(&files.iris(&args));
    }
    for (spec, input, message) in [
        (
            "decimal.iris",
            "decimal.txt",
            "decimal.txt:1:1: the decimal has more places than the reader [E-INPUT-OVERFLOW]",
        ),
        (
            "int.iris",
            "int.txt",
            "int.txt:1:1: integer outside the signed 64-bit range [E-INPUT-OVERFLOW]",
        ),
    ] {
        let human = files.iris(&["read", spec, input]);
        assert_eq!(human.status.code(), Some(1));
        assert!(stderr(&human).starts_with(message), "{}", stderr(&human));
        let document =
            error_document(&files.iris(&["read", spec, input, "--error-format", "json"]));
        assert_eq!(document["code"], "E-INPUT-OVERFLOW");
        assert_eq!(document["path"], serde_json::json!(["x"]));
    }
}

#[test]
fn read_all_prints_every_instance_or_the_first_rejection() {
    let files = Files::new(&[
        ("keys.iris", STRING_KEYS),
        ("keys.txt", "A 1\nB 2\n"),
        ("empty.txt", ""),
        (
            "checked.iris",
            "instances { v: int\n  check v > 0 \"positive\" }",
        ),
        ("checked.txt", "1 -2 3 -4"),
    ]);
    let all = |args: &[&str]| files.iris(&[&["read", "--all"][..], args].concat());
    assert_eq!(stdout(&all(&["keys.iris", "empty.txt", "--json"])), "[]\n");
    assert_eq!(
        stdout(&all(&["keys.iris", "keys.txt", "empty.txt", "--json"])),
        "[{\"name\":\"A\",\"v\":1},{\"name\":\"B\",\"v\":2}]\n[]\n"
    );
    assert_eq!(
        stdout(&all(&["keys.iris", "keys.txt"])),
        "keys.txt: 2 instances\n\
         keys.txt instance 0\n  name: string \"A\"\n  v: int 1\n\
         keys.txt instance 1\n  name: string \"B\"\n  v: int 2\n"
    );
    let rejected = all(&["checked.iris", "checked.txt", "--error-format", "json"]);
    let document = error_document(&rejected);
    assert_eq!(document["code"], "E-CHECK-FAILED");
    assert_eq!(document["instance"], 1);
}

#[test]
fn list_prints_a_listing_or_the_catalog_document() {
    let files = Files::new(&[
        (
            "checked.iris",
            "instances { v: int\n  check v > 0 \"positive\" }",
        ),
        ("checked.txt", "1 -2 3 -4"),
    ]);
    assert_eq!(
        stdout(&files.iris(&["list", "checked.iris", "checked.txt"])),
        "checked.txt: 4 instances\n  1 (rejected: positive)\n  3 (rejected: positive)\n"
    );
    let catalog = files.iris(&["list", "checked.iris", "checked.txt", "--json"]);
    let text = stdout(&catalog);
    Outcome::decode(OutcomeKind::Data, text.as_bytes(), "1.0").unwrap();
    let catalog: serde_json::Value = serde_json::from_str(&text).unwrap();
    let rejected: Vec<_> = catalog["catalog"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["rejection"]["code"].as_str())
        .collect();
    assert_eq!(
        rejected,
        [None, Some("E-CHECK-FAILED"), None, Some("E-CHECK-FAILED")]
    );
    assert_usage_error(&files.iris(&["list", "checked.iris", "checked.txt", "--dzn"]));
}

#[test]
fn list_quotes_and_escapes_string_keys() {
    let files = Files::new(&[
        ("text.iris", "instances key k { k: line raw }"),
        ("text.txt", "7\na (rejected: x)\u{1b}[2J\n"),
        ("int.iris", "instances key k { k: int }"),
        ("int.txt", "7"),
    ]);
    assert_eq!(
        stdout(&files.iris(&["list", "text.iris", "text.txt"])),
        "text.txt: 2 instances\n  0 \"7\"\n  1 \"a (rejected: x)\\u{1b}[2J\"\n"
    );
    assert_eq!(
        stdout(&files.iris(&["list", "int.iris", "int.txt"])),
        "int.txt: 1 instance\n  0 7\n"
    );
}

#[test]
fn list_escapes_only_control_characters_in_a_rejection() {
    let files = Files::new(&[
        (
            "checked.iris",
            "instances { v: int\n  check v > 0 \"it's \\\"é\\\" \\\\ \\t\" }",
        ),
        ("checked.txt", "-1"),
    ]);
    assert_eq!(
        stdout(&files.iris(&["list", "checked.iris", "checked.txt"])),
        "checked.txt: 1 instance\n  0 (rejected: it's \"é\" \\ \\t)\n"
    );
}

#[test]
fn truncated_input_fails_every_operation_at_the_same_place() {
    let spec = "instances { n: int\n  xs: [n] int }";
    let input = "2 1 2\n3 1";
    let files = Files::new(&[("t.iris", spec), ("t.txt", input)]);
    let operations: [&[&str]; 3] = [
        &["read", "t.iris", "t.txt", "--index", "0"],
        &["read", "t.iris", "t.txt", "--all"],
        &["list", "t.iris", "t.txt"],
    ];
    for operation in operations {
        for (from_stdin, stdin) in [(false, &b""[..]), (true, input.as_bytes())] {
            let mut args = operation.to_vec();
            if from_stdin {
                args[2] = "-";
            }
            args.extend(["--error-format", "json"]);
            let document = error_document(&files.iris_with_stdin(&args, stdin));
            assert_eq!(document["code"], "E-INPUT-MISSING", "{args:?}");
            assert_eq!(document["path"], serde_json::json!(["xs", 1]), "{args:?}");
            assert_eq!(document["instance"], 1, "{args:?}");
            assert_eq!(document["input_span"]["start"], 9, "{args:?}");
            let human = files.iris_with_stdin(&args[..args.len() - 2], stdin);
            let name = if from_stdin { "<stdin>" } else { "t.txt" };
            assert!(
                stderr(&human).starts_with(&format!(
                    "{name}:2:4: expected an integer [E-INPUT-MISSING]"
                )),
                "{}",
                stderr(&human)
            );
        }
    }
}

#[test]
fn dzn_renders_the_selected_instance() {
    let files = Files::new(&[("keys.iris", STRING_KEYS), ("keys.txt", "A 1\nB 2\n")]);
    let dzn = files.iris(&["read", "keys.iris", "keys.txt", "--key", "B", "--dzn"]);
    assert_eq!(stdout(&dzn), "name = \"B\";\nv = 2;\n");
}

#[test]
fn parameters_are_exact_strings_given_once() {
    let files = Files::new(&[("p.iris", "param tag: word\nt = tag\n"), ("empty.txt", "")]);
    let read = |args: &[&str]| files.iris(&[&["read", "p.iris", "empty.txt"][..], args].concat());
    // The value is everything after the first =.
    assert_eq!(
        json(&read(&["--param", "tag=a=b", "--json"])),
        serde_json::json!({"t": "a=b"})
    );
    for (args, message) in [
        (
            &["--param", "tag="][..],
            "the argument does not fit the parameter",
        ),
        (&[], "the parameter needs an argument"),
        (
            &["--param", "tag=a", "--param", "nope=1"],
            "the spec has no parameter 'nope'",
        ),
    ] {
        let args = [args, &["--error-format", "json"]].concat();
        let document = error_document(&read(&args));
        assert_eq!(document["code"], "E-CALL-PARAMETER", "{args:?}");
        assert_eq!(document["message"], message, "{args:?}");
    }
    // A repeated name is refused before any file is read.
    let repeated = files.iris(&[
        "read",
        "missing.iris",
        "missing.txt",
        "--param",
        "tag=a",
        "--param",
        "tag=b",
    ]);
    assert_usage_error(&repeated);
    assert_eq!(
        stderr(&repeated),
        "iris read: the parameter 'tag' is given more than once\n"
    );
    let listed = files.iris(&[
        "list",
        "p.iris",
        "empty.txt",
        "--param",
        "tag=a",
        "--param",
        "tag=a",
    ]);
    assert_usage_error(&listed);
    for malformed in ["tag", "=a"] {
        assert_usage_error(&read(&["--param", malformed]));
    }
}

#[test]
fn libraries_register_in_order_for_every_command() {
    let files = Files::new(&[
        ("r.iris", "n: 0..Shop.max_jobs\nxs: [n] int"),
        ("r.txt", "2 7 8"),
        ("shop.iris", "library Shop\nlet max_jobs = 3\n"),
        ("again.iris", "library Shop\nlet max_jobs = 9\n"),
        ("bad.iris", "library Shop\nlet max_jobs = jobs\n"),
    ]);
    let with = |args: &[&str], libraries: &[&str]| {
        let mut args = args.to_vec();
        for library in libraries {
            args.extend(["--library", library]);
        }
        files.iris(&args)
    };
    let read = ["read", "r.iris", "r.txt", "--json"];
    assert_eq!(
        json(&with(&read, &["shop.iris"])),
        serde_json::json!({"n": 2, "xs": [7, 8]})
    );
    assert_eq!(
        stdout(&with(&["check", "r.iris"], &["shop.iris"])),
        "r.iris: ok\n"
    );
    assert_eq!(
        stdout(&with(&["list", "r.iris", "r.txt"], &["shop.iris"])),
        "r.txt: 1 instance\n"
    );
    for generate in [
        &["gen", "--lang", "rust", "r.iris"][..],
        &["gen", "builder", "--lang", "rust", "r.iris"],
    ] {
        assert!(!stdout(&with(generate, &["shop.iris"])).is_empty());
        let unresolved = with(generate, &[]);
        assert_eq!(unresolved.status.code(), Some(1), "{generate:?}");
        assert!(stderr(&unresolved).contains("[E-SOURCE-LIBRARY]"));
    }
    // A later library of the same namespace is refused at its own name.
    let twice = with(&["read", "r.iris", "r.txt"], &["shop.iris", "again.iris"]);
    assert_eq!(
        stderr(&twice),
        "again.iris:1:9: an earlier library has this namespace [E-SOURCE-LIBRARY]\n\
         1 | library Shop\n  |         ^\n"
    );
    let document = error_document(&with(
        &["check", "r.iris", "--error-format", "json"],
        &["shop.iris", "again.iris"],
    ));
    assert_eq!(document["code"], "E-SOURCE-LIBRARY");
    let syntax = with(&["read", "r.iris", "r.txt"], &["bad.iris"]);
    assert_eq!(syntax.status.code(), Some(1));
    assert_eq!(
        stderr(&syntax),
        "bad.iris:2:16: expected a literal [E-LIBRARY-SYNTAX]\n\
         2 | let max_jobs = jobs\n  |                ^\n"
    );
    let document = error_document(&with(
        &["read", "r.iris", "r.txt", "--error-format", "json"],
        &["bad.iris"],
    ));
    assert_eq!(document["code"], "E-LIBRARY-SYNTAX");
    for unreadable in ["missing.iris", "."] {
        let output = with(&["read", "r.iris", "r.txt"], &[unreadable]);
        assert_eq!(output.status.code(), Some(1));
        assert!(stderr(&output).starts_with(&format!("{unreadable}: ")));
    }
    let from_stdin = files.iris_with_stdin(
        &["read", "r.iris", "r.txt", "--json", "--library", "-"],
        b"library Shop\nlet max_jobs = 3\n",
    );
    assert_eq!(json(&from_stdin), serde_json::json!({"n": 2, "xs": [7, 8]}));
    for operands in [&["-", "r.txt"][..], &["r.iris", "-"]] {
        let args = [&["read"][..], operands, &["--library", "-"]].concat();
        assert_usage_error(&files.iris(&args));
    }
}

#[test]
fn limits_are_finite_by_default_and_can_be_raised() {
    let files = Files::new(&[
        ("huge.iris", "rows: [9223372036854775807] {}"),
        ("empty.txt", ""),
        ("small.iris", "n: int\nxs: [n] int"),
        ("small.txt", "3 1 2 3"),
    ]);
    for format in ["human", "json"] {
        let output = files.iris(&["read", "huge.iris", "empty.txt", "--error-format", format]);
        assert_host_stop(&output, "empty.txt", "--max-work");
        assert_eq!(
            stderr(&output),
            "empty.txt: stopped at the work limit of 10000000 units (raise it with --max-work)\n"
        );
    }
    assert_host_stop(
        &files.iris(&["list", "huge.iris", "empty.txt"]),
        "empty.txt",
        "--max-work",
    );
    let small =
        |args: &[&str]| files.iris(&[&["read", "small.iris", "small.txt"][..], args].concat());
    assert_host_stop(&small(&["--max-work", "1"]), "small.txt", "--max-work");
    assert_host_stop(
        &small(&["--max-work", "1", "--dzn"]),
        "small.txt",
        "--max-work",
    );
    assert_eq!(
        json(&small(&["--max-work", "1000", "--json"])),
        serde_json::json!({"n": 3, "xs": [1, 2, 3]})
    );
    assert_host_stop(
        &small(&["--max-file-bytes", "4"]),
        "small.iris",
        "--max-file-bytes",
    );
    let piped = files.iris_with_stdin(
        &["read", "-", "small.txt", "--max-file-bytes", "17"],
        b"n: int\nxs: [n] int",
    );
    assert_host_stop(&piped, "<stdin>", "--max-file-bytes");
    // The limit is inclusive: the spec has 18 bytes.
    assert_eq!(
        stdout(&small(&["--max-file-bytes", "18", "--json"])),
        "{\"n\":3,\"xs\":[1,2,3]}\n"
    );
    for option in [&["--max-work", "0"][..], &["--max-file-bytes", "0"]] {
        assert_usage_error(&small(option));
    }
    let help = stdout(&files.iris(&["read", "--help"]));
    assert!(help.contains("[default: 10000000]") && help.contains("[default: 67108864]"));
}

#[test]
fn nesting_beyond_the_maximum_stops_every_command_at_its_place() {
    let blocks = 257;
    let deep = format!("{}y: int{}", "x: {".repeat(blocks), "}".repeat(blocks));
    let files = Files::new(&[("deep.iris", &deep), ("one.txt", "1")]);
    // The stop is at the type inside the 257th block.
    let expected = format!(
        "deep.iris:1:{}: readers and expressions are nested too deeply for this implementation\n",
        "x: {".len() * blocks + "y: ".len() + 1
    );
    for format in ["human", "json"] {
        for args in [
            &["check", "deep.iris"][..],
            &["read", "deep.iris", "one.txt"],
            &["list", "deep.iris", "one.txt"],
        ] {
            let output = files.iris(&[args, &["--error-format", format]].concat());
            assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
            assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
            assert_eq!(stderr(&output), expected, "{args:?}");
        }
    }
}

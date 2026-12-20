//! Complete small inventories, and the repository ledger of the 0.1 corpus.
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gecode_iris_conformance::conversion::converted_files;
use gecode_iris_conformance::ledger::{Options, check};

const DIFFERENCE: &str =
    "spec/1.0/appendix-a-from-0.1.md#read-fields-compute-fields-bind-local-calculations";
const DECISION: &str = "docs/adr/0020-conformance-cases-and-error-codes-across-versions.md#3-the-10-suite-is-built-from-a-ledger-of-the-01-suite";

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn integer_case(root: &Path, id: &str) {
    write(root, &format!("{id}/spec.iris"), "x: int\ny: int\n");
    write(
        root,
        &format!("{id}/input.txt"),
        "+007\t-9223372036854775808\n",
    );
    write(
        root,
        &format!("{id}/expected.json"),
        r#"{"iris":"0.1","entries":[{"name":"x","type":"int","depth":0,"value":7},{"name":"y","type":"int","depth":0,"value":-9223372036854775808}]}"#,
    );
}

struct Fixture {
    _scratch: tempfile::TempDir,
    options: Options,
    ledger: String,
}

impl Fixture {
    fn new() -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let source = root.join("0.1");
        let target = root.join("1.0");
        let formats = root.join("formats");
        for path in [&source, &formats] {
            write(path, "suite.toml", "language = '0.1'\nversion = '0.1.0'\n");
        }
        write(
            &target,
            "suite.toml",
            "language = '1.0'\nversion = '1.0.0-draft.1'\n",
        );
        for id in [
            "read/converted",
            "read/rewritten",
            "read/retired",
            "spec-examples/one",
            "spec-examples/two",
        ] {
            integer_case(&source, id);
        }
        integer_case(&formats, "tiny/cases/one");
        for (from, id, to) in [
            (
                source.join("read/converted"),
                "read/converted",
                "read/carried",
            ),
            (
                source.join("read/rewritten"),
                "read/rewritten",
                "read/replaced",
            ),
            (
                formats.join("tiny/cases/one"),
                "formats/tiny/one",
                "formats/tiny/one",
            ),
        ] {
            for (file, contents) in converted_files(&from, id).unwrap() {
                write(&target.join(to), &file, &contents);
            }
        }
        // Rewrite an old output field with 1.0's local let. This is precisely
        // the appendix entry linked by change, rather than a made-up result.
        write(
            &source,
            "read/rewritten/spec.iris",
            "x: int\ny: int\nlet total=x+y\n",
        );
        write(&source, "read/rewritten/input.txt", "1 2\n");
        write(
            &source,
            "read/rewritten/expected.json",
            r#"{"iris":"0.1","entries":[{"name":"x","type":"int","depth":0,"value":1},{"name":"y","type":"int","depth":0,"value":2},{"name":"total","type":"int","depth":0,"value":3}]}"#,
        );
        write(
            &target,
            "read/replaced/spec.iris",
            "x: int\ny: int\nlet total=x+y\n",
        );
        write(&target, "read/replaced/input.txt", "1 2\n");
        write(
            &target,
            "read/replaced/expected.json",
            r#"{"iris":"1.0","schema":{"record":[["x","int"],["y","int"]]},"data":{"x":1,"y":2}}"#,
        );
        let metadata = fs::read_to_string(target.join("read/replaced/case.toml")).unwrap();
        write(
            &target,
            "read/replaced/case.toml",
            &format!("{metadata}change = '{DIFFERENCE}'\n"),
        );
        // A new 1.0 example has no carried_from at all.
        write(&target, "spec-examples/new/spec.iris", "x = true\n");
        write(&target, "spec-examples/new/input.txt", "");
        write(
            &target,
            "spec-examples/new/expected.json",
            r#"{"iris":"1.0","schema":{"record":[["x","bool"]]},"data":{"x":true}}"#,
        );
        let ledger = format!(
            r#"
[[case]]
source = 'read/converted'
disposition = 'converted'
[[case]]
source = 'read/rewritten'
disposition = 'rewritten'
[[case]]
source = 'formats/tiny/one'
disposition = 'converted'
[[case]]
source = 'read/retired'
disposition = 'retired'
reason = 'Fixture: this coverage is deliberately retired.'
decision = '{DECISION}'
[[retired_group]]
source = 'spec-examples'
reason = 'The 1.0 Specification supplies its own examples.'
decision = '{DECISION}'
"#
        );
        write(&target, "from-0.1.toml", &ledger);
        Self {
            options: Options {
                source,
                target,
                source_formats: Some(formats),
                target_formats: None,
                repository: Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
            },
            _scratch: scratch,
            ledger,
        }
    }

    fn reject(&self, expected: &str) {
        let error = check(&self.options).unwrap_err();
        assert!(
            error.contains(expected),
            "expected {expected:?}, got {error:?}"
        );
    }
}

#[test]
fn complete_accounting_includes_formats_and_grouped_examples() {
    let fixture = Fixture::new();
    assert_eq!(
        check(&fixture.options).unwrap(),
        "Ledger: sources=6 converted=2 rewritten=1 retired=3 targets=4 new=1\n"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_iris-conformance"))
        .arg("check-ledger")
        .arg(&fixture.options.source)
        .arg(&fixture.options.target)
        .arg("--source-formats")
        .arg(fixture.options.source_formats.as_ref().unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        check(&fixture.options).unwrap()
    );
    let source_roots = [
        fixture.options.source.clone(),
        fixture.options.source_formats.clone().unwrap(),
    ];
    let old_grammar = gecode_iris_conformance::grammar::check_grammar(&source_roots).unwrap();
    assert!(old_grammar.failures.is_empty(), "{}", old_grammar.render());
    let new_grammar = gecode_iris_conformance::grammar::check_grammar_for_version(
        std::slice::from_ref(&fixture.options.target),
        "1.0",
        None,
    )
    .unwrap();
    assert!(new_grammar.failures.is_empty(), "{}", new_grammar.render());

    // An archive uses the same identities after materializing format symlinks.
    let archived = fixture.options.source.join("formats/tiny/one");
    fs::create_dir_all(&archived).unwrap();
    for entry in fs::read_dir(
        fixture
            .options
            .source_formats
            .as_ref()
            .unwrap()
            .join("tiny/cases/one"),
    )
    .unwrap()
    {
        let entry = entry.unwrap();
        fs::copy(entry.path(), archived.join(entry.file_name())).unwrap();
    }
    let mut options = fixture.options;
    options.source_formats = None;
    assert!(check(&options).is_ok());

    // A live target format root is accounted for too, with its own 1.0 manifest.
    let live = options.target.parent().unwrap().join("new-formats");
    fs::create_dir_all(live.join("tiny/cases")).unwrap();
    fs::rename(
        options.target.join("formats/tiny/one"),
        live.join("tiny/cases/one"),
    )
    .unwrap();
    write(
        &live,
        "suite.toml",
        "language = '1.0'\nversion = '1.0.0-draft.1'\n",
    );
    options.target_formats = Some(live);
    assert!(check(&options).is_ok());
}

#[test]
fn broken_accounting_is_rejected_in_both_directions() {
    for (before, after, error) in [
        (
            "source = 'read/converted'",
            "source = 'read/missing'",
            "does not exist",
        ),
        (
            "source = 'read/rewritten'",
            "source = 'read/converted'",
            "duplicate ledger",
        ),
        (
            "[[case]]\nsource = 'formats/tiny/one'\ndisposition = 'converted'",
            "",
            "missing ledger source \"formats/tiny/one\"",
        ),
        (
            "reason = 'Fixture: this coverage is deliberately retired.'",
            "reason = ' '",
            "reason must be nonempty",
        ),
        (
            "disposition = 'retired'",
            "disposition = 'converted'",
            "unknown field",
        ),
        (DECISION, "docs/adr/missing.md", "missing.md"),
        (
            "source = 'spec-examples'",
            "source = 'read'",
            "only spec-examples",
        ),
    ] {
        let fixture = Fixture::new();
        write(
            &fixture.options.target,
            "from-0.1.toml",
            &fixture.ledger.replace(before, after),
        );
        fixture.reject(error);
    }
    for (file, before, after, error) in [
        (
            "read/carried/case.toml",
            "read/converted",
            "read/missing",
            "carried_from source",
        ),
        (
            "formats/tiny/one/case.toml",
            "formats/tiny/one",
            "read/converted",
            "duplicate carried_from",
        ),
        (
            "read/carried/case.toml",
            "read/converted",
            "read/retired",
            "no carried target",
        ),
        (
            "read/replaced/case.toml",
            DIFFERENCE,
            "spec/1.0/appendix-a-from-0.1.md#missing",
            "dangling heading",
        ),
        (
            "read/replaced/case.toml",
            DIFFERENCE,
            "spec/1.0/reading.md#source",
            "change must link",
        ),
        (
            "read/carried/spec.iris",
            "x: int",
            "x: 0..",
            "converted source",
        ),
    ] {
        let fixture = Fixture::new();
        let original = fs::read_to_string(fixture.options.target.join(file)).unwrap();
        write(
            &fixture.options.target,
            file,
            &original.replace(before, after),
        );
        fixture.reject(error);
    }
    let fixture = Fixture::new();
    fs::remove_dir_all(fixture.options.target.join("read/carried")).unwrap();
    fixture.reject("no carried target");
    let fixture = Fixture::new();
    let path = fixture.options.target.join("read/carried/case.toml");
    let original = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{original}change = '{DIFFERENCE}'\n")).unwrap();
    fixture.reject("converted source");
    // Merely labelling an identical conversion as rewritten is also wrong.
    write(
        &fixture.options.target,
        "from-0.1.toml",
        &fixture
            .ledger
            .replacen("disposition = 'converted'", "disposition = 'rewritten'", 1),
    );
    fixture.reject("must differ from conversion");

    let fixture = Fixture::new();
    let group_start = fixture.ledger.find("[[retired_group]]").unwrap();
    write(
        &fixture.options.target,
        "from-0.1.toml",
        &fixture.ledger[..group_start],
    );
    fixture.reject("must be retired as a group");
    write(
        &fixture.options.target,
        "from-0.1.toml",
        &format!("{}\n{}", fixture.ledger, &fixture.ledger[group_start..]),
    );
    fixture.reject("duplicate spec-examples");
    write(
        &fixture.options.target,
        "from-0.1.toml",
        &format!(
            "{}\n[[case]]\nsource = 'spec-examples/one'\ndisposition = 'retired'\nreason = 'Redundant entry'\ndecision = '{DECISION}'\n",
            fixture.ledger
        ),
    );
    fixture.reject("in retired group");

    // Keep every original link, then add a target for an individually or
    // collectively retired source: these exercise the reverse direction.
    for source in ["read/retired", "spec-examples/one"] {
        let fixture = Fixture::new();
        write(
            &fixture.options.target,
            "spec-examples/new/case.toml",
            &format!("carried_from = '{source}'\n"),
        );
        fixture.reject("has a carried target");
    }
    let fixture = Fixture::new();
    write(&fixture.options.target, "read/carried/case.toml", "");
    fixture.reject("no carried target");
    let fixture = Fixture::new();
    write(
        &fixture.options.target,
        "spec-examples/new/case.toml",
        &format!("change = '{DIFFERENCE}'\n"),
    );
    fixture.reject("change requires carried_from");
    let fixture = Fixture::new();
    let path = fixture.options.target.join("read/replaced/case.toml");
    let metadata = fs::read_to_string(&path).unwrap();
    fs::write(
        path,
        metadata
            .lines()
            .filter(|line| !line.starts_with("change"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .unwrap();
    fixture.reject("needs a change");
}

#[test]
fn conversion_is_deterministic_and_refuses_changed_or_unknown_meanings() {
    let fixture = Fixture::new();
    let source = fixture.options.source.join("read/converted");
    let converted = converted_files(&source, "read/converted").unwrap();
    assert_eq!(
        converted,
        converted_files(&source, "read/converted").unwrap()
    );
    assert_eq!(
        converted["spec.iris"],
        fs::read_to_string(source.join("spec.iris")).unwrap()
    );
    assert_eq!(
        converted["input.txt"],
        fs::read_to_string(source.join("input.txt")).unwrap()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_iris-conformance"))
        .arg("convert-case")
        .arg(&source)
        .args(["--carried-from", "read/converted"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<std::collections::BTreeMap<String, String>>(&output.stdout)
            .unwrap(),
        converted
    );
    for spec in [
        "x: int\nlet y=x\n",
        "x[2]: int\n",
        "x: float\n",
        "x: int\nx: int\n",
        "format: int\n",
        "matrix: int\n",
        "x: int\u{b}\n",
        "x: int check x>0\n",
    ] {
        write(&source, "spec.iris", spec);
        assert!(
            converted_files(&source, "read/converted").is_err(),
            "{spec}"
        );
    }
    write(&source, "spec.iris", &converted["spec.iris"]);
    for input in [
        "7suffix -1\n",
        "7 -1\r",
        "7 -1\u{85}",
        "7 -9223372036854775809",
        "7",
        "7 -9223372036854775808 9",
    ] {
        write(&source, "input.txt", input);
        assert!(
            converted_files(&source, "read/converted").is_err(),
            "{input:?}"
        );
    }
    write(&source, "input.txt", &converted["input.txt"]);
    write(&source, "params.json", "{}");
    assert!(converted_files(&source, "read/converted").is_err());
    assert!(!source.join("from-0.1.toml").exists());
}

/// The revision whose `formats/` holds the 0.1 format cases.
const SAVED: &str = "e32d9f308c9593116505843ef1f3cb432250cd56";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn git(arguments: &[&str]) -> std::process::Output {
    Command::new("git")
        .arg("-C")
        .arg(repository())
        .args(arguments)
        .output()
        .expect("git runs")
}

/// Write the saved revision's `formats/` below `root`, as `git archive`
/// would, but with each symbolic link replaced by the file it names.
fn saved_formats(root: &Path) {
    let listing = git(&["ls-tree", "-r", "-z", SAVED, "--", "formats"]);
    assert!(listing.status.success(), "{listing:?}");
    let mut entries = BTreeMap::new();
    for entry in listing
        .stdout
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
    {
        let entry = std::str::from_utf8(entry).unwrap();
        let (meta, path) = entry.split_once('\t').unwrap();
        let fields: Vec<&str> = meta.split(' ').collect();
        entries.insert(
            path.to_owned(),
            (fields[0] == "120000", fields[2].to_owned()),
        );
    }
    let mut batch = Command::new("git")
        .arg("-C")
        .arg(repository())
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let names: String = entries
        .values()
        .map(|(_, object)| format!("{object}\n"))
        .collect();
    batch
        .stdin
        .take()
        .unwrap()
        .write_all(names.as_bytes())
        .unwrap();
    let output = batch.wait_with_output().unwrap();
    assert!(output.status.success());
    let mut blobs = BTreeMap::new();
    let mut rest = &output.stdout[..];
    while !rest.is_empty() {
        let header_end = rest.iter().position(|byte| *byte == b'\n').unwrap();
        let header = std::str::from_utf8(&rest[..header_end]).unwrap();
        let mut fields = header.split(' ');
        let object = fields.next().unwrap().to_owned();
        let size: usize = fields.nth(1).unwrap().parse().unwrap();
        let start = header_end + 1;
        blobs.insert(object, rest[start..start + size].to_vec());
        rest = &rest[start + size + 1..];
    }
    for (path, (link, object)) in &entries {
        let mut bytes = &blobs[object];
        if *link {
            let target = Path::new(path)
                .parent()
                .unwrap()
                .join(std::str::from_utf8(bytes).unwrap());
            let mut parts: Vec<String> = Vec::new();
            for component in target.components() {
                match component {
                    std::path::Component::ParentDir => {
                        parts.pop();
                    }
                    component => parts.push(component.as_os_str().to_str().unwrap().to_owned()),
                }
            }
            let (_, object) = &entries[&parts.join("/")];
            bytes = &blobs[object];
        }
        write_bytes(root, path, bytes);
    }
}

fn write_bytes(root: &Path, file: &str, bytes: &[u8]) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn repository_ledger_accounts_for_every_case() {
    let present = git(&["cat-file", "-e", &format!("{SAVED}^{{commit}}")]);
    assert!(
        present.status.success(),
        "the saved revision is missing; run git fetch --depth=1 origin {SAVED}"
    );
    let frozen = git(&[
        "diff",
        "--quiet",
        SAVED,
        "HEAD",
        "--",
        "conformance/cases/0.1",
        "spec/0.1",
    ]);
    assert!(
        frozen.status.success(),
        "conformance/cases/0.1 or spec/0.1 differs from {SAVED}"
    );
    let scratch = tempfile::tempdir().unwrap();
    saved_formats(scratch.path());
    let root = repository();
    let summary = check(&Options {
        source: root.join("conformance/cases/0.1"),
        target: root.join("conformance/cases/1.0"),
        source_formats: Some(scratch.path().join("formats")),
        target_formats: Some(root.join("formats")),
        repository: root.clone(),
    })
    .unwrap_or_else(|error| panic!("{error}"));
    print!("{summary}");
    let count = |name: &str| -> usize {
        summary
            .split_whitespace()
            .find_map(|field| field.strip_prefix(&format!("{name}=")))
            .unwrap()
            .parse()
            .unwrap()
    };
    assert_eq!(count("sources"), 971);
    assert_eq!(
        count("converted") + count("rewritten") + count("retired"),
        971
    );
}

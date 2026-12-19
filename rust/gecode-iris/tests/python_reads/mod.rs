//! What the Python round trip and the Python view check share: the reads of
//! a spec's cases, the Python that reads them and compares handles with
//! untyped access, and how a Python run reports.
use gecode_iris_conformance::case::{Case, Operation};
use std::process::{Command, Stdio};

/// Python that reads the cases of a manifest entry and compares each handle
/// with untyped access. `compare(spec, reads, pairs, title)` prints a `DIFF`
/// line for each difference and returns the number of entries compared.
pub const HELPERS: &str = r#"import pathlib

import gecode_iris as iris


def describe(value):
    if value is None:
        return "absent"
    if isinstance(value, list):
        return [describe(item) for item in value]
    if isinstance(value, iris.Record):
        return ("record", iris.tag(value), iris.to_python(value))
    if isinstance(value, iris.Matrix):
        return ("matrix", value.shape, value.to_list())
    return repr(value)


def untyped(value, path):
    """The value at `path` below `value`, each array a list; a field that
    the selected arm lacks is absent."""
    if value is None:
        return "absent"
    if isinstance(value, iris.Array):
        return [untyped(item, path) for item in value]
    if not path:
        return describe(value)
    if path[0] not in value:
        return "absent"
    return untyped(value[path[0]], path[1:])


def instances(spec, read):
    """The data of a read, or none when it fails."""
    source = pathlib.Path(read["input"]).read_bytes()
    options = {"params": read["params"], "max_work": 10_000_000}
    try:
        if read["operation"] == "read_all":
            return list(spec.read_all(source, **options))
        selector = read["selector"] or {}
        if "index" in selector:
            options["index"] = selector["index"]
        for key in ("key_int", "key_string"):
            if key in selector:
                options["key"] = selector[key]
        return [spec.read(source, **options)]
    except iris.Error:
        return []


def compare(spec, reads, pairs, title):
    """Read each case and compare what every named handle gives with
    untyped access; return the number of entries compared."""
    entries = 0
    for read in reads:
        for data in instances(spec, read):
            for key, handle in pairs:
                try:
                    typed = describe(data[handle])
                except Exception as error:  # noqa: BLE001
                    typed = f"{type(error).__name__}: {error}"
                expected = untyped(data, handle.path)
                if typed != expected:
                    print(f"DIFF {title}.{key} on {read['input']}: {typed!r} != {expected!r}")
                entries += 1
    return entries
"#;

/// The reads of `cases` that can give data, as the runner takes them.
pub fn reads(cases: &[Case]) -> Vec<serde_json::Value> {
    cases
        .iter()
        .filter(|case| {
            matches!(
                case.operation,
                Operation::Read | Operation::ReadAll | Operation::Dzn
            )
        })
        .filter_map(|case| {
            let input = case.input.as_ref()?;
            let params: serde_json::Value =
                serde_json::from_str(case.params.as_deref().unwrap_or("{}")).unwrap();
            let operation = if case.operation == Operation::ReadAll {
                "read_all"
            } else {
                "read"
            };
            Some(serde_json::json!({
                "input": input,
                "params": params,
                "operation": operation,
                "selector": case.selector,
            }))
        })
        .collect()
}

/// The number that a runner's last `ENTRIES` line gives, and the text of
/// each `DIFF` line.
pub fn report(stdout: &str) -> (usize, Vec<String>) {
    let mut entries = None;
    let mut differences = Vec::new();
    for line in stdout.lines() {
        if let Some(count) = line.strip_prefix("ENTRIES ") {
            entries = Some(count.parse().unwrap());
        } else if let Some(difference) = line.strip_prefix("DIFF ") {
            differences.push(difference.to_owned());
        }
    }
    (entries.expect("the runner finished"), differences)
}

/// Run `command` and return its standard output; fail with both outputs
/// unless it succeeds.
pub fn expect_success(mut command: Command, name: &str) -> String {
    let output = command
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "{name} failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
}

//! The handles that `iris gen --lang rust`, builder programs and `iris!`
//! declare, checked against every successful read of the 1.0 cases: each
//! handle's value type and depth are what the data has, and a required
//! handle has a value at every position.
mod round_trip;

use gecode_iris::{Params, Spec};
use gecode_iris_cli::{check_spec, check_spec_with_libraries};
use gecode_iris_gen::program::Value;
use gecode_iris_gen::view::{HandleSpec, handles, view};
use round_trip::{corpus, judge, outcome, unsound};

#[test]
fn every_handle_reads_every_successful_case() {
    let (mut reads, mut checked) = (0, 0);
    let mut failures = Vec::new();
    for spec in corpus() {
        let Some(libraries) = spec.libraries() else {
            continue;
        };
        let origin = spec.path.to_string_lossy();
        let Ok(analysed) = check_spec_with_libraries(&spec.bytes, &origin, &libraries) else {
            continue;
        };
        let specs = handles(view(&analysed.analysis).unwrap().schema);
        let parsed = Spec::parse_with_libraries(&spec.bytes, &origin, &libraries).unwrap();
        for case in &spec.cases {
            let (actual, data) = outcome(&parsed, case);
            // The original spec gives what the case expects, so the reads are
            // the ones the suite checks.
            for difference in judge(case, &actual) {
                failures.push(format!("{}: {difference}", case.display_path));
            }
            for data in data {
                reads += 1;
                for handle in &specs {
                    checked += 1;
                    if let Some(failure) = unsound(&data, handle) {
                        failures.push(format!("{}: {failure}", case.display_path));
                    }
                }
            }
        }
    }
    println!("View soundness: {reads} reads, {checked} handle checks");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(reads >= 100, "too few successful reads: {reads}");
}

/// A handle that claims more than the data has is caught, so the check
/// above would see a wrong presence, depth, value type or path.
#[test]
fn the_check_finds_a_wrong_handle() {
    let source = b"n: int\nxs: [n] { a: int }\nsections until eof {\n  optional w: \"W\" word\n}";
    let checked = check_spec(source, "x").unwrap();
    let specs = handles(view(&checked.analysis).unwrap().schema);
    let spec = Spec::parse(source, "x").unwrap();
    let data = spec.read(b"1 5", "input", &Params::new()).unwrap();
    for handle in &specs {
        assert_eq!(unsound(&data, handle), None, "{handle:?}");
    }
    let named = |name: &str| specs.iter().find(|handle| handle.name == name).unwrap();
    let wrong = |name: &str, change: fn(&mut HandleSpec)| {
        let mut handle = named(name).clone();
        change(&mut handle);
        unsound(&data, &handle)
    };
    assert!(named("w").maybe);
    assert!(wrong("w", |handle| handle.maybe = false).is_some());
    assert!(wrong("xs_a", |handle| handle.depth = Some(0)).is_some());
    assert!(wrong("xs_a", |handle| handle.value = Value::Str).is_some());
    assert!(wrong("xs_a", |handle| handle.path[1] = "b".into()).is_some());
}

//! The running example of `docs/builders.md`: the job shop format of the
//! Specification, built with the Rust builder. The built spec prints the text
//! of the conformance cases, reads them as that text does, and has the handles
//! of a generated view.
use gecode_iris::build::{
    D0, D2, Field, Int, Maybe, SpecBuilder, Str, distinct, lit, pattern, range, until, word,
};
use gecode_iris::{Data, Error, Failure, Params, Spec};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// What `iris gen builder --lang rust` prints for the opening job shop.
#[allow(dead_code)]
#[path = "../../iris-cli/tests/fixtures/jobshop-builder.rs"]
mod opening_builder;

/// What `iris gen --lang rust` prints for the opening job shop.
#[path = "../../iris-cli/tests/fixtures/jobshop-view.rs"]
mod opening_view;

/// The line of the check that a duplicate machine fails.
const DISTINCT_LINE: u32 = 57;

/// The lines of the generated opening builder that read a duration and check
/// the machines of a job.
const OPENING_DURATION_LINE: u32 = 19;
const OPENING_DISTINCT_LINE: u32 = 22;

struct Jobshop {
    spec: Spec,
    name: Field<Str, D0, Maybe>,
    n_jobs: Field<Int>,
    n_machines: Field<Int>,
    machine: Field<Int, D2>,
    duration: Field<Int, D2>,
}

fn jobshop() -> Jobshop {
    let b = SpecBuilder::new();
    b.comment(&["#", "+++"]);
    b.ignore_blank_lines();
    let (name, n_jobs, n_machines, machine, duration) = b.instances(|i| {
        let n_jobs = i.capture("n_jobs", range(lit(1)..));
        let n_machines = i.capture("n_machines", range(lit(1)..));
        let header = i.sections(until(pattern!("{n_jobs} {n_machines}")));
        let name = header
            .skip_other()
            .arms(|a| a.arm("name", &["instance"]).optional().read(word()));
        let (_, (machine, duration)) = i.field("jobs").each(n_jobs).line().block(|job| {
            let (_, (machine, duration)) = job.field("steps").each(n_machines).block(|step| {
                let machine = step.field("machine").read(range(lit(0)..lit(n_machines)));
                let duration = step.field("duration").read(range(lit(0)..));
                (machine, duration)
            });
            job.check(distinct(machine), "a job uses a machine twice");
            (machine, duration)
        });
        i.key(name);
        (name, n_jobs, n_machines, machine, duration)
    });
    let spec = b.build().unwrap_or_else(|error| {
        panic!("{error}\n{}", error.text().unwrap_or_default());
    });
    Jobshop {
        spec,
        name,
        n_jobs,
        n_machines,
        machine,
        duration,
    }
}

fn case_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/1.0")
        .join(name)
}

fn language_error(result: Result<Data, Failure>) -> Error {
    match result {
        Err(Failure::Language(error)) => error,
        other => panic!("expected a language error, got {other:?}"),
    }
}

/// A compile error unless both handles have one type.
fn same_handle<H>(_: H, _: H) {}

#[test]
fn the_built_spec_prints_the_text_of_the_cases() {
    let built = jobshop();
    for case in ["formats--format-jobshop", "cases--format-jobshop-duplicate"] {
        let text = fs::read_to_string(case_dir(&format!("spec-examples/{case}")).join("spec.iris"))
            .unwrap();
        assert_eq!(built.spec.source(), text, "{case}");
    }
}

#[test]
fn every_case_reads_like_the_text_spec() {
    let built = jobshop();
    let good = case_dir("spec-examples/formats--format-jobshop");
    // Named as the builder names its spec, so that errors have equal origins.
    let text = Spec::parse(&fs::read(good.join("spec.iris")).unwrap(), "builder").unwrap();
    let input = fs::read(good.join("input.bin")).unwrap();
    let expected = text.read(&input, "input.bin", &Params::new()).unwrap();
    let actual = built
        .spec
        .read(&input, "input.bin", &Params::new())
        .unwrap();
    assert_eq!(expected.to_json().unwrap(), actual.to_json().unwrap());

    let bad = case_dir("spec-examples/cases--format-jobshop-duplicate");
    let input = fs::read(bad.join("input.bin")).unwrap();
    let expected = language_error(text.read(&input, "input.bin", &Params::new()));
    let actual = language_error(built.spec.read(&input, "input.bin", &Params::new()));
    assert_eq!(actual.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(expected.to_json().unwrap(), actual.to_json().unwrap());
}

#[test]
fn a_failed_check_names_its_builder_call() {
    let built = jobshop();
    let input =
        fs::read(case_dir("spec-examples/cases--format-jobshop-duplicate").join("input.bin"))
            .unwrap();
    let error = language_error(built.spec.read(&input, "input.bin", &Params::new()));
    let site = error.call_site().expect("a call site");
    assert_eq!((site.file(), site.line()), (file!(), DISTINCT_LINE));
}

#[test]
fn handles_read_the_documented_types() {
    let built = jobshop();
    let input = "instance tiny\n2 2\n0 3 1 4\n1 5 0 6\n";
    let data = built
        .spec
        .read(input.as_bytes(), "input.txt", &Params::new())
        .unwrap();
    let jobs: i64 = data.get(built.n_jobs);
    let machines: i64 = data.get(built.n_machines);
    let first_job: Vec<i64> = data.get(built.machine).row(0).iter().collect();
    let last_duration: Option<i64> = data.get(built.duration).row(1).get(1);
    let label: Option<&str> = data.get(built.name);
    assert_eq!((jobs, machines), (2, 2));
    assert_eq!(first_job, [0, 1]);
    assert_eq!(last_duration, Some(6));
    assert_eq!(label, Some("tiny"));
}

#[test]
fn a_generated_view_has_the_handles_of_the_generated_builder() {
    let (b, built) = opening_builder::builder();
    same_handle(built.n, opening_view::n);
    same_handle(built.jobs, opening_view::jobs);
    same_handle(built.jobs_m, opening_view::jobs_m);
    same_handle(built.jobs_steps, opening_view::jobs_steps);
    same_handle(built.jobs_steps_machine, opening_view::jobs_steps_machine);
    same_handle(built.jobs_steps_duration, opening_view::jobs_steps_duration);
    let spec = b.build().unwrap();
    let data = spec
        .read(b"2\n2 0 4 1 3\n0\n", "input.txt", &Params::new())
        .unwrap();
    let durations = |handle: Field<Int, D2>| -> Vec<Vec<i64>> {
        data.get(handle)
            .iter()
            .map(|job| job.iter().collect())
            .collect()
    };
    assert_eq!(durations(built.jobs_steps_duration), [vec![4, 3], vec![]]);
    assert_eq!(
        durations(opening_view::jobs_steps_duration),
        durations(built.jobs_steps_duration)
    );
    let root = opening_view::root(&data);
    assert_eq!(root.jobs().map(|job| job.m()).collect::<Vec<_>>(), [2, 0]);
}

#[test]
fn the_generated_opening_builder_fails_where_its_text_fails() {
    let (b, _) = opening_builder::builder();
    let built = b.build().unwrap();
    for (case, code, line) in [
        (
            "read/opening-jobshop-duplicate",
            "E-CHECK-FAILED",
            OPENING_DISTINCT_LINE,
        ),
        (
            "read/opening-jobshop-missing-duration",
            "E-INPUT-MISSING",
            OPENING_DURATION_LINE,
        ),
    ] {
        let dir = case_dir(case);
        let text = Spec::parse(&fs::read(dir.join("spec.iris")).unwrap(), "builder").unwrap();
        let input = fs::read(dir.join("input.bin")).unwrap();
        let expected = language_error(text.read(&input, "input.bin", &Params::new()));
        let actual = language_error(built.read(&input, "input.bin", &Params::new()));
        assert_eq!(actual.code.as_str(), code, "{case}");
        assert_eq!(
            expected.to_json().unwrap(),
            actual.to_json().unwrap(),
            "{case}"
        );
        let site = actual.call_site().expect("a call site");
        assert!(site.file().ends_with("jobshop-builder.rs"), "{case}");
        assert_eq!(site.line(), line, "{case}");
    }
}

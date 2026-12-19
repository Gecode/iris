//! Failures name the host statement that caused them, through nested
//! closures and `#[track_caller]` helpers, at build and at read time.
use gecode_iris_build::{ExprExt, Field, Int, Scope, SpecBuilder, int, lit, range};
use gecode_iris_core::{CallSite, Failure, Params};

#[track_caller]
fn assert_line(site: Option<CallSite>, line: u32) {
    let site = site.expect("a call site");
    assert_eq!((site.file(), site.line()), (file!(), line));
}

fn read_error(spec: &gecode_iris_core::Spec, input: &str) -> gecode_iris_core::Error {
    match spec.read(input.as_bytes(), "input.txt", &Params::new()) {
        Err(Failure::Language(error)) => error,
        other => panic!("expected a language error, got {other:?}"),
    }
}

#[test]
fn a_failed_check_names_the_check_in_its_nested_block() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(range(lit(1)..));
    b.field("jobs").each(n).line().block(|job| {
        let m = job.field("m").read(range(lit(0)..));
        let (_, machine) = job.field("steps").each(m).block(|step| {
            let machine = step.field("machine").read(range(lit(0)..lit(m)));
            step.field("duration").read(range(lit(0)..));
            machine
        });
        job.check(gecode_iris_build::distinct(machine), "machine used twice");
    });
    let spec = b.build().unwrap();
    let error = read_error(&spec, "1\n2 0 4 0 3\n");
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    assert_line(error.call_site(), line!() - 5);
}

#[test]
fn a_missing_input_names_the_field_that_read() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    b.field("xs").each(n).read(int());
    let spec = b.build().unwrap();
    let error = read_error(&spec, "3 1 2");
    assert_eq!(error.code.as_str(), "E-INPUT-MISSING");
    assert_line(error.call_site(), line!() - 4);
}

#[track_caller]
fn positive(scope: &Scope, name: &str) -> Field<Int> {
    scope.field(name).read(range(lit(1)..))
}

#[test]
fn a_track_caller_helper_passes_on_its_caller() {
    let b = SpecBuilder::new();
    positive(&b, "x");
    let spec = b.build().unwrap();
    let error = read_error(&spec, "0");
    assert_line(error.call_site(), line!() - 3);
}

#[test]
fn a_language_error_names_the_statement_that_used_the_name() {
    let b = SpecBuilder::new();
    let x = b.field("x").read(int());
    b.compute("y", x.dynamic().gt(lit("a").dynamic()));
    let error = b.build().unwrap_err();
    assert_line(error.call_site(), line!() - 2);
}

#[test]
fn a_spec_parsed_from_text_has_no_call_sites() {
    let spec = gecode_iris_core::Spec::parse(b"x: 1..", "spec.iris").unwrap();
    let error = read_error(&spec, "0");
    assert!(error.call_site().is_none());
}

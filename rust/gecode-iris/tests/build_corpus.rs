//! Conformance cases that the static types of the builder refuse or cannot
//! see, built with `.dynamic()` and `required()`. Each built spec prints the
//! case's spec, compared as a syntax tree, and gives the case's outcome.
use gecode_iris::build::{
    BuildError, D1, Field, Int, Required, SpecBuilder, big, flatten, int, lit, present, until,
};
use gecode_iris::{Params, Spec};
use gecode_iris_conformance::canonical::{Outcome, OutcomeKind};
use gecode_iris_conformance::case::Case;
use gecode_iris_conformance::compare::compare_1_0;
use std::{fs, path::Path};

fn case(name: &str) -> Case {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/1.0/spec-examples")
        .join(name);
    Case::load(&root, "1.0").unwrap()
}

fn assert_text(source: &str, case: &Case) {
    let built = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("build_corpus")
        .join(case.spec.parent().unwrap().file_name().unwrap())
        .with_extension("iris");
    fs::create_dir_all(built.parent().unwrap()).unwrap();
    fs::write(&built, source).unwrap();
    let specification = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/1.0");
    let difference = compare_1_0(&case.spec, &built, &specification).unwrap();
    assert!(
        difference.is_none(),
        "{}: {difference:?}",
        case.display_path
    );
}

/// A spec the language refuses: the build fails with the case's error.
fn assert_refused(error: BuildError, case: &Case) {
    assert_text(error.text().unwrap(), case);
    let json = error.error().expect("a language error").to_json().unwrap();
    let actual = Outcome::decode(OutcomeKind::Error, &json, "1.0").unwrap();
    assert_eq!(actual, case.expected, "{}", case.display_path);
}

#[test]
fn bigint_multiplication_is_a_language_error() {
    let b = SpecBuilder::new();
    b.compute("x", big(1).dynamic() * big(2).dynamic());
    assert_refused(b.build().unwrap_err(), &case("cases--bigint-product"));
}

#[test]
fn an_int_plus_a_bigint_is_a_language_error() {
    let b = SpecBuilder::new();
    b.compute("x", lit(1).dynamic() + big(1).dynamic());
    assert_refused(b.build().unwrap_err(), &case("errors--error-source-type"));
}

#[test]
fn a_check_of_an_int_is_a_language_error() {
    let b = SpecBuilder::new();
    b.check(lit(1).dynamic(), "no truthiness");
    assert_refused(b.build().unwrap_err(), &case("cases--nonboolean-check"));
}

#[test]
fn a_check_of_presence_makes_an_optional_field_required() {
    let case = case("cases--element-presence-required");
    let b = SpecBuilder::new();
    let (_, elevation) = b.field("stations").each(lit(2)).block(|s| {
        let elevation = s
            .sections(until("END"))
            .arms(|a| a.arm("elevation", &["E"]).optional().read(int()));
        s.check(present(elevation), "missing");
        elevation
    });
    b.compute_as::<D1, Required, _>("known", flatten(elevation));
    let elevation: Field<Int, D1, Required> = b.required(elevation);
    let spec = b.build().unwrap();
    assert_text(&spec.source(), &case);
    let input = fs::read(case.input.as_ref().unwrap()).unwrap();
    let data = spec.read(&input, "input.bin", &Params::new()).unwrap();
    let actual = Outcome::decode(OutcomeKind::Data, &data.to_json().unwrap(), "1.0").unwrap();
    assert_eq!(actual, case.expected);
    let elevations: Vec<i64> = data.get(elevation).iter().collect();
    assert_eq!(elevations, [12, 0]);
    let text = Spec::parse(&fs::read(&case.spec).unwrap(), "spec.iris").unwrap();
    assert_eq!(text.schema(), spec.schema());
}

use gecode_iris_build::{SpecBuilder, int};
#[test]
fn the_unported_builder_does_not_claim_to_build_a_record_reader() {
    let mut builder = SpecBuilder::unnamed();
    builder.read("x", int());
    let error = builder.build().unwrap_err();
    assert!(error.to_string().contains("v1-044"));
}

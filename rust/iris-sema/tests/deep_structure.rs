//! Preparation does not depend on observed rows, even in nested readers.
#[test]
fn nested_empty_arrays_retain_the_declared_integer_schema() {
    use gecode_iris_sema::prepare::Schema;
    let source = format!("values: {}int", "[0] ".repeat(32));
    let parsed = gecode_iris_syntax::parse(
        source.as_bytes(),
        "nested",
        gecode_iris_syntax::LanguageVersion::SUPPORTED,
    )
    .unwrap();
    let analysis = gecode_iris_sema::analyze(&parsed);
    let Schema::Record(fields) = analysis.prepared.unwrap().schema else {
        panic!()
    };
    let mut schema = &fields[0].schema;
    for _ in 0..32 {
        let Schema::Array(element) = schema else {
            panic!()
        };
        schema = element;
    }
    assert_eq!(schema, &Schema::Int);
}

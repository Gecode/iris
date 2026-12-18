//! Nested supported readers execute against their prepared schema.
#[test]
fn nested_arrays_read_and_borrow_their_leaf() {
    let source = format!("values: {}int", "[1] ".repeat(32));
    let spec = gecode_iris_core::Spec::parse(source.as_bytes(), "nested").unwrap();
    let data = spec
        .read(b"7", "input", &gecode_iris_core::Params::new())
        .unwrap();
    let mut value = data.record().unwrap().root().field("values").unwrap();
    for _ in 0..32 {
        assert_eq!(value.len().unwrap(), 1);
        value = value.index(0).unwrap();
    }
    assert_eq!(value.as_int().unwrap(), 7);
}

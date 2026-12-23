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

/// Run `test` on a thread with the 2 MiB stack of a spawned thread, which
/// the nesting maxima are chosen to fit in a debug build.
fn on_default_stack(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn blocks(depth: usize) -> String {
    format!("{}y: int{}\n", "x: {".repeat(depth), "}".repeat(depth))
}

#[test]
fn the_deepest_blocks_read_their_input() {
    on_default_stack(|| {
        let spec = gecode_iris_core::Spec::parse(blocks(256).as_bytes(), "deep").unwrap();
        let data = spec
            .read(b"7", "input", &gecode_iris_core::Params::new())
            .unwrap();
        let mut value = data.record().unwrap().root();
        for _ in 0..256 {
            value = value.field("x").unwrap();
        }
        assert_eq!(value.field("y").unwrap().as_int().unwrap(), 7);
        data.to_json().unwrap();
    });
}

#[test]
fn nesting_beyond_the_maxima_is_a_resource_stop() {
    use gecode_iris_core::{Failure, HostError, Spec};
    on_default_stack(|| {
        let mut named = "type T0 = int\n".to_owned();
        for level in 1..5_000 {
            named += &format!("type T{level} = [1] T{}\n", level - 1);
        }
        named += "x: T4999\n";
        for source in [
            blocks(257),
            format!("x = {}1\n", "- ".repeat(100_000)),
            named,
        ] {
            let Err(Failure::Host(HostError::Nesting(stop))) =
                Spec::parse(source.as_bytes(), "deep")
            else {
                panic!("a nesting stop");
            };
            assert!(stop.spec_location().is_some());
            assert!(stop.to_string().contains("nested too deeply"), "{stop}");
        }
    });
}

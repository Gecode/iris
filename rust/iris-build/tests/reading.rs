//! Typed reads through the handles a builder returns.
use gecode_iris_build::{
    BigInt, D0, D1, Dyn, DynDepth, ExprExt, Field, Float, Int, Maybe, Required, SpecBuilder, Str,
    bigint, float, int, lit, matrix, pattern, range, word,
};
use gecode_iris_core::{AccessError, Data, Params};

fn read(b: &SpecBuilder, input: &str) -> Data {
    let spec = b.build().unwrap_or_else(|error| panic!("{error}"));
    spec.read(input.as_bytes(), "input.txt", &Params::new())
        .unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn the_opening_job_shop_reads_through_typed_handles() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(range(lit(1)..));
    let (jobs, (m, duration)) = b.field("jobs").each(n).line().block(|job| {
        let m = job.field("m").read(range(lit(0)..));
        let (_, duration) = job.field("steps").each(m).block(|step| {
            step.field("machine").read(range(lit(0)..lit(m)));
            step.field("duration").read(range(lit(0)..))
        });
        (m, duration)
    });
    let data = read(&b, "2\n2 0 4 1 3\n0\n");
    assert_eq!(data.get(n), 2);
    let ms: Vec<i64> = data.get(m).iter().collect();
    assert_eq!(ms, [2, 0]);
    let durations: Vec<Vec<i64>> = data
        .get(duration)
        .iter()
        .map(|row| row.iter().collect())
        .collect();
    assert_eq!(durations, [vec![4, 3], vec![]]);
    assert_eq!(data.get(jobs).len(), 2);
    let first = data.get(jobs).get(0).unwrap();
    assert_eq!(first.field("m").unwrap().as_int().unwrap(), 2);
}

#[test]
fn scalars_of_each_value_type() {
    let b = SpecBuilder::new();
    let f: Field<Float> = b.field("f").read(float());
    let w: Field<Str> = b.field("w").read(word());
    let g: Field<BigInt> = b.field("g").read(bigint());
    let n = b.field("n").read(int());
    let grid = b.field("grid").read(matrix(n, n, int()));
    let data = read(&b, "1.5 abc 123456789012345678901234567890 2 1 2 3 4");
    assert_eq!(data.get(f), 1.5);
    assert_eq!(data.get(w), "abc");
    assert_eq!(data.get(g).to_string(), "123456789012345678901234567890");
    let grid = data.get(grid);
    assert_eq!(grid.shape(), (2, 2));
    assert_eq!(grid.cells(), [1, 2, 3, 4]);
}

#[test]
fn a_branch_field_is_maybe_and_can_be_asserted() {
    let b = SpecBuilder::new();
    let (shape, (r, w)) = b.field("shape").choice(|c| {
        let r = c.line("circle", |s| {
            let r = s.capture("r", int());
            s.pattern(pattern!("circle {r}"));
            r
        });
        let w = c.line("square", |s| {
            let w = s.capture("w", int());
            s.pattern(pattern!("square {w}"));
            w
        });
        (r, w)
    });
    let _: Field<Int, D0, Maybe> = r;
    b.check(shape.is("circle") | shape.is("square"), "a shape");
    let data = read(&b, "circle 3\n");
    assert_eq!(data.get(r), Some(3));
    assert_eq!(data.get(w), None);
}

#[test]
fn computed_fields_read_through_the_handles_compute_as_gives_them() {
    let b = SpecBuilder::new();
    let (_, x) = b
        .field("xs")
        .each(lit(2))
        .block(|r| r.field("x").read(int()));
    let o = b
        .sections(gecode_iris_build::eof())
        .arms(|a| a.arm("o", &["O"]).optional().read(int()));
    let copy = b.compute_as::<D1, Required, _>("copy", x);
    let later = b.compute_as::<D0, Maybe, _>("later", o);
    assert_eq!(
        b.source(),
        "xs: [2] {\n  x: int\n}\nsections until eof {\n  optional o: \"O\" int\n}\n\
         copy = xs.x\nlater = o\n"
    );
    let data = read(&b, "1 2\nO 7\n");
    assert_eq!(data.get(copy).iter().collect::<Vec<_>>(), [1, 2]);
    assert_eq!(data.get(later), Some(7));
    let data = read(&b, "1 2\n");
    assert_eq!(data.get(later), None);
}

#[test]
fn a_named_type_with_arrays_reads_through_a_handle_of_their_depth() {
    let b = SpecBuilder::new();
    let row = b.define_type("Row", |r| r.each(lit(2)).read(int()));
    let (_, cells) = b
        .field("rows")
        .each(lit(2))
        .block(|r| r.field("cells").read(gecode_iris_build::ty(&row)));
    let _: Field<Int, gecode_iris_build::D2> = cells;
    let data = read(&b, "1 2\n3 4\n");
    let cells: Vec<Vec<i64>> = data
        .get(cells)
        .iter()
        .map(|row| row.iter().collect())
        .collect();
    assert_eq!(cells, [[1, 2], [3, 4]]);
}

#[test]
fn a_field_of_some_arms_reads_through_a_handle_that_fits_each_of_them() {
    let b = SpecBuilder::new();
    let (_, (r, w)) = b.field("shape").choice(|c| {
        let r = c.line("circle", |s| {
            let r = s.capture("r", int());
            s.pattern(pattern!("circle {r}"));
            r
        });
        let w = c.line("square", |s| {
            let w = s.capture("w", int());
            s.pattern(pattern!("square {w}"));
            w
        });
        (r, w)
    });
    let data = read(&b, "square 4\n");
    assert_eq!(data.get(r), None);
    assert_eq!(data.get(w), Some(4));
    let required: Field<Int> = Field::declared(&["shape", "r"]);
    assert!(matches!(data.try_get(required), Err(AccessError::Absent)));
    let as_float: Field<Float, D0, Maybe> = Field::declared(&["shape", "r"]);
    assert!(matches!(
        data.try_get(as_float),
        Err(AccessError::ValueType)
    ));
}

#[test]
fn a_mismatched_handle_is_an_access_error() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    let xs = b.field("xs").each(n).read(int());
    let data = read(&b, "2 5 6");
    let as_float: Field<Float> = Field::declared(&["n"]);
    assert!(matches!(
        data.try_get(as_float),
        Err(AccessError::ValueType)
    ));
    let flat: Field<Int> = Field::declared(&["xs"]);
    assert!(matches!(data.try_get(flat), Err(AccessError::Depth)));
    let _ = xs;
    let dynamic: Field<Dyn, DynDepth> = Field::declared(&["xs"]);
    assert_eq!(data.get(dynamic).len(), Some(2));
    let declared: Field<Int, D1, Required> = Field::declared(&["xs"]);
    assert_eq!(data.get(declared).as_slice(), Some(&[5, 6][..]));
}

#[test]
#[should_panic(expected = "field 'n' does not match its handle")]
fn get_panics_on_a_mismatched_handle() {
    let b = SpecBuilder::new();
    b.field("n").read(int());
    let data = read(&b, "2");
    let as_text: Field<Str> = Field::declared(&["n"]);
    let _ = data.get(as_text);
}

#[test]
fn let_locals_are_absent_from_the_result() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    let twice = b.let_("twice", n * 2);
    b.compute("more", twice + 1);
    let spec = b.build().unwrap();
    let schema = format!("{:?}", spec.schema());
    assert!(!schema.contains("twice"), "{schema}");
    let data = spec.read(b"4", "input.txt", &Params::new()).unwrap();
    let more: Field<Int> = Field::declared(&["more"]);
    assert_eq!(data.get(more), 9);
}

#[test]
fn a_discarded_arm_reads_its_section_and_keeps_nothing() {
    let b = SpecBuilder::new();
    let size = b.sections(gecode_iris_build::eof()).arms(|a| {
        a.discard(&["TYPE"]).read(word());
        a.discard(&["NOTE"]).many().read(word());
        a.discard(&["W"]).read_or(int(), 0);
        a.discard(&["BOX"]).optional().block(|s| {
            s.field("w").read(int());
        });
        a.arm("size", &["SIZE"]).read(int())
    });
    assert_eq!(
        b.source(),
        "sections until eof {\n  _: \"TYPE\" word\n  many _: \"NOTE\" word\n  _: \"W\" int default 0\n  \
         optional _: \"BOX\" {\n    w: int\n  }\n  size: \"SIZE\" int\n}\n"
    );
    let data = read(&b, "TYPE x\nNOTE a\nNOTE b\nBOX 3\nSIZE 4\n");
    assert_eq!(data.get(size), 4);
    let schema = format!("{:?}", b.build().unwrap().schema());
    assert!(!schema.contains("\"_\""), "{schema}");
}

#[test]
fn subnormal_and_underflowing_float_literals_build_and_read() {
    let b = SpecBuilder::new();
    let tiny = b.compute("tiny", lit(f64::from_bits(1)));
    let negative = b.compute("negative", lit(-1e-310));
    assert_eq!(b.source(), "tiny = 5e-324\nnegative = -1e-310\n");
    let data = read(&b, "");
    assert_eq!(data.get(tiny).to_bits(), 1);
    assert_eq!(data.get(negative), -1e-310);
}

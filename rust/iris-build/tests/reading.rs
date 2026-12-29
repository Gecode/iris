//! Typed reads through the handles a builder returns.
use gecode_iris_build::{
    BigInt, D0, D1, D2, Dyn, DynDepth, ExprExt, Field, Float, Int, Maybe, Required, SpecBuilder,
    Str, bigint, float, int, lit, matrix, pattern, range, word,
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
fn arms_that_give_a_field_different_value_types_read_through_a_dynamic_handle() {
    let b = SpecBuilder::new();
    let (_, (of_a, of_b)) = b.field("t").choice(|c| {
        let of_a = c.token("a", |s| {
            s.pattern(pattern!("a"));
            let y = s.field("y").read(int());
            // The handle keeps the type of its own arm in expressions.
            s.check(y.gt(0), "positive");
            y
        });
        let of_b = c.token("b", |s| {
            s.pattern(pattern!("b"));
            let y = s.field("y").read(float());
            s.check(y.gt(0.0), "positive");
            y
        });
        (of_a, of_b)
    });
    let _: (Field<Int, D0, Maybe>, Field<Float, D0, Maybe>) = (of_a, of_b);
    assert_eq!(
        b.source(),
        r#"t: choice {
  "a" => a {
    y: int
    check y > 0 "positive"
  }
  "b" => b {
    y: float
    check y > 0.0 "positive"
  }
}
"#
    );
    let first = read(&b, "a 3");
    let second = read(&b, "b 2.5");
    for y in [of_a.dynamic(), of_b.dynamic()] {
        assert_eq!(first.get(y).unwrap().as_int(), Ok(3));
        assert_eq!(second.get(y).unwrap().as_float(), Ok(2.5));
    }
    // Neither static type holds for both arms.
    assert_eq!(first.try_get(of_a), Err(AccessError::ValueType));
    assert_eq!(second.try_get(of_b), Err(AccessError::ValueType));
}

#[test]
fn arms_that_give_a_field_different_depths_read_through_a_handle_of_any_depth() {
    let b = SpecBuilder::new();
    let (_, (of_a, of_b)) = b.field("t").each(2).choice(|c| {
        let of_a = c.token("a", |s| {
            s.pattern(pattern!("a"));
            s.field("y").read(int())
        });
        let of_b = c.token("b", |s| {
            s.pattern(pattern!("b"));
            s.field("y").each(2).read(int())
        });
        (of_a, of_b)
    });
    let _: (Field<Int, D1, Maybe>, Field<Int, D2, Maybe>) = (of_a, of_b);
    let data = read(&b, "b 5 6 a 3");
    for y in [of_a.any_depth(), of_b.any_depth()] {
        let y = data.get(y);
        assert_eq!(y.len(), Some(2));
        let row = y.get(0).unwrap();
        assert_eq!(row.get(1).unwrap().value(), Some(6));
        assert_eq!(y.get(1).unwrap().value(), Some(3));
    }
    assert!(matches!(data.try_get(of_a), Err(AccessError::Depth)));
}

#[test]
fn a_field_below_a_record_of_one_arm_is_absent_where_the_other_arm_has_a_value() {
    let b = SpecBuilder::new();
    let (_, (y, z)) = b.field("t").choice(|c| {
        c.token("a", |s| {
            s.pattern(pattern!("a"));
            s.field("y").read(int());
        });
        c.token("b", |s| {
            s.pattern(pattern!("b"));
            s.field("y").block(|y| y.field("z").read(int()))
        })
    });
    let first = read(&b, "a 3");
    let second = read(&b, "b 4");
    assert_eq!(first.get(z), None);
    assert_eq!(second.get(z), Some(4));
    assert_eq!(first.get(y.dynamic()).unwrap().as_int(), Ok(3));
    let record = second.get(y.dynamic()).unwrap();
    assert_eq!(record.field("z").unwrap().as_int(), Ok(4));
}

#[test]
fn a_field_of_an_arm_that_a_check_rules_out_builds_and_reads() {
    let b = SpecBuilder::new();
    let (t, y) = b.field("t").choice(|c| {
        c.token("a", |s| {
            s.pattern(pattern!("a"));
            s.field("y").read(float());
        });
        c.token("b", |s| {
            s.pattern(pattern!("b"));
            s.field("y").read(int())
        })
    });
    b.check(t.is("b"), "only b");
    let data = read(&b, "b 4");
    assert_eq!(data.get(b.required(y)), 4);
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

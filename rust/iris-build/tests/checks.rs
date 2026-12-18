//! The builder's own checks, each reported by `build()`.
use gecode_iris_build::{
    BuildError, BuildErrorKind, D1, DynField, Field, Int, Record, SpecBuilder, all, alphabet, bind,
    defined, discard, int, lit, over, pattern, size,
};

fn failure_of(builder: SpecBuilder) -> BuildError {
    builder.build().expect_err("the builder should fail")
}

macro_rules! assert_kind {
    ($error:expr, $kind:pat) => {{
        let error = $error;
        assert!(matches!(error.kind(), $kind), "{error}");
        error
    }};
}

#[test]
fn a_statement_through_an_outer_scope_is_rejected() {
    let mut b = SpecBuilder::unnamed();
    b.instances(|s| {
        let n = s.capture("n", int());
        s.sections().body(|arms| {
            let _ = &arms;
            let arm = arms.arm(pattern!("{n}"));
            arm.body(|_| {
                s.read("x", int());
            });
        });
    });
    assert_kind!(failure_of(b), BuildErrorKind::Scope);
}

#[test]
fn an_arm_through_an_outer_block_is_rejected() {
    let mut b = SpecBuilder::unnamed();
    b.sections().body(|arms| {
        arms.arm("a").body(|_| {
            arms.arm("b");
        });
    });
    assert_kind!(failure_of(b), BuildErrorKind::Scope);
}

#[test]
fn a_guard_after_later_statements_is_rejected() {
    let mut b = SpecBuilder::unnamed();
    let n = b.read("n", int());
    let branch = b.if_(n, |_| {});
    b.read("y", int());
    branch.else_(|_| {});
    assert_kind!(failure_of(b), BuildErrorKind::Scope);

    let mut b = SpecBuilder::unnamed();
    let repeat = b.repeat_until("end");
    b.read("y", int());
    repeat.body(|_| {});
    assert_kind!(failure_of(b), BuildErrorKind::Scope);
}

#[test]
fn a_handle_from_another_builder_is_rejected() {
    let mut other = SpecBuilder::unnamed();
    let foreign = other.read("x", int());

    let mut b = SpecBuilder::unnamed();
    b.let_("y", foreign + 1);
    assert_kind!(failure_of(b), BuildErrorKind::Provenance);

    let mut b = SpecBuilder::unnamed();
    b.read(foreign, int());
    assert_kind!(failure_of(b), BuildErrorKind::Provenance);

    let mut b = SpecBuilder::unnamed();
    b.line(pattern!("{foreign}"));
    assert_kind!(failure_of(b), BuildErrorKind::Provenance);

    let record: Record = other.repeat(1, |r| r.record());
    let mut b = SpecBuilder::unnamed();
    b.check(record.list().at(0).get(foreign));
    assert_kind!(failure_of(b), BuildErrorKind::Provenance);

    let named = other.define_type("t", int());
    let mut b = SpecBuilder::unnamed();
    b.read("x", named);
    assert_kind!(failure_of(b), BuildErrorKind::Provenance);

    let mut b = SpecBuilder::unnamed();
    let x = b.capture("x", named);
    b.line(pattern!("{x}"));
    assert_kind!(failure_of(b), BuildErrorKind::Provenance);
}

#[test]
fn a_declared_handle_reads_but_does_not_build() {
    const X: Field<Int> = Field::declared("x");
    let mut b = SpecBuilder::unnamed();
    b.let_("y", X);
    assert_kind!(failure_of(b), BuildErrorKind::Provenance);
}

#[test]
fn values_with_no_spelling_are_rejected() {
    let unprintable = |build: fn(&mut SpecBuilder)| {
        let mut b = SpecBuilder::unnamed();
        build(&mut b);
        assert_kind!(failure_of(b), BuildErrorKind::Unprintable);
    };
    unprintable(|b| b.line("a { b"));
    unprintable(|b| b.line("a ... b"));
    unprintable(|b| {
        b.read("format", int());
    });
    unprintable(|b| {
        b.read("_", int());
    });
    unprintable(|b| {
        b.list("_", int().until(0));
    });
    unprintable(|b| {
        b.let_("_", lit(1));
    });
    unprintable(|b| {
        b.param("_");
    });
    unprintable(|b| {
        b.define_type("_", int());
    });
    unprintable(|b| {
        b.capture("_", int());
    });
    unprintable(|b| {
        b.optional_capture("_", int());
    });
    unprintable(|b| {
        b.repeat_until("x").store("_");
    });
    unprintable(|b| {
        b.repeat_until("x").store(discard());
    });
    unprintable(|b| {
        b.sections().until("x").store(discard());
    });
    unprintable(|b| {
        b.read("gecode.x", int());
    });
    unprintable(|b| {
        b.read("not a name", int());
    });
    unprintable(|b| {
        b.read("", int());
    });
    unprintable(|b| {
        let a = b.read("a", int().dim(1));
        b.let_("v", all(over(a).named("not a name"), |x| x));
    });
    unprintable(|b| {
        b.let_("x", lit(f64::NAN));
    });
    unprintable(|b| {
        b.let_("x", lit(f64::INFINITY));
    });
    unprintable(|b| {
        b.read("x", lit(0)..);
        b.format("second");
    });
    unprintable(|b| {
        b.define_type("t", lit(0)..);
        b.format("second");
    });
    unprintable(|b| {
        b.read("x", alphabet("ab").base(i64::MIN));
    });
    unprintable(|b| {
        b.list("x", int().layout(1).until(0));
    });
    unprintable(|b| {
        let t = lit("}").dynamic();
        b.line(gecode_iris_build::Pattern::new().part(gecode_iris_build::validate(t..)));
    });
}

#[test]
fn a_capture_binds_exactly_once_in_its_scope() {
    let mut b = SpecBuilder::unnamed();
    let n = b.capture("n", int());
    b.line(pattern!("{n}"));
    b.line(pattern!("{n}"));
    let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
    assert!(error.to_string().contains("twice"), "{error}");

    let mut b = SpecBuilder::unnamed();
    b.capture("n", int());
    let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
    assert!(error.to_string().contains("never"), "{error}");

    let mut b = SpecBuilder::unnamed();
    let n = b.capture("n", int());
    b.repeat(1, |r| r.line(pattern!("{n}")));
    let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
    assert!(error.to_string().contains("different scope"), "{error}");
}

#[test]
fn a_forward_handle_must_be_bound() {
    let mut b = SpecBuilder::unnamed();
    let _: Field<Int> = b.forward("x");
    let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
    assert!(error.to_string().contains("never"), "{error}");

    let mut b = SpecBuilder::unnamed();
    let _ = b.forward_record("each_one", "all_of_them");
    assert_kind!(failure_of(b), BuildErrorKind::Binding);
}

#[test]
fn an_unknown_shape_does_not_bind_a_static_forward_handle() {
    type Build = fn(&mut SpecBuilder, Field<Int, D1>);
    let array_into = |build: Build| {
        let mut b = SpecBuilder::unnamed();
        let a = b.read("a", int().dim(2));
        build(&mut b, a);
        b.build()
    };

    // The operand's type knows it is an array.
    let error = array_into(|b, a| {
        let x: Field<Int> = b.forward("x");
        b.let_(x, a);
    })
    .unwrap_err();
    let error = assert_kind!(error, BuildErrorKind::Binding);
    assert!(error.to_string().contains("int at depth 1"), "{error}");

    // The operand's type does not know, whatever `ex()` asserts.
    let builds: [Build; 3] = [
        |b, a| {
            let x: Field<Int> = b.forward("x");
            b.let_(x, a.at(0));
        },
        |b, a| {
            let x: Field<Int> = b.forward("x");
            b.let_(x, a.ex());
        },
        |b, a| {
            let x: Field<Int> = b.forward("x");
            b.let_(x, a.dynamic());
        },
    ];
    for build in builds {
        let error = array_into(build).unwrap_err();
        assert_kind!(error, BuildErrorKind::Binding);
    }

    let mut b = SpecBuilder::unnamed();
    let x: Field<Int> = b.forward("x");
    b.let_(x, lit("text").dynamic());
    assert_kind!(failure_of(b), BuildErrorKind::Binding);

    let mut b = SpecBuilder::unnamed();
    let x: Field<Int> = b.forward("x");
    b.param(x);
    assert_kind!(failure_of(b), BuildErrorKind::Binding);

    // Inside a repeat a bare handle can be a record's value or a whole array.
    let mut b = SpecBuilder::unnamed();
    let y: Field<Int, D1> = b.forward("y");
    b.repeat(1, |r| {
        let v = r.read("v", int());
        r.let_(y, v);
    });
    let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
    assert!(error.to_string().contains("unknown depth"), "{error}");
}

#[test]
fn set_keeps_a_shape_the_types_cannot_compare_until_the_walk() {
    // The depth of a bare handle inside a repeat is open, so `set` compiles
    // and a forward handle still needs its binding to be certain.
    let mut b = SpecBuilder::unnamed();
    let a = b.read("a", int().dim(2));
    let y: Field<Int, D1> = b.forward("y");
    b.repeat(1, |r| r.set(y, a));
    assert_kind!(failure_of(b), BuildErrorKind::Binding);
}

#[test]
fn only_a_store_defines_the_entry_named_underscore() {
    let binding = |build: fn(&mut SpecBuilder, DynField)| {
        let mut b = SpecBuilder::unnamed();
        let stored: DynField = b.forward("_");
        b.repeat_until("END").store(stored);
        build(&mut b, stored);
        let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
        assert!(error.to_string().contains("`store`"), "{error}");
    };
    binding(|b, stored| {
        b.read(stored, int());
    });
    binding(|b, stored| {
        b.list(stored, int().until(0));
    });
    binding(|b, stored| {
        b.let_(stored, lit(1));
    });
    binding(|b, stored| {
        b.param(stored);
    });
    binding(|b, stored| {
        b.line(pattern!("{x}", x = bind(stored, int())));
    });

    let mut b = SpecBuilder::unnamed();
    let never: DynField = b.forward("_");
    b.check(defined(never));
    assert_kind!(failure_of(b), BuildErrorKind::Binding);
}

#[test]
fn an_undefined_name_cannot_be_defined() {
    let mut b = SpecBuilder::unnamed();
    let zz = b.undefined("zz");
    b.check(!defined(zz));
    assert!(b.source().is_ok());
    b.let_(zz, lit(1));
    let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
    assert!(error.to_string().contains("undefined"), "{error}");

    let mut b = SpecBuilder::unnamed();
    let underscore = b.undefined("_");
    b.repeat_until("END").store(underscore);
    let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
    assert!(error.to_string().contains("undefined"), "{error}");
}

#[test]
fn a_forward_record_binds_once() {
    let mut b = SpecBuilder::unnamed();
    let job = b.forward_record("job", "jobs");
    b.repeat(1, |r| r.record_as(job));
    b.repeat(1, |r| r.record_as(job));
    assert_kind!(failure_of(b), BuildErrorKind::Binding);

    let mut b = SpecBuilder::unnamed();
    let own = b.repeat(1, |r| r.record());
    b.repeat(1, |r| r.record_as(own));
    assert_kind!(failure_of(b), BuildErrorKind::Binding);

    let mut b = SpecBuilder::unnamed();
    let first = b.forward_record("first", "firsts");
    let second = b.forward_record("second", "seconds");
    let mut line = 0;
    b.repeat(1, |r| {
        r.record_as(first);
        line = line!() + 1;
        r.record_as(second);
    });
    b.let_("n", size(first));
    let error = assert_kind!(failure_of(b), BuildErrorKind::Binding);
    assert!(error.to_string().contains("already bound"), "{error}");
    let site = error.call_site().expect("the failure has a call site");
    assert_eq!((site.file(), site.line()), (file!(), line));
}

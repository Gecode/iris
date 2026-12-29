//! The builder's own checks: one per `BuildErrorKind`, each reported by
//! `build()` with the call site that caused it.
use gecode_iris_build::{
    BuildErrorKind, ExprExt, Field, Int, Maybe, SpecBuilder, float, int, library, lit, name, over,
    pattern, range,
};

#[track_caller]
fn kind(b: &SpecBuilder) -> BuildErrorKind {
    b.build().expect_err("the builder should fail").kind()
}

#[test]
fn a_statement_on_an_outer_block_is_a_scope_error() {
    let b = SpecBuilder::new();
    b.field("r").block(|_| {
        b.field("x").read(int());
    });
    assert_eq!(kind(&b), BuildErrorKind::Scope);
}

#[test]
fn a_reader_without_its_final_part_is_a_scope_error() {
    let b = SpecBuilder::new();
    let unfinished = b.field("x").each(1);
    drop(unfinished);
    assert_eq!(kind(&b), BuildErrorKind::Scope);
}

#[test]
fn a_statement_inside_an_unfinished_reader_is_a_scope_error() {
    let b = SpecBuilder::new();
    let pending = b.field("x");
    b.field("y").read(int());
    pending.read(int());
    assert_eq!(kind(&b), BuildErrorKind::Scope);
}

#[test]
fn a_pattern_reader_without_its_pattern_is_a_scope_error() {
    let b = SpecBuilder::new();
    b.field("h").pattern(|_| ());
    assert_eq!(kind(&b), BuildErrorKind::Scope);
}

#[test]
fn a_handle_of_another_builder_is_a_provenance_error() {
    let other = SpecBuilder::new();
    let x = other.field("x").read(int());
    let b = SpecBuilder::new();
    b.compute("y", x + 1);
    let error = b.build().unwrap_err();
    assert_eq!(error.kind(), BuildErrorKind::Provenance);
    assert_eq!(error.call_site().unwrap().line(), line!() - 3);
}

#[test]
fn a_declared_field_is_not_a_builder_handle() {
    let b = SpecBuilder::new();
    let declared: Field<Int> = Field::declared(&["x"]);
    b.field("x").read(int());
    b.compute("y", declared + 1);
    assert_eq!(kind(&b), BuildErrorKind::Provenance);
}

#[test]
fn names_and_numbers_without_a_spelling_are_printable_errors() {
    let b = SpecBuilder::new();
    b.field("not a name").read(int());
    assert_eq!(kind(&b), BuildErrorKind::Printable);
    let b = SpecBuilder::new();
    b.field("_").read(int());
    assert_eq!(kind(&b), BuildErrorKind::Printable);
    let b = SpecBuilder::new();
    b.compute("x", lit(f64::NAN));
    assert_eq!(kind(&b), BuildErrorKind::Printable);
    let b = SpecBuilder::new();
    b.compute("x", gecode_iris_build::big("12a"));
    assert_eq!(kind(&b), BuildErrorKind::Printable);
    let b = SpecBuilder::new();
    b.field("x")
        .until_bigint("0n] int\ny: [1")
        .read(gecode_iris_build::bigint());
    assert_eq!(kind(&b), BuildErrorKind::Printable);
    let b = SpecBuilder::new();
    let x = b.capture("x", int());
    let y = b.capture("y", int());
    b.line(pattern!("{x}{y}"));
    assert_eq!(kind(&b), BuildErrorKind::Printable);
}

/// Every method that takes a name refuses text that is not one, so no
/// text can add statements to the spec.
#[test]
fn every_name_a_method_takes_must_be_a_name() {
    let injected = "0 \"m\"\nextra: int\ncheck true";
    let uses: [fn(&SpecBuilder, &str); 7] = [
        |b, text| b.check(lit(0).dynamic().ge(name(text)), "x"),
        |b, text| b.check(lit(0).le(library::<Int>(text, "max_int")), "x"),
        |b, text| b.check(lit(0).le(library::<Int>("Gecode", text)), "x"),
        |b, text| {
            let xs = b.field("xs").each(2).read(int());
            b.check(over(xs).named(text).all(|x| x.gt(0)), "x");
        },
        |b, text| {
            let (shape, ()) = b.field("shape").choice(|c| {
                c.token("circle", |s| s.pattern(pattern!("circle")));
            });
            b.check(shape.is(text), "x");
        },
        |b, text| {
            let (shape, ()) = b.field("shape").block(|s| {
                s.field("r").read(int());
            });
            b.check(shape.member(text).ge(lit(0).dynamic()), "x");
        },
        |b, text| {
            b.field("rows").keyed(2, text, 1, |row| {
                row.field("id").read(int());
            });
        },
    ];
    for (at, use_name) in uses.iter().enumerate() {
        for text in [injected, "_", "a b", ""] {
            let b = SpecBuilder::new();
            use_name(&b, text);
            let error = b.build().expect_err(&format!("use {at} took {text:?}"));
            assert_eq!(error.kind(), BuildErrorKind::Printable, "use {at}: {error}");
        }
        let b = SpecBuilder::new();
        use_name(&b, "id");
        assert!(
            !matches!(b.build(), Err(error) if error.kind() == BuildErrorKind::Printable),
            "use {at} refused a name"
        );
    }
}

#[test]
fn a_shadowed_name_is_a_reference_error_naming_both_call_sites() {
    let b = SpecBuilder::new();
    let x = b.field("x").read(int());
    b.field("r").block(|r| {
        r.field("x").read(float());
        r.compute("y", x + 1);
    });
    let error = b.build().unwrap_err();
    assert_eq!(error.kind(), BuildErrorKind::Reference);
    assert!(error.other_call_site().is_some());
    assert!(error.to_string().contains("other call site"), "{error}");
}

#[test]
fn a_field_out_of_reach_is_a_reference_error() {
    let b = SpecBuilder::new();
    let (r, i) = b.field("a").each(lit(2)).each_as(lit(2));
    r.read(int());
    b.compute("y", lit(i) + 1);
    assert_eq!(kind(&b), BuildErrorKind::Reference);
}

#[test]
fn captures_must_be_bound_exactly_once() {
    let b = SpecBuilder::new();
    b.capture("x", int());
    assert_eq!(kind(&b), BuildErrorKind::Reference);
    let b = SpecBuilder::new();
    let x = b.capture("x", int());
    b.line(pattern!("a {x}"));
    b.line(pattern!("b {x}"));
    assert_eq!(kind(&b), BuildErrorKind::Reference);
    let b = SpecBuilder::new();
    let x = b.field("x").read(int());
    b.line(pattern!("a {x}"));
    assert_eq!(kind(&b), BuildErrorKind::Reference);
}

#[test]
fn a_required_field_the_schema_leaves_optional_is_a_presence_error() {
    let b = SpecBuilder::new();
    let (_, r) = b.field("shape").choice(|c| {
        let r = c.line("circle", |s| {
            let r = s.capture("r", int());
            s.pattern(pattern!("circle {r}"));
            r
        });
        c.otherwise("other", |s| {
            s.field("text").line().read(gecode_iris_build::raw());
        });
        r
    });
    let _: Field<Int, gecode_iris_build::D0, Maybe> = r;
    b.required(r);
    let error = b.build().unwrap_err();
    assert_eq!(error.kind(), BuildErrorKind::Presence);
    assert_eq!(error.call_site().unwrap().line(), line!() - 3);
}

#[test]
fn a_computed_array_given_the_depth_of_its_block_is_a_handle_error() {
    let b = SpecBuilder::new();
    let (_, x) = b
        .field("xs")
        .each(lit(2))
        .block(|r| r.field("x").read(int()));
    let _: Field<Int, gecode_iris_build::D0> = b.compute("copy", x);
    let error = b.build().unwrap_err();
    assert_eq!(error.kind(), BuildErrorKind::Handle);
    assert!(error.to_string().contains("'copy'"), "{error}");
    assert_eq!(error.call_site().unwrap().line(), line!() - 4);
}

#[test]
fn an_optional_computed_field_given_a_required_handle_is_a_presence_error() {
    let b = SpecBuilder::new();
    let o = b
        .sections(gecode_iris_build::eof())
        .arms(|a| a.arm("o", &["O"]).optional().read(int()));
    let _: Field<Int, gecode_iris_build::D0> = b.compute("later", o);
    let error = b.build().unwrap_err();
    assert_eq!(error.kind(), BuildErrorKind::Presence);
    assert!(error.to_string().contains("'later'"), "{error}");
    assert_eq!(error.call_site().unwrap().line(), line!() - 4);
}

#[test]
fn a_declared_handle_of_another_value_type_is_a_handle_error() {
    let b = SpecBuilder::new();
    b.field("n").read(int());
    let declared: Field<gecode_iris_build::Float, gecode_iris_build::D0, Maybe> =
        Field::declared(&["n"]);
    b.required(declared);
    let error = b.build().unwrap_err();
    assert_eq!(error.kind(), BuildErrorKind::Handle);
    assert_eq!(error.call_site().unwrap().line(), line!() - 3);
}

#[test]
fn a_required_field_the_checks_guarantee_is_accepted() {
    let b = SpecBuilder::new();
    let (shape, r) = b.field("shape").choice(|c| {
        c.line("circle", |s| {
            let r = s.capture("r", int());
            s.pattern(pattern!("circle {r}"));
            r
        })
    });
    b.check(shape.is("circle"), "a circle");
    let r = b.required(r);
    let spec = b.build().unwrap();
    let data = spec
        .read(b"circle 2\n", "input.txt", &gecode_iris_core::Params::new())
        .unwrap();
    assert_eq!(data.get(r), 2);
}

#[test]
fn text_the_language_rejects_is_a_language_error_with_its_line() {
    let b = SpecBuilder::new();
    b.field("x").read(int());
    b.field("x").read(range(lit(0)..));
    let error = b.build().unwrap_err();
    assert_eq!(error.kind(), BuildErrorKind::Language);
    assert!(error.error().is_some());
    assert_eq!(error.emitted_line().unwrap(), (2, "x: 0.."));
    assert_eq!(error.call_site().unwrap().line(), line!() - 5);
    assert_eq!(error.text(), Some("x: int\nx: 0..\n"));
}

#[test]
fn a_handle_that_does_not_fit_its_own_arm_is_a_handle_error() {
    // The other arm has the depth that the handle claims.
    let b = SpecBuilder::new();
    b.field("t").choice(|c| {
        c.token("a", |s| {
            s.pattern(pattern!("a"));
            s.field("y").read(int());
        });
        c.token("b", |s| {
            s.pattern(pattern!("b"));
            let xs = s.field("xs").each(2).read(int());
            s.compute("y", xs);
        });
    });
    let error = b.build().unwrap_err();
    assert_eq!(error.kind(), BuildErrorKind::Handle);
    assert_eq!(error.call_site().unwrap().line(), line!() - 5);
}

//! What building retains: each distinct name and path once, for the life of
//! the process, and nothing else.
//!
//! `allocation-counter` replaces the global allocator of this test binary
//! and counts per thread, so the test harness does not disturb the figures.
use allocation_counter::measure;
use gecode_iris_build::{
    ExprExt, Int, SpecBuilder, eof, int, library, lit, name, over, pattern, range, ty,
};
use gecode_iris_core::{Library, LibraryValue, Params};
use std::time::Instant;

/// The names of the reader spec that [`build_and_read`] builds, one for each
/// kind of name.
#[derive(Clone)]
struct Names {
    param: String,
    ty: String,
    capture: String,
    field: String,
    local: String,
    record: String,
    nested: String,
    choice: String,
    tag: String,
    arm: String,
    computed: String,
    binder: String,
    namespace: String,
    constant: String,
}

impl Names {
    /// Distinct names that start with `prefix`.
    fn new(prefix: &str) -> Self {
        let name = |kind: &str| format!("{prefix}_{kind}");
        Self {
            param: name("param"),
            ty: name("type"),
            capture: name("capture"),
            field: name("field"),
            local: name("local"),
            record: name("record"),
            nested: name("nested"),
            choice: name("choice"),
            tag: name("tag"),
            arm: name("arm"),
            computed: name("computed"),
            binder: name("binder"),
            namespace: name("namespace"),
            constant: name("constant"),
        }
    }
}

/// Build one reader spec with every kind of name, read an input that it
/// accepts and one that its check rejects, fail to build another spec, and
/// drop it all.
fn build_and_read(names: &Names) {
    let b = SpecBuilder::new();
    let limit = b.param_or(&names.param, int(), 100);
    let small = b.define_type(&names.ty, |r| r.read(range(lit(0)..)));
    let size = b.capture(&names.capture, int());
    b.line(pattern!("size {size}"));
    let n = b.field(&names.field).read(range(lit(1)..));
    let twice = b.let_(&names.local, n * 2);
    let (records, (nested, (steps, step))) = b.field(&names.record).each(n).block(|r| {
        let nested = r.field(&names.nested).read(ty(&small));
        let steps = r
            .field("steps")
            .each(2)
            .block(|s| s.field("step").read(int()));
        (nested, steps)
    });
    let (choice, radius) = b.field(&names.choice).choice(|c| {
        c.token(&names.tag, |s| {
            s.pattern(pattern!("circle"));
            s.field("radius").read(int())
        })
    });
    let arm = b
        .sections(eof())
        .arms(|a| a.arm(&names.arm, &["ARM"]).optional().read(int()));
    let total = b.compute(
        &names.computed,
        over(records)
            .named(&names.binder)
            .sum(|r| r.get(nested) + over(r.get(steps)).sum(|s| s.get(step))),
    );
    b.check(total.le(limit) & size.ge(twice), "too large");
    b.check(
        total.le(library::<Int>(&names.namespace, &names.constant)),
        "above the constant",
    );
    b.check(choice.is(&names.tag), "a tag");
    b.check(name(&names.choice).is(&names.tag), "a written name");
    b.check(choice.get(radius).ge(0), "a radius");
    b.check(
        choice.member("radius").ge(lit(0).dynamic()),
        "a written member",
    );
    let constants = [(names.constant.as_str(), LibraryValue::Int(1000))];
    let library = Library::new(&names.namespace, constants).unwrap();
    let spec = b
        .build_with_libraries(&[library])
        .unwrap_or_else(|error| panic!("{error}"));
    let read = |input: &str| spec.read(input.as_bytes(), "input.txt", &Params::new());
    let data = read("size 4\n2\n1 2 3\n4 5 6\ncircle 7\nARM 8\n")
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(data.get(total), 21);
    assert_eq!(data.get(arm), Some(8));
    let error = read("size 4\n1\n99 2 3\ncircle 7\n").err().unwrap();
    assert!(error.to_string().contains("too large"), "{error}");

    let b = SpecBuilder::new();
    let field = b.field(&names.field).read(int());
    b.check(field.dynamic().is(&names.tag), "not a choice");
    assert!(b.build().is_err());
}

/// The bytes that `builds` builds with `names` leave allocated.
fn retained(names: &Names, builds: u32) -> i64 {
    measure(|| (0..builds).for_each(|_| build_and_read(names))).bytes_current
}

/// Build `builds` times, then as many times again, and return what each half
/// leaves allocated. The first half holds the names. A table that gained an
/// entry per build would have to grow in the second half too, even if it
/// doubles its capacity each time.
fn two_halves(names: &Names, builds: u32) -> (i64, i64) {
    (retained(names, builds), retained(names, builds))
}

#[test]
fn building_again_retains_nothing() {
    let names = Names::new("base");
    let (first, second) = two_halves(&names, 100);
    assert!(first > 0, "the names of the first build stay: {first}");
    assert_eq!(second, 0, "bytes that 100 more builds retain");

    // Each kind of name, renamed alone, is kept once. That its first build
    // retains memory shows that the measurement sees this kind.
    type Rename = fn(&mut Names);
    let kinds: [(&str, Rename); 15] = [
        ("param", |n| n.param = "new_param".into()),
        ("type", |n| n.ty = "new_type".into()),
        ("capture", |n| n.capture = "new_capture".into()),
        ("field", |n| n.field = "new_field".into()),
        ("local", |n| n.local = "new_local".into()),
        ("record", |n| n.record = "new_record".into()),
        ("nested field", |n| n.nested = "new_nested".into()),
        // A name that is interned already, on a path that is not.
        ("path", |n| n.nested.clone_from(&n.field)),
        ("choice", |n| n.choice = "new_choice".into()),
        ("tag", |n| n.tag = "new_tag".into()),
        ("arm", |n| n.arm = "new_arm".into()),
        ("computed field", |n| n.computed = "new_computed".into()),
        ("binder", |n| n.binder = "new_binder".into()),
        ("library namespace", |n| n.namespace = "new_library".into()),
        ("library constant", |n| n.constant = "new_constant".into()),
    ];
    for (kind, rename) in kinds {
        let mut renamed = names.clone();
        rename(&mut renamed);
        let first = retained(&renamed, 1);
        assert!(first > 0, "a new {kind} name stays: {first}");
        assert_eq!(retained(&renamed, 10), 0, "bytes a known {kind} retains");
    }
}

/// The same figures at the size of a long-lived host. Run it by hand:
/// `cargo test --release --locked -p gecode-iris-build --test memory --
/// --ignored --nocapture`.
#[test]
#[ignore = "a measurement; run it by hand in release"]
fn a_hundred_thousand_builds() {
    let start = Instant::now();
    let (first, second) = two_halves(&Names::new("many"), 100_000);
    println!(
        "the first 100,000 builds retain {first} bytes, the next 100,000 {second} ({:.1?})",
        start.elapsed()
    );
    assert_eq!(second, 0);
}

//! The printed text of every production, with parentheses only where
//! precedence needs them. Every text is what `iris fmt` writes, and parses.
use gecode_iris_build::{
    DynDepth, ExprExt, Int, Packing, Scope, SpecBuilder, big, bigint, bigint_range, ceil, chars,
    chars_of, decimal, discard_capture, distinct, eof, flatten, float, float_range, floor, int,
    layouts, library, lit, matrix, max, min, name, one_of, over, pattern, present, range, raw,
    rest, round, size, sum, ty, until, word,
};
use gecode_iris_core::{Library, LibraryValue};
use gecode_iris_syntax::{FormatOptions, LanguageVersion, format};

/// Check that `text` is what `iris fmt` writes with no line limit.
fn assert_formatted(text: &str) {
    let options = FormatOptions {
        line_width: 1_000_000,
    };
    let formatted = format(
        text.as_bytes(),
        "builder.iris",
        LanguageVersion::V1_0,
        options,
    )
    .unwrap_or_else(|error| panic!("{error:?}\n{text}"));
    assert_eq!(formatted, text);
}

#[track_caller]
fn assert_prints(build: impl FnOnce(&SpecBuilder), expected: &str) {
    let b = SpecBuilder::new();
    build(&b);
    let text = b.source();
    assert_eq!(text, expected);
    assert_formatted(&text);
    if let Err(error) = b.build() {
        panic!("{error}\n{expected}");
    }
}

#[test]
fn the_opening_job_shop() {
    assert_prints(
        |b| {
            let n = b.field("n").read(range(lit(1)..));
            b.field("jobs").each(n).line().block(|job| {
                let m = job.field("m").read(range(lit(0)..));
                let (_, machine) = job.field("steps").each(m).block(|step| {
                    let machine = step.field("machine").read(range(lit(0)..lit(m)));
                    step.field("duration").read(range(lit(0)..));
                    machine
                });
                job.check(distinct(machine), "machine used twice");
            });
        },
        "n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) \"machine used twice\"
}
",
    );
}

#[test]
fn settings_and_parameters() {
    assert_prints(
        |b| {
            b.format("demo")
                .comment(&["#", "%"])
                .stop("EOF")
                .ignore_blank_lines()
                .separators(",;");
            let k = b.param("k", int());
            let scale = b.param_or("scale", float(), 1.5);
            let x = b.field("x").read(range(lit(0)..=lit(k)));
            b.compute("y", lit(2.0) * scale);
            b.check(x.le(k), "too big");
        },
        "format \"demo\"
comment \"#\" \"%\"
stop \"EOF\"
ignore blank lines
separators \",;\"
param k: int
param scale: float = 1.5
x: 0..k
y = 2.0 * scale
check x <= k \"too big\"
",
    );
}

#[test]
fn scalars() {
    assert_prints(
        |b| {
            b.field("a").read(int().subtract(1));
            b.field("b").read(range(..lit(5)));
            b.field("c").read(range(..=lit(5)));
            b.field("d").read(range(lit(-3)..lit(3)));
            b.field("e").read(bigint());
            b.field("f").read(decimal(2).unbounded());
            b.field("g").read(decimal(2).le(500));
            b.field("h").read(decimal(1).within(lit(0)..lit(10)));
            b.field("i").read(word());
            b.field("j").read(one_of(&["a", "b"]));
            b.field("k").read(one_of(&["x", "y"]).as_indices_from(1));
            b.field("l").line().read(rest());
        },
        "a: int subtract 1
b: ..<5
c: ..5
d: -3..<3
e: bigint
f: decimal places 2
g: decimal places 2 <= 500
h: decimal places 1 in 0..<10
i: word
j: one of \"a\" | \"b\"
k: one of \"x\" | \"y\" as indices from 1
l: line rest
",
    );
}

#[test]
fn ranges_read_the_type_of_their_ends() {
    assert_prints(
        |b| {
            let lo = b.field("lo").read(float());
            b.field("x").read(float_range(lit(lo)..=lit(1.5)));
            b.field("y").read(float_range(..lit(0.0)));
            b.field("z").read(bigint_range(big(1)..big(9)));
        },
        "lo: float
x: lo..1.5
y: ..<0.0
z: 1n..<9n
",
    );
}

#[test]
fn arrays_and_their_prefixes() {
    assert_prints(
        |b| {
            let n = b.field("n").read(int());
            let (r, i) = b.field("a").each(n).each_as(n);
            r.read(range(lit(0)..=lit(i)));
            b.field("b").count(lit(0)..).read(int());
            b.field("c").open().line().read(raw());
            b.field("d").until_blank().line().read(raw());
            b.field("e").until_blank_or_eof().line().read(raw());
            b.field("f").until("END").read(word());
            b.field("g").until_number(-1).read(int());
            b.field("h").until_bigint("0").read(bigint());
            b.field("k").line().read(chars());
            b.field("l").line().read(chars_of("ab").as_indices_from(0));
        },
        "n: int
a: [n] [n as i] 0..i
b: [0..] int
c: [] line raw
d: [until blank] line raw
e: [until blank or eof] line raw
f: [until \"END\"] word
g: [until -1] int
h: [until 0n] bigint
k: line chars
l: line chars \"ab\" as indices from 0
",
    );
}

#[test]
fn matrices_and_layouts() {
    assert_prints(
        |b| {
            let n = b.field("n").read(int());
            b.field("a").read(matrix(n, n, int()));
            b.field("b").read(matrix(n, lit(2), float()).strict());
            b.field("c").read(matrix(n, n, int()).wrapped());
            let layout = b.field("layout").read(layouts(&[
                ("FULL", Packing::Full),
                ("LOWER_ROW", Packing::LowerDiagonalByRows),
            ]));
            b.field("d").read(matrix(n, n, int()).layout(layout));
        },
        "n: int
a: matrix[n, n] int
b: matrix[n, 2] float strict
c: matrix[n, n] int wrapped
layout: layouts {
  \"FULL\" => full
  \"LOWER_ROW\" => lower diagonal by rows
}
d: matrix[n, n] int layout layout
",
    );
}

#[test]
fn line_statements_and_patterns() {
    assert_prints(
        |b| {
            b.expect("p");
            b.skip_blank_lines();
            let vars = b.capture("vars", range(lit(0)..));
            let clauses = b.capture("clauses", range(lit(0)..));
            b.line(pattern!("p cnf {vars} {clauses}"));
            let t = b.capture("t", int());
            b.line(pattern!(
                "size={s}x{t} {{literal}} ...",
                s = discard_capture(int())
            ));
            b.line_block(|l| {
                l.expect("q");
                l.field("w").read(int());
            });
            b.line_of("*");
            b.field("h").pattern(|h| {
                let a = h.capture("a", int());
                h.pattern(pattern!("a={a}"));
            });
        },
        "expect \"p\"
skip blank lines
line \"p cnf {vars:0..} {clauses:0..}\"
line \"size={_:int}x{t:int} {{literal}} ...\"
line {
  expect \"q\"
  w: int
}
line of \"*\"
h: line \"a={a:int}\"
",
    );
}

#[test]
fn a_capture_reader_is_escaped_inside_its_pattern() {
    assert_prints(
        |b| {
            let x = b.capture("x", one_of(&["a", "b\\c"]));
            b.line(pattern!("{x} \"{y}", y = discard_capture(one_of(&["q"]))));
        },
        r#"line "{x:one of \"a\" | \"b\\\\c\"} \"{_:one of \"q\"}"
"#,
    );
}

#[test]
fn types_blocks_and_conditionals() {
    assert_prints(
        |b| {
            let size = b.define_type("Size", |r| r.read(range(lit(1)..lit(37))));
            let row = b.define_type("Row", |r| r.each(lit(3)).read(int()));
            let flag = b.field("flag").read(size.scalar());
            b.field("r").read(ty(&row));
            b.field("empty").block(|_| ());
            b.discard().read(int());
            b.field("v").if_(
                flag.gt(3),
                |t| {
                    t.block(|s| {
                        s.field("z").read(word());
                    })
                    .0
                },
                |e| {
                    e.block(|s| {
                        s.field("z").read(word());
                    })
                    .0
                },
            );
        },
        "type Size = 1..<37
type Row = [3] int
flag: Size
r: Row
empty: {}
_: int
v: if flag > 3 then {
  z: word
} else {
  z: word
}
",
    );
}

#[test]
fn keyed_rows_and_choices() {
    assert_prints(
        |b| {
            let n = b.field("n").read(int());
            b.field("rows").keyed(n, "id", 1, |row| {
                row.field("id").read(int());
                row.field("value").read(int());
            });
            b.field("shape").choice(|c| {
                c.line("circle", |s| {
                    s.pattern(pattern!("circle"));
                    s.field("r").read(float());
                });
                c.line("box", |s| {
                    let w = s.capture("w", int());
                    s.pattern(pattern!("box {w}"));
                });
                c.otherwise("other", |s| {
                    s.field("text").line().read(raw());
                });
            });
        },
        "n: int
rows: keyed n by id from 1 line {
  id: int
  value: int
}
shape: choice {
  line \"circle\" => circle {
    r: float
  }
  line \"box {w:int}\" => box {}
  otherwise => other {
    text: line raw
  }
}
",
    );
}

#[test]
fn sections_and_their_arms() {
    assert_prints(
        |b| {
            let n = b.field("n").read(int());
            b.sections(until("END")).skip_other().arms(|a| {
                a.arm("name", &["NAME"]).read(rest());
                a.arm("size", &["SIZE", "DIM"]).optional().read(int());
                a.arm("note", &["NOTE"]).many().read(rest());
                a.arm("w", &["W"]).read_or(int(), 0);
                a.arm("data", &["DATA"]).required_when(n.gt(0)).block(|d| {
                    d.field("values").each(n).read(int());
                });
                a.arm("tail", &["TAIL"]).after(|r| r.line().read(raw()));
                a.arm("slot", &["SLOT"]).keyed(1, n).read(int());
                a.arm("full", &["FULL"]).keyed(1, n).read_or(int(), 7);
            });
        },
        "n: int
sections until \"END\" skip other {
  name: \"NAME\" rest
  optional size: \"SIZE\" | \"DIM\" int
  many note: \"NOTE\" rest
  w: \"W\" int default 0
  required when n > 0 data: \"DATA\" {
    values: [n] int
  }
  tail: after \"TAIL\" line raw
  slot: \"SLOT\" keyed 1..n of int
  full: \"FULL\" keyed 1..n of int default 7
}
",
    );
}

#[test]
fn arms_that_read_the_rest_of_the_label_line() {
    assert_prints(
        |b| {
            let pair = b.define_type("Pair", |r| r.each(2).read(int()));
            b.sections(eof()).arms(|a| {
                a.arm("size", &["SIZE"]).inline(|r| r.each(2).read(int()));
                a.arm("boxes", &["BOX"]).many().inline(|r| {
                    r.open().block(|s| {
                        s.field("w").read(int());
                    })
                });
                a.arm("move", &["MOVE"]).optional().inline(|r| {
                    r.choice(|c| {
                        c.token("go", |s| {
                            s.pattern(pattern!("go"));
                        });
                    })
                });
                a.arm("grid", &["GRID"]).read(matrix(1, 2, int()));
                a.arm("title", &["TITLE"]).read(raw());
                a.arm("slot", &["SLOT"]).keyed(1, 2).read(ty(&pair));
                a.arm("row", &["ROW"])
                    .keyed(1, 2)
                    .inline(|r| r.each(2).read(int()));
                a.discard(&["SKIP"]).inline(|r| r.each(2).read(int()));
                a.discard(&["NOTE"]).many().after(|r| r.line().read(rest()));
                a.discard(&["OLD"]).keyed(1, 2).read(int());
                a.discard(&["OLDER"]).keyed(1, 2).read_or(int(), 0);
                a.discard(&["OLDEST"])
                    .keyed(1, 2)
                    .inline(|r| r.each(2).read(int()));
                a.discard(&["LAST"]).keyed(1, 2).block(|s| {
                    s.field("x").read(int());
                });
            });
        },
        "type Pair = [2] int
sections until eof {
  size: \"SIZE\" [2] int
  many boxes: \"BOX\" [] {
    w: int
  }
  optional move: \"MOVE\" choice {
    \"go\" => go {}
  }
  grid: \"GRID\" matrix[1, 2] int
  title: \"TITLE\" raw
  slot: \"SLOT\" keyed 1..2 of Pair
  row: \"ROW\" keyed 1..2 of [2] int
  _: \"SKIP\" [2] int
  many _: after \"NOTE\" line rest
  _: \"OLD\" keyed 1..2 of int
  _: \"OLDER\" keyed 1..2 of int default 0
  _: \"OLDEST\" keyed 1..2 of [2] int
  _: \"LAST\" keyed 1..2 of {
    x: int
  }
}
",
    );
}

#[test]
fn sections_until_the_end_of_the_input() {
    assert_prints(
        |b| {
            b.sections(eof()).arms(|a| {
                a.arm("x", &["X"]).read(int());
            });
        },
        "sections until eof {
  x: \"X\" int
}
",
    );
}

#[test]
fn instances_with_a_count_and_a_key() {
    assert_prints(
        |b| {
            let n = b.field("n").read(int());
            b.instances(|i| {
                i.count(n);
                let id = i.field("id").read(word());
                i.key(id);
                i.field("x").read(int());
            });
        },
        "n: int
instances n key id {
  id: word
  x: int
}
",
    );
}

#[test]
fn a_count_named_key_keeps_its_parentheses() {
    assert_prints(
        |b| {
            let key = b.field("key").read(int());
            b.instances(|i| {
                i.count(key);
                i.field("x").read(int());
            });
        },
        "key: int
instances (key) {
  x: int
}
",
    );
}

#[test]
fn expressions_print_the_parentheses_precedence_needs() {
    assert_prints(
        |b| {
            let x = b.field("x").read(int());
            let y = b.field("y").read(int());
            let f = b.field("f").read(float());
            let xs = b.field("xs").each(x).read(int());
            b.compute("a", (x + y) * (x - y) % 3);
            b.compute("b", x - (y - 1));
            b.compute("c", -(x + 1));
            b.compute("d", x.lt(y) & !(y.eq(2) | x.ne(1)));
            b.compute("e", (x + 1).ge(y * 2));
            b.compute("g", floor(f) + ceil(f) + round(f / 2.0));
            b.compute("h", size(xs) + sum(xs) + min(xs) + max(xs));
            let grid = b.field("grid").each(x).each(x).read(int());
            b.compute("k", present(x) & distinct(flatten(grid)));
            b.compute("l", xs.at(x - 1) + lit(i64::MIN));
            b.compute("m", big("-12") + big(34));
            b.compute("o", lit("text").eq("a\"b"));
            b.compute("p", over(xs).filter(|v| v.gt(0)).all(|v| v.lt(x)));
            b.compute("q", over(xs).named("v").any(|v| v.eq(y)));
            b.compute("r", over(xs).sum(|v| v * over(xs).sum(|w| w)));
            b.let_("s", x * 2);
        },
        "x: int
y: int
f: float
xs: [x] int
a = (x + y) * (x - y) % 3
b = x - (y - 1)
c = -(x + 1)
d = x < y && !(y == 2 || x != 1)
e = x + 1 >= y * 2
g = floor(f) + ceil(f) + round(f / 2.0)
h = size(xs) + sum(xs) + min(xs) + max(xs)
grid: [x] [x] int
k = present(x) && distinct(flatten(grid))
l = xs[x - 1] + -9223372036854775808
m = -12n + 34n
o = \"text\" == \"a\\\"b\"
p = all(x2 in xs where x2 > 0: x2 < x)
q = any(v in xs: v == y)
r = sum(x3 in xs: x3 * sum(x4 in xs: x4))
let s = x * 2
",
    );
}

#[test]
fn records_tags_and_library_constants() {
    let b = SpecBuilder::new();
    let (shape, r) = b.field("shape").choice(|c| {
        c.token("circle", |s| {
            s.pattern(pattern!("circle"));
            s.field("r").read(int())
        })
    });
    b.check(shape.is("circle"), "a circle");
    b.check(shape.get(r).ge(0), "positive");
    b.check(shape.member("r").ge(lit(0).dynamic()), "positive");
    b.check(name("shape").is("circle"), "named");
    b.check(lit(1).le(library::<Int>("Gecode", "max_int")), "bounded");
    let text = b.source();
    assert_eq!(
        text,
        "shape: choice {
  \"circle\" => circle {
    r: int
  }
}
check shape is circle \"a circle\"
check shape.r >= 0 \"positive\"
check shape.r >= 0 \"positive\"
check shape is circle \"named\"
check 1 <= Gecode.max_int \"bounded\"
"
    );
    assert_formatted(&text);
    let library = Library::new(
        "Gecode",
        [("max_int", LibraryValue::Int(i64::from(i32::MAX)))],
    )
    .unwrap();
    b.build_with_libraries(&[library]).unwrap();
}

#[test]
fn a_field_in_another_record_is_named_by_its_path() {
    let b = SpecBuilder::new();
    let (_, x) = b.field("header").block(|h| h.field("x").read(int()));
    b.field("body").block(|body| {
        body.compute("twice", x * 2);
    });
    b.compute("again", x + 1);
    assert_eq!(
        b.source(),
        "header: {
  x: int
}
body: {
  twice = header.x * 2
}
again = header.x + 1
"
    );
    b.build().unwrap();
}

/// Nested closures recurse in the caller; the builder's printing does not.
#[test]
fn deep_nesting_prints_without_recursion() {
    fn nest(scope: &Scope<DynDepth>, depth: usize) {
        if depth == 0 {
            scope.field("leaf").read(int());
        } else {
            scope.field("r").block(|inner| nest(inner, depth - 1));
        }
    }
    let run = || {
        let b = SpecBuilder::new();
        b.field("top")
            .open()
            .each(1)
            .each(1)
            .each(1)
            .each(1)
            .each(1)
            .each(1)
            .each(1)
            .each(1)
            .block(|s| nest(s, 200));
        let text = b.source();
        assert_eq!(text.matches("r: {").count(), 200);
        assert_formatted(&text);
        b.build().unwrap();
    };
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_binder_over_a_projected_field_starts_its_paths_at_its_elements() {
    assert_prints(
        |b| {
            let n = b.field("n").read(int());
            let (jobs, (steps, machine)) = b.field("jobs").each(n).block(|job| {
                job.field("steps")
                    .each(n)
                    .block(|step| step.field("machine").read(int()))
            });
            b.check(
                over(jobs).named("job").all(|job| {
                    over(job.get(steps))
                        .named("step")
                        .all(|step| step.get(machine).lt(n))
                }),
                "machine",
            );
        },
        "n: int
jobs: [n] {
  steps: [n] {
    machine: int
  }
}
check all(job in jobs: all(step in job.steps: step.machine < n)) \"machine\"
",
    );
}

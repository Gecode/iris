//! The Rust text of each production, the handles of a builder program, its
//! imports and lints, and each identifier rule.
use gecode_iris_gen::{Language, builder_code};
use gecode_iris_sema::analyze;
use gecode_iris_syntax::{LanguageVersion, parse};

mod equal_operands;

fn code(source: &str) -> String {
    let parsed = parse(source.as_bytes(), "test.iris", LanguageVersion::V1_0).unwrap();
    let analysis = analyze(&parsed);
    builder_code(&parsed, &analysis, Language::Rust).expect("the spec is accepted")
}

/// Whether the builder of each spec holds its expected statements, in order.
#[track_caller]
fn assert_statements(cases: &[(&str, &[&str])]) {
    for (source, statements) in cases {
        let code = code(source);
        let lines: Vec<&str> = code.lines().map(str::trim).collect();
        let found = lines
            .windows(statements.len())
            .any(|window| window == *statements);
        assert!(found, "{source:?} lacks {statements:?} in:\n{code}");
    }
}

/// An escape in a pattern's blanks is a blank of the pattern, never a
/// backslash.
#[test]
fn escapes_in_the_blanks_of_a_pattern_are_decoded() {
    assert_statements(&[
        (
            "line \"a\\tb\\u{20}c {n:int}\"\n",
            &["b.line(pattern!(\"a\\tb c {n}\"));"],
        ),
        (
            "sections until \"\\tEND\" {\n  x: \"x\" int\n}\n",
            &["let r1 = b.sections(until(\"\\tEND\"));"],
        ),
    ]);
}

/// Indentation wider than a line leaves a call as it is; it does not name
/// its argument again and again.
#[test]
fn calls_past_the_line_width_are_written() {
    let depth = 24;
    let open: String = (0..depth)
        .map(|level| format!("c{level}: choice {{\n\"t{level}\" => t{level} {{\n"))
        .collect();
    let deep = code(&format!("{open}v: int\n{}", "}\n}\n".repeat(depth)));
    assert!(deep.contains("\"c23\""), "{deep}");
}

#[test]
fn settings() {
    assert_statements(&[
        ("format \"demo\"\n", &["b.format(\"demo\");"]),
        ("comment \"c\" \"%\"\n", &["b.comment(&[\"c\", \"%\"]);"]),
        ("stop \"EOF\"\n", &["b.stop(\"EOF\");"]),
        ("ignore blank lines\n", &["b.ignore_blank_lines();"]),
        ("separators \",\"\n", &["b.separators(\",\");"]),
        (
            "param scale: int = 2\nx = scale\n",
            &["let scale = b.param_or(\"scale\", int(), 2);"],
        ),
    ]);
}

#[test]
fn scalar_readers() {
    assert_statements(&[
        (
            "n: 1..\n",
            &["let n = b.field(\"n\").read(range(lit(1)..));"],
        ),
        (
            "n: int\nx: 0..<n\n",
            &["let x = b.field(\"x\").read(range(lit(0)..lit(n)));"],
        ),
        (
            "y: ..0\n",
            &["let y = b.field(\"y\").read(range(..=lit(0)));"],
        ),
        (
            "z: 1n..\n",
            &["let z = b.field(\"z\").read(bigint_range(lit(big(\"1\"))..));"],
        ),
        (
            "f: -1.5..1.5\n",
            &["let f = b.field(\"f\").read(float_range(lit(-1.5)..=lit(1.5)));"],
        ),
        (
            "a: 0.. subtract 1\n",
            &["let a_2 = b.field(\"a\").read(range(lit(0)..).subtract(1));"],
        ),
        (
            "d: decimal places 1 > 0\n",
            &["let d = b.field(\"d\").read(decimal(1).gt(0));"],
        ),
        (
            "w: line rest\n",
            &["let w = b.field(\"w\").line().read(rest());"],
        ),
        (
            "k: one of \"a\" | \"b\" as indices from 1\n",
            &["let k = b.field(\"k\").read(one_of(&[\"a\", \"b\"]).as_indices_from(1));"],
        ),
        (
            "cs: line chars \"ab\" as indices from 0\n",
            &["let cs = b.field(\"cs\").line().read(chars_of(\"ab\").as_indices_from(0));"],
        ),
        (
            "r: line raw\n",
            &["let r_2 = b.field(\"r\").line().read(raw());"],
        ),
        ("_: word\n", &["b.discard().read(word());"]),
        (
            "type Count = 1..\nn: Count\n",
            &[
                "let count = b.define_type(\"Count\", |r| r.read(range(lit(1)..)));",
                "let n = b.field(\"n\").read(ty(&count));",
            ],
        ),
    ]);
}

#[test]
fn arrays_and_matrices() {
    assert_statements(&[
        (
            "n: int\nxs: [n] int\n",
            &["let xs = b.field(\"xs\").each(n).read(int());"],
        ),
        (
            "ys: [] line int\n",
            &["let ys = b.field(\"ys\").open().line().read(int());"],
        ),
        (
            "zs: [until 0] int\n",
            &["let zs = b.field(\"zs\").until_number(0).read(int());"],
        ),
        (
            "ws: [until \"end\"] word\n",
            &["let ws = b.field(\"ws\").until(\"end\").read(word());"],
        ),
        (
            "ns: [until -1] int\n",
            &["let ns = b.field(\"ns\").until_number(-1).read(int());"],
        ),
        (
            "bs: [until blank] line int\n",
            &["let bs = b.field(\"bs\").until_blank().line().read(int());"],
        ),
        (
            "n: int\nps: [n as i] { v: int, check v >= i \"order\" }\n",
            &[
                "let (r1, i_2) = b.field(\"ps\").each_as(n);",
                "let (ps, v) = r1.block(|s| {",
                "let v = s.field(\"v\").read(int());",
                "s.check(v.ge(i_2), \"order\");",
                "v",
                "});",
            ],
        ),
        (
            "n: int\nm: matrix[n, n] 0.. strict\n",
            &["let m = b.field(\"m\").read(matrix(n, n, range(lit(0)..)).strict());"],
        ),
        (
            "n: int\ng: matrix[n, n] int wrapped\n",
            &["let g = b.field(\"g\").read(matrix(n, n, int()).wrapped());"],
        ),
        (
            "type Order = layouts { \"L\" => lower by rows }\norder: Order\n\
             lm: matrix[2, 2] int layout order\n",
            &[
                "let order = b.define_type(\"Order\", |r| r.read(layouts(&[(\"L\", Packing::LowerByRows)])));",
                "let order_2 = b.field(\"order\").read(ty(&order));",
                "let lm = b.field(\"lm\").read(matrix(2, 2, int()).layout(order_2));",
            ],
        ),
        (
            "ks: keyed 2 by id from 1 line { id: int, x: int }\n",
            &[
                "let (ks, (id, x)) = b.field(\"ks\").keyed(2, \"id\", 1, |s| {",
                "let id = s.field(\"id\").read(int());",
                "let x = s.field(\"x\").read(int());",
                "(id, x)",
                "});",
            ],
        ),
    ]);
}

#[test]
fn line_statements() {
    assert_statements(&[
        ("expect \"go\"\n", &["b.expect(\"go\");"]),
        ("skip blank lines\n", &["b.skip_blank_lines();"]),
        ("line of \"*\"\n", &["b.line_of(\"*\");"]),
        (
            "line \"{a:int} and {_:word}\"\n",
            &[
                "let a_2 = b.capture(\"a\", int());",
                "let p2 = pattern!(\"{a_2} and {d1}\", d1 = discard_capture(word()));",
                "b.line(p2);",
            ],
        ),
        (
            "line { u: int, v: int }\n",
            &[
                "let (u, v) = b.line_block(|s| {",
                "let u = s.field(\"u\").read(int());",
                "let v = s.field(\"v\").read(int());",
                "(u, v)",
                "});",
            ],
        ),
    ]);
}

#[test]
fn sections() {
    let source = "n: int\nsections until eof skip other {\n  optional title: \"T\" word\n  \
                  many notes: \"N\" int\n  w: \"W\" int default 3\n  \
                  required when n > 1 k: \"K\" int\n  pts: after \"P\" [n] line int\n}\n";
    assert_statements(&[(
        source,
        &[
            "let (title, notes, w, k, pts) = b.sections(eof()).skip_other().arms(|a| {",
            "let title = a.arm(\"title\", &[\"T\"]).optional().read(word());",
            "let notes = a.arm(\"notes\", &[\"N\"]).many().read(int());",
            "let w = a.arm(\"w\", &[\"W\"]).read_or(int(), 3);",
            "let k = a.arm(\"k\", &[\"K\"]).required_when(n.gt(1)).read(int());",
            "let pts = a.arm(\"pts\", &[\"P\"]).after(|r| r.each(n).line().read(int()));",
            "(title, notes, w, k, pts)",
            "});",
        ],
    )]);
    // A discarded arm keeps no value, so it binds nothing.
    assert_statements(&[(
        "sections until eof {\n  _: \"T\" word\n  n: \"N\" int\n}\n",
        &[
            "let n = b.sections(eof()).arms(|a| {",
            "a.discard(&[\"T\"]).read(word());",
            "a.arm(\"n\", &[\"N\"]).read(int())",
            "});",
        ],
    )]);
}

#[test]
fn choices_and_conditionals() {
    assert_statements(&[
        (
            "v: choice {\n  \"p\" => p { q: int }\n  otherwise => none {}\n}\n",
            &[
                "let (v, q) = b.field(\"v\").choice(|c| {",
                "let q = c.token(\"p\", |s| {",
                "s.pattern(pattern!(\"p\"));",
                "s.field(\"q\").read(int())",
                "});",
                "c.otherwise(\"none\", |_| {});",
                "q",
                "});",
            ],
        ),
        (
            "n: int\nc: if n > 1 then int else 0..\n",
            &[
                "let r1 = b.field(\"c\");",
                "let (c_2, _) = r1.if_(n.gt(1), |r| r.read(int()), |r| r.read(range(lit(0)..)));",
            ],
        ),
    ]);
}

#[test]
fn instances() {
    assert_statements(&[(
        "instances key name {\n  name: word\n  x: int\n}\n",
        &[
            "let (name_2, x) = b.instances(|i| {",
            "let name_2 = i.field(\"name\").read(word());",
            "let x = i.field(\"x\").read(int());",
            "i.key(name_2);",
            "(name_2, x)",
            "});",
        ],
    )]);
}

#[test]
fn expressions() {
    let declarations = "x: int\nxs: [2] int\nv: choice { \"p\" => p {} }\n";
    let cases: &[(&str, &str)] = &[
        (
            "total = sum(xs) * 2",
            "let total = b.compute(\"total\", sum(xs) * 2);",
        ),
        ("let half = x / 2", "b.let_(\"half\", x / 2);"),
        (
            "check x >= 0 && !(x < 0) \"sign\"",
            "b.check(x.ge(0) & (!x.lt(0)), \"sign\");",
        ),
        // `!` on a literal stays in the spec; Rust would fold it.
        (
            "check x > 0 && !(!false) \"not\"",
            "b.check(x.gt(0) & (!(!lit(false))), \"not\");",
        ),
        ("check !true \"true\"", "b.check(!lit(true), \"true\");"),
        (
            "check v is p || x == 1 \"tag\"",
            "b.check(v.is(\"p\") | x.eq(1), \"tag\");",
        ),
        (
            "s = sum(e in xs where e > 0: e % 3)",
            "let s_2 = b.compute(\"s\", over(xs).filter(|e| e.gt(0)).sum(|e| e % 3));",
        ),
        (
            "a = any(e in xs: e == 0)",
            "let a_2 = b.compute(\"a\", over(xs).any(|e| e.eq(0)));",
        ),
        (
            "m = max(xs) + min(xs) + size(xs)",
            "let m = b.compute(\"m\", max(xs) + min(xs) + size(xs));",
        ),
        (
            "f = floor(1.5) + ceil(2.5) + round(0.5)",
            "let f = b.compute(\"f\", floor(1.5) + ceil(2.5) + round(0.5));",
        ),
        (
            "d = distinct(xs)",
            "let d = b.compute(\"d\", distinct(xs));",
        ),
        (
            "check all(e in xs: e > 0) at xs \"positive\"",
            "b.check_at(over(xs).all(|e| e.gt(0)), xs, \"positive\");",
        ),
    ];
    for (statement, expected) in cases {
        assert_statements(&[(&format!("{declarations}{statement}\n"), &[expected])]);
    }
}

#[test]
fn handles_follow_the_success_schema() {
    let code = code(
        "stations: [2] {\n  sections until \"END\" { optional elevation: \"E\" int }\n  \
         check present(elevation) \"missing\"\n}\nlet twice = 2\n",
    );
    assert!(
        code.contains("pub stations_elevation: Field<Int, D1>,"),
        "{code}"
    );
    assert!(
        code.contains("stations_elevation: b.required(elevation),"),
        "{code}"
    );
    assert!(!code.contains("pub twice"), "{code}");
}

#[test]
fn imports_name_what_the_program_uses() {
    let floats = code("n: 1..\nxs: [n] float\n");
    assert!(
        floats.starts_with(
            "use gecode_iris::build::{D1, Field, Float, Int, SpecBuilder, float, lit, range};\n"
        ),
        "{floats}"
    );
    // The bounds of a decimal are its own methods, not those of `ExprExt`.
    let compared = code("n: int\nx: decimal places 2 <= n\ny = x <= n\n");
    assert!(
        compared.starts_with(
            "use gecode_iris::build::{Bool, ExprExt, Field, Int, SpecBuilder, decimal, int};\n"
        ),
        "{compared}"
    );
    let bounded = code("n: int\nx: decimal places 2 <= n\n");
    assert!(
        bounded.starts_with("use gecode_iris::build::{Field, Int, SpecBuilder, decimal, int};\n"),
        "{bounded}"
    );
    // A range's `..` is no method call, so the literal after it is imported.
    let below = code("x: ..0\n");
    assert!(
        below.starts_with("use gecode_iris::build::{Field, Int, SpecBuilder, lit, range};\n"),
        "{below}"
    );
}

#[test]
fn a_wide_argument_that_ends_with_a_closure_puts_its_body_in_a_block() {
    assert_statements(&[(
        "n: int\nm: int\njobs: [n] { steps: [m] { machine: int, duration: int } }\n\
         check all(job in jobs: size(job.steps) == m && all(s in job.steps: s.duration >= 0)) \"sizes\"\n",
        &[
            "b.check(",
            "e1.all(|job| {",
            "size(job.get(steps)).eq(m) & over(job.get(steps)).all(|s_2| s_2.get(duration).ge(0))",
            "}),",
            "\"sizes\",",
            ");",
        ],
    )]);
}

#[test]
fn clippy_hazards_are_avoided_or_allowed_by_name() {
    assert_statements(&[
        // `clippy::erasing_op` and `clippy::identity_op` evaluate bare literals.
        (
            "x: int\ny = x * 0\n",
            &["let y = b.compute(\"y\", x * lit(0));"],
        ),
        (
            "x: int\ny = x * 1\n",
            &["let y = b.compute(\"y\", x * lit(1));"],
        ),
        // `clippy::precedence`.
        (
            "x: int\ny = x + 1 > 0 && x > 0\n",
            &["let y = b.compute(\"y\", (x + lit(1)).gt(0) & x.gt(0));"],
        ),
    ]);
    let code = code("y = 3.14\n");
    assert!(
        code.contains("#[allow(clippy::approx_constant)]\n"),
        "{code}"
    );
    assert!(!self::code("x: int\n").contains("#[allow"));
}

#[test]
fn only_equal_operands_carry_the_eq_op_allowance() {
    for expression in equal_operands::EQUAL {
        let code = code(&equal_operands::spec(expression));
        assert!(code.contains("#[allow(clippy::eq_op)]\n"), "{code}");
    }
    for expression in equal_operands::DIFFERENT {
        let code = code(&equal_operands::spec(expression));
        assert!(!code.contains("clippy::eq_op"), "{code}");
    }
}

#[test]
fn identifiers_are_snake_case_and_avoid_keywords_and_the_api() {
    // Closure parameters such as `a`, `c` and `i` and the builder API are taken.
    assert_statements(&[
        (
            "camelCase: int\n",
            &["let camel_case = b.field(\"camelCase\").read(int());"],
        ),
        ("fn: int\n", &["let fn_2 = b.field(\"fn\").read(int());"]),
        ("b: int\n", &["let b_2 = b.field(\"b\").read(int());"]),
        (
            "over: int\n",
            &["let over_2 = b.field(\"over\").read(int());"],
        ),
    ]);
}

#[test]
fn a_handle_named_like_a_keyword_is_a_raw_field_of_the_handles() {
    let code = code("fn: int\nself: int\n");
    assert!(code.contains("pub r#fn: Field<Int>,"), "{code}");
    assert!(code.contains("pub self_: Field<Int>,"), "{code}");
}

#[test]
fn other_languages_name_the_task_of_their_builder() {
    let parsed = parse(b"x: int\n", "test.iris", LanguageVersion::V1_0).unwrap();
    let analysis = analyze(&parsed);
    for language in Language::ALL {
        if !matches!(
            language,
            Language::Rust
                | Language::Python
                | Language::TypeScript
                | Language::Cpp
                | Language::Java
        ) {
            let error = builder_code(&parsed, &analysis, *language).unwrap_err();
            assert!(error.to_string().contains("v1-0"), "{error}");
        }
    }
}

#[test]
fn deep_blocks_raise_the_recursion_limit() {
    let nested = |depth: usize| -> String {
        let open: String = (0..depth).map(|level| format!("b{level}: {{\n")).collect();
        format!("{open}v: int\n{}", "}\n".repeat(depth))
    };
    // Analysis of a deep spec needs more than a test thread's stack in a
    // debug build.
    let deep = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || code(&nested(120)))
        .unwrap()
        .join()
        .unwrap();
    // rustc instantiates each closure inside the one around it.
    assert!(deep.starts_with("#![recursion_limit = \"4096\"]\n\nuse "));
    assert!(code(&nested(50)).starts_with("use "));
}

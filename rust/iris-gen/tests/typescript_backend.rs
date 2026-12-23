//! The TypeScript text of each production, the handles of a builder program,
//! its imports and lints, and each identifier and layout rule that the
//! backend takes from oxfmt, oxlint and the types of `gecode-iris/build`.
//! `gecode-iris`'s `builder_round_trip_typescript` test runs oxfmt, oxlint
//! and tsc on the programs of every 1.0 case and runs them.
use gecode_iris_gen::{Language, ViewError, builder_code};
use gecode_iris_sema::analyze;
use gecode_iris_syntax::{LanguageVersion, parse};

fn program(source: &str) -> Result<String, ViewError> {
    let parsed = parse(source.as_bytes(), "test.iris", LanguageVersion::V1_0).unwrap();
    let analysis = analyze(&parsed);
    builder_code(&parsed, &analysis, Language::TypeScript)
}

fn code(source: &str) -> String {
    program(source).expect("the spec is accepted")
}

/// Whether the builder of each spec holds its expected lines, in order, with
/// their indentation relative to the first of them.
#[track_caller]
fn assert_statements(cases: &[(&str, &[&str])]) {
    for (source, statements) in cases {
        let code = code(source);
        let lines: Vec<&str> = code.lines().collect();
        let found = lines.windows(statements.len()).any(|window| {
            let indent = window[0].len() - window[0].trim_start().len();
            window
                .iter()
                .zip(*statements)
                .all(|(line, expected)| line.get(indent..) == Some(*expected))
        });
        assert!(found, "{source:?} lacks {statements:?} in:\n{code}");
    }
}

/// An int literal of a reader beyond the safe integers is a `bigint`, which
/// the builder takes there.
#[test]
fn reader_ints_beyond_the_safe_integers_are_bigints() {
    let source = "i: [until -9223372036854775808] int\n\
                  b: line chars \"ab\" as indices from 9007199254740993\n\
                  c: one of \"x\" | \"y\" as indices from 9007199254740993\n\
                  n: int\nk: keyed n by id from 9007199254740993 line { id: int }\n\
                  j: [until -5] int\n";
    let code = code(source);
    for expected in [
        ".untilNumber(-9223372036854775808n)",
        ".asIndicesFrom(9007199254740993n)",
        "oneOf([\"x\", \"y\"]).asIndicesFrom(9007199254740993n)",
        ".keyed(n, \"id\", 9007199254740993n, ",
        ".untilNumber(-5)",
    ] {
        assert!(code.contains(expected), "{expected} in:\n{code}");
    }
    assert!(!code.contains("intLit"), "{code}");
}

#[test]
fn the_program_exports_its_handles_and_a_builder_and_prints_its_source() {
    let source = "n: int\njobs: [n] line {\n  m: int\n  \
                  steps: [m] { machine: 0..<m, duration: 0.. }\n}\n";
    let expected = r#"import { int, range, SpecBuilder, type Field } from "gecode-iris/build";

export interface Handles {
  readonly n: Field<"int", 0, "required">;
  readonly jobs: Field<"record", 1, "required">;
  readonly jobs_m: Field<"int", 1, "required">;
  readonly jobs_steps: Field<"record", 2, "required">;
  readonly jobs_steps_machine: Field<"int", 2, "required">;
  readonly jobs_steps_duration: Field<"int", 2, "required">;
}

export function builder(): [SpecBuilder, Handles] {
  const b = new SpecBuilder();
  const n = b.field("n").read(int());
  const k1 = b.field("jobs").each(n).line();
  const [jobs, o1] = k1.block((s1) => {
    const m = s1.field("m").read(int());
    const k2 = s1.field("steps").each(m);
    const [steps, o2] = k2.block((s2) => {
      const machine = s2.field("machine").read(range(0).below(m));
      const duration = s2.field("duration").read(range(0));
      return { machine, duration };
    });
    return { m, steps, machine: o2.machine, duration: o2.duration };
  });
  const handles: Handles = {
    n,
    jobs,
    jobs_m: o1.m,
    jobs_steps: o1.steps,
    jobs_steps_machine: o1.machine,
    jobs_steps_duration: o1.duration,
  };
  return [b, handles];
}

if (import.meta.main) {
  const [b] = builder();
  process.stdout.write(b.source());
}
"#;
    assert_eq!(code(source), expected);
}

#[test]
fn settings() {
    assert_statements(&[
        ("format \"demo\"\n", &["b.format(\"demo\");"]),
        ("comment \"c\" \"%\"\n", &["b.comment(\"c\", \"%\");"]),
        ("stop \"EOF\"\n", &["b.stop(\"EOF\");"]),
        ("ignore blank lines\n", &["b.ignoreBlankLines();"]),
        ("separators \",\"\n", &["b.separators(\",\");"]),
        (
            "param scale: int = 2\nx = scale\n",
            &["const scale = b.paramOr(\"scale\", int(), 2);"],
        ),
        ("param p: word\n", &["b.param(\"p\", word());"]),
    ]);
}

#[test]
fn scalar_readers() {
    assert_statements(&[
        ("n: 1..\n", &["const n = b.field(\"n\").read(range(1));"]),
        (
            "n: int\nx: 0..<n\n",
            &["const x = b.field(\"x\").read(range(0).below(n));"],
        ),
        (
            "y: ..0\n",
            &["const y = b.field(\"y\").read(range().to(0));"],
        ),
        (
            "z: 1n..\n",
            &["const z = b.field(\"z\").read(bigintRange(1n));"],
        ),
        (
            "f: -1.5..1.5\n",
            &["const fv = b.field(\"f\").read(floatRange(floatLit(-1.5)).to(floatLit(1.5)));"],
        ),
        (
            "a: 0.. subtract 1\n",
            &["const av = b.field(\"a\").read(range(0).subtract(1));"],
        ),
        (
            "d: decimal places 1 > 0\n",
            &["const d = b.field(\"d\").read(decimal(1).gt(0));"],
        ),
        (
            "w: line rest\n",
            &["const w = b.field(\"w\").line().read(rest());"],
        ),
        (
            "k: one of \"a\" | \"b\" as indices from 1\n",
            &["const kv = b.field(\"k\").read(oneOf([\"a\", \"b\"]).asIndicesFrom(1));"],
        ),
        (
            "cs: line chars \"ab\" as indices from 0\n",
            &["const cs = b.field(\"cs\").line().read(charsOf(\"ab\").asIndicesFrom(0));"],
        ),
        (
            "r: line raw\n",
            &["const rv = b.field(\"r\").line().read(raw());"],
        ),
        ("_: word\n", &["b.discard().read(word());"]),
        (
            "type Count = 1..\nn: Count\n",
            &[
                "const Count = b.defineType(\"Count\", (r1) => r1.read(range(1)));",
                "const n = b.field(\"n\").read(ty(Count));",
            ],
        ),
    ]);
}

#[test]
fn arrays_and_matrices() {
    assert_statements(&[
        (
            "n: int\nxs: [n] int\n",
            &["const xs = b.field(\"xs\").each(n).read(int());"],
        ),
        (
            "ys: [] line int\n",
            &["const ys = b.field(\"ys\").open().line().read(int());"],
        ),
        (
            "zs: [until 0] int\n",
            &["const zs = b.field(\"zs\").untilNumber(0).read(int());"],
        ),
        (
            "ws: [until \"end\"] word\n",
            &["const ws = b.field(\"ws\").until(\"end\").read(word());"],
        ),
        (
            "ns: [until -1] int\n",
            &["const ns = b.field(\"ns\").untilNumber(-1).read(int());"],
        ),
        (
            "bs: [until blank] line int\n",
            &["const bs = b.field(\"bs\").untilBlank().line().read(int());"],
        ),
        (
            "n: int\nps: [n as i] { v: int, check v >= i \"order\" }\n",
            &[
                "const [k1, iv] = b.field(\"ps\").eachAs(n);",
                "const [ps, o1] = k1.block((s1) => {",
                "  const v = s1.field(\"v\").read(int());",
                "  s1.check(v.ge(iv), \"order\");",
                "  return { v };",
                "});",
            ],
        ),
        (
            "n: int\nm: matrix[n, n] 0.. strict\n",
            &[
                "const e1 = range(0);",
                "const m = b.field(\"m\").read(matrix(n, n, e1).strict());",
            ],
        ),
        (
            "n: int\ng: matrix[n, n] int wrapped\n",
            &["const g = b.field(\"g\").read(matrix(n, n, int()).wrapped());"],
        ),
        (
            "type Order = layouts { \"L\" => lower by rows }\norder: Order\n\
             lm: matrix[2, 2] int layout order\n",
            &[
                "const Order = b.defineType(\"Order\", (r1) => r1.read(layouts([[\"L\", \"lower by rows\"]])));",
                "const order = b.field(\"order\").read(ty(Order));",
                "const lm = b.field(\"lm\").read(matrix(2, 2, int()).layout(order));",
            ],
        ),
        (
            "ks: keyed 2 by id from 1 line { id: int, x: int }\n",
            &[
                "const [ks, o1] = b.field(\"ks\").keyed(2, \"id\", 1, (s1) => {",
                "  const id = s1.field(\"id\").read(int());",
                "  const x = s1.field(\"x\").read(int());",
                "  return { id, x };",
                "});",
            ],
        ),
    ]);
}

#[test]
fn line_statements_and_patterns() {
    assert_statements(&[
        ("expect \"go\"\n", &["b.expect(\"go\");"]),
        ("skip blank lines\n", &["b.skipBlankLines();"]),
        ("line of \"*\"\n", &["b.lineOf(\"*\");"]),
        (
            "line \"{a:int} and {_:word}\"\n",
            &[
                "const av = b.capture(\"a\", int());",
                "b.line(p`${av} and ${discardCapture(word())}`);",
            ],
        ),
        (
            "line { u: int, v: int }\n",
            &[
                "const o1 = b.lineBlock((s1) => {",
                "  const u = s1.field(\"u\").read(int());",
                "  const v = s1.field(\"v\").read(int());",
                "  return { u, v };",
                "});",
            ],
        ),
        // A template escapes its backticks, `${` and backslashes, and the
        // tag doubles the braces of literal text again.
        (
            "line \"a `b` ${{c}} \\\\ {n:int} {{x}}\"\n",
            &["b.line(p`a \\`b\\` \\${c} \\\\ ${n} {x}`);"],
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
            "const o1 = b.sections(eof(), { skipOther: true }, (a1) => {",
            "  const title = a1.arm(\"title\", [\"T\"]).optional().read(word());",
            "  const notes = a1.arm(\"notes\", [\"N\"]).many().read(int());",
            "  const w = a1.arm(\"w\", [\"W\"]).readOr(int(), 3);",
            "  const kv = a1.arm(\"k\", [\"K\"]).requiredWhen(n.gt(1)).read(int());",
            "  const pts = a1.arm(\"pts\", [\"P\"]).after((r2) => r2.each(n).line().read(int()));",
            "  return { title, notes, w, kv, pts };",
            "});",
        ],
    )]);
    // A discarded arm keeps no value, so it binds nothing.
    assert_statements(&[(
        "sections until eof {\n  _: \"T\" word\n  n: \"N\" int\n}\n",
        &[
            "const o1 = b.sections(eof(), (a1) => {",
            "  a1.discard([\"T\"]).read(word());",
            "  const n = a1.arm(\"n\", [\"N\"]).read(int());",
            "  return { n };",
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
                "const [v, o1] = b.field(\"v\").choice((c1) => {",
                "  const o2 = c1.token(\"p\", (s2) => {",
                "    s2.pattern(p`p`);",
                "    const q = s2.field(\"q\").read(int());",
                "    return { q };",
                "  });",
                "  c1.otherwise(\"none\", () => {});",
                "  return { q: o2.q };",
                "});",
            ],
        ),
        // oxfmt breaks a call of two functions into one argument a line.
        (
            "n: int\nc: if n > 1 then int else 0..\n",
            &[
                "const [cv] = b.field(\"c\").if(",
                "  n.gt(1),",
                "  (r2) => r2.read(int()),",
                "  (r2) => r2.read(range(0)),",
                ");",
            ],
        ),
    ]);
}

#[test]
fn instances() {
    assert_statements(&[
        (
            "instances key name {\n  name: word\n  x: int\n}\n",
            &[
                "const o1 = b.instances((i1) => {",
                "  const name2 = i1.field(\"name\").read(word());",
                "  const x = i1.field(\"x\").read(int());",
                "  i1.key(name2);",
                "  return { name2, x };",
                "});",
            ],
        ),
        (
            "instances 3 {\n  x: int\n}\n",
            &[
                "const o1 = b.instances((i1) => {",
                "  i1.count(3);",
                "  const x = i1.field(\"x\").read(int());",
                "  return { x };",
                "});",
            ],
        ),
    ]);
}

#[test]
fn expressions_are_methods_and_functions() {
    let declarations = "x: int\nxs: [2] int\nv: choice { \"p\" => p {} }\n";
    let cases: &[(&str, &[&str])] = &[
        (
            "total = sum(xs) * 2",
            &["const total = b.compute(\"total\", sum(xs).times(2));"],
        ),
        ("let half = x / 2", &["b.let(\"half\", x.div(2));"]),
        (
            "check x >= 0 && !(x < 0) \"sign\"",
            &["b.check(x.ge(0).and(x.lt(0).not()), \"sign\");"],
        ),
        (
            "check v is p || x == 1 \"tag\"",
            &["b.check(v.is(\"p\").or(x.eq(1)), \"tag\");"],
        ),
        // A comprehension's function is in a `const` of its own, and so is
        // a filtered source.
        (
            "s = sum(e in xs where e > 0: e % 3)",
            &[
                "const f1 = over(xs).filter((ev) => ev.gt(0));",
                "const e1 = f1.sum((ev) => ev.rem(3));",
                "const sv = b.compute(\"s\", e1);",
            ],
        ),
        (
            "a = any(e in xs: e == 0)",
            &[
                "const e1 = over(xs).any((ev) => ev.eq(0));",
                "const av = b.compute(\"a\", e1);",
            ],
        ),
        (
            "m = max(xs) + min(xs) + size(xs)",
            &["const m = b.compute(\"m\", max(xs).plus(min(xs)).plus(size(xs)));"],
        ),
        (
            "d = distinct(xs)",
            &["const d = b.compute(\"d\", distinct(xs));"],
        ),
        (
            "check all(e in xs: e > 0) at xs \"positive\"",
            &[
                "const e1 = over(xs).all((ev) => ev.gt(0));",
                "b.checkAt(e1, xs, \"positive\");",
            ],
        ),
        // A literal receiver takes `lit`, an int beyond the safe integers
        // `intLit` and a float `floatLit`.
        (
            "y = x - (1 - x)",
            &["const y = b.compute(\"y\", x.minus(lit(1).minus(x)));"],
        ),
        (
            "y = x * 0 + 9007199254740993",
            &["const y = b.compute(\"y\", x.times(0).plus(intLit(9007199254740993n)));"],
        ),
        (
            "y = 3.0 + 1.5",
            &["const y = b.compute(\"y\", floatLit(3.0).plus(floatLit(1.5)));"],
        ),
        (
            "y = \"a\" == \"b\"",
            &["const y = b.compute(\"y\", lit(\"a\").eq(\"b\"));"],
        ),
        (
            "y = -x + 1 > 0 || x != 2",
            &["const y = b.compute(\"y\", x.neg().plus(1).gt(0).or(x.ne(2)));"],
        ),
        ("let twice = 2", &["b.let(\"twice\", lit(2));"]),
    ];
    for (statement, expected) in cases {
        assert_statements(&[(&format!("{declarations}{statement}\n"), expected)]);
    }
}

#[test]
fn handles_follow_the_success_schema_and_leave_out_locals() {
    let code = code(
        "stations: [2] {\n  sections until \"END\" { optional elevation: \"E\" int }\n  \
         check present(elevation) \"missing\"\n}\nlet twice = 2\n",
    );
    assert!(
        code.contains("  readonly stations_elevation: Field<\"int\", 1, \"required\">;\n"),
        "{code}"
    );
    assert!(
        code.contains("    stations_elevation: b.required(o1.elevation),\n"),
        "{code}"
    );
    assert!(!code.contains("twice:"), "{code}");
}

/// A handle whose definition the program cannot name, such as a field
/// computed from a host constant, is declared with its path.
#[test]
fn a_handle_without_a_definition_is_declared() {
    let code = code("x = iris.max_int + 1\n");
    assert!(
        code.contains(
            "  const h1 = Field.declared({\n    path: [\"x\"],\n    valueType: \"int\",\n    \
             depth: 0,\n    presence: \"required\",\n  });\n"
        ),
        "{code}"
    );
    assert!(code.contains("    x: h1,\n"), "{code}");
    assert!(
        code.starts_with("import { Field, name, SpecBuilder } from \"gecode-iris/build\";\n"),
        "{code}"
    );
}

/// oxlint refuses an unused import, so the program imports exactly the
/// values it names, sorted as oxfmt sorts them, then `Field` as a type.
#[test]
fn the_program_imports_exactly_what_it_names() {
    let flat = code("n: 1..\nxs: [n] float\n");
    assert!(
        flat.starts_with(
            "import { float, range, SpecBuilder, type Field } from \"gecode-iris/build\";\n"
        ),
        "{flat}"
    );
    let empty = code("_: int\n");
    assert!(
        empty.starts_with(
            "import { int, SpecBuilder } from \"gecode-iris/build\";\n\n\
             export interface Handles {}\n"
        ),
        "{empty}"
    );
    let wide = code(
        "n: 1..\nxs: [n] float\nb: bigint\nd: decimal places 2\nk: one of \"a\" | \"b\"\n\
         c: line chars \"ab\"\nr: line raw\nw: word\nz: 1n..\nq: -1.5..1.5\nt: line rest\n",
    );
    let imports: Vec<&str> = wide.lines().take_while(|line| !line.is_empty()).collect();
    assert_eq!(
        imports,
        [
            "import {",
            "  bigint,",
            "  bigintRange,",
            "  charsOf,",
            "  decimal,",
            "  float,",
            "  floatLit,",
            "  floatRange,",
            "  oneOf,",
            "  range,",
            "  raw,",
            "  rest,",
            "  SpecBuilder,",
            "  word,",
            "  type Field,",
            "} from \"gecode-iris/build\";",
        ]
    );
}

#[test]
fn floats_near_math_constants_disable_the_rule_that_refuses_them() {
    const DISABLE: &str = "// oxlint-disable oxc/approx-constant\n";
    // oxlint's `oxc/approx-constant` knows the constants of `Math`, and
    // refuses a literal of five characters or more that starts one or
    // rounds one.
    for (source, near) in [
        ("x = 3.141592653589793\n", true),
        ("x = 2.718281828459045\n", true),
        ("x = -3.142\n", true),
        ("x = 0.6931\n", true),
        ("x = 1.4142\n", true),
        ("xs: [1] { x = 2.7183 }\n", true),
        ("x = 3.14\n", false),
        ("x = 2.72\n", false),
        ("x = 3.15\n", false),
        ("x = 1.5707963\n", false),
        ("x = 2.5\n", false),
    ] {
        let code = code(source);
        assert_eq!(code.starts_with(DISABLE), near, "{source:?}:\n{code}");
        assert_eq!(code.matches("oxlint-disable").count(), usize::from(near));
    }
    // The literal keeps its exact value.
    assert_statements(&[(
        "x = 3.141592653589793\n",
        &["const x = b.compute(\"x\", floatLit(3.141592653589793));"],
    )]);
}

#[test]
fn strings_are_ascii_with_the_quotes_oxfmt_chooses() {
    assert_statements(&[
        ("expect \"it's\"\n", &["b.expect(\"it's\");"]),
        ("expect \"say \\\"hi\\\"\"\n", &["b.expect('say \"hi\"');"]),
        // More double quotes than single ones take single quotes.
        ("expect \"\\\"it's\\\"\"\n", &["b.expect('\"it\\'s\"');"]),
        (
            "expect \"\u{e9}\\t\u{1f600}\"\n",
            &["b.expect(\"\\u00e9\\t\\ud83d\\ude00\");"],
        ),
    ]);
}

/// Each identifier keeps the spec's spelling unless JavaScript, the API of
/// `gecode-iris/build` or the program's own names have it; then it takes a
/// suffix, `v` after a bare prefix of a numbered name and a number
/// otherwise. A handle keeps the spelling of its joined path.
#[test]
fn identifiers_keep_their_spelling_unless_the_program_has_it() {
    let code = code(
        "in: int\nb: int\nover: int\ncamelCase: int\n__proto__: int\nname_: int\n\
         constructor: int\ne1: int\nundefined: int\nk: int\n",
    );
    for statement in [
        "const in2 = b.field(\"in\").read(int());",
        "const b2 = b.field(\"b\").read(int());",
        "const over2 = b.field(\"over\").read(int());",
        "const camelCase = b.field(\"camelCase\").read(int());",
        "const proto = b.field(\"__proto__\").read(int());",
        "const name2 = b.field(\"name_\").read(int());",
        "const constructor = b.field(\"constructor\").read(int());",
        "const e1v = b.field(\"e1\").read(int());",
        "const undefined2 = b.field(\"undefined\").read(int());",
        "const kv = b.field(\"k\").read(int());",
    ] {
        assert!(
            code.contains(&format!("  {statement}\n")),
            "{statement}\n{code}"
        );
    }
    for entry in [
        "  readonly in: Field<\"int\", 0, \"required\">;",
        "  readonly __proto__: Field<\"int\", 0, \"required\">;",
        "    in: in2,",
        "    camelCase,",
        // A computed key, which sets no prototype.
        "    [\"__proto__\"]: proto,",
        "    name_: name2,",
        "    e1: e1v,",
    ] {
        assert!(code.contains(&format!("{entry}\n")), "{entry}\n{code}");
    }
}

#[test]
fn handle_names_that_clash_or_look_like_promises_are_errors() {
    let then = program("then: int\n").unwrap_err();
    assert!(
        matches!(&then, ViewError::HandleName { identifier, path, other: None }
            if identifier == "then" && path == "then"),
        "{then:?}"
    );
    let both = program("a_b: int\na: { b: int }\n").unwrap_err();
    assert!(
        matches!(&both, ViewError::HandleName { identifier, path, other: Some(other) }
            if identifier == "a_b" && path == "a.b" && other == "a_b"),
        "{both:?}"
    );
}

#[test]
fn layouts_are_those_of_oxfmt() {
    let long = "n".repeat(60);
    let text = "t".repeat(90);
    assert_statements(&[
        // A call that does not fit takes its argument to a line of its own.
        (
            &format!("comment \"{text}\"\n"),
            &["b.comment(", &format!("  \"{text}\","), ");"],
        ),
        // A function's head that does not fit moves the name to a `const`.
        (
            &format!("type T{long} = 1..9\nx: T{long}\n"),
            &[
                &format!("const e1 = \"T{long}\";"),
                &format!(
                    "const T{} = b.defineType(e1, (r1) => r1.read(range(1).to(9)));",
                    "n".repeat(23)
                ),
            ],
        ),
        // A chain with a function is bound first unless it is short; a
        // chain of more than two calls would break a call a line.
        (
            "xs: [2] line { a: int }\n",
            &[
                "const k1 = b.field(\"xs\").each(2).line();",
                "const [xs, o1] = k1.block((s1) => {",
            ],
        ),
        // A pair that does not fit is taken apart in a statement of its own.
        (
            &format!("n: int\n{long}: if n > 1 then int else 0..\n"),
            &[
                &format!("const t1 = b.field(\"{long}\").if("),
                "  n.gt(1),",
                "  (r2) => r2.read(int()),",
                "  (r2) => r2.read(range(0)),",
                ");",
                &format!("const [{}] = t1;", "n".repeat(24)),
            ],
        ),
        // An interface entry that does not fit breaks its type arguments,
        // without a trailing comma.
        (
            &format!("{long}{long}: int\n"),
            &[
                &format!("readonly {long}{long}: Field<"),
                "  \"int\",",
                "  0,",
                "  \"required\"",
                ">;",
            ],
        ),
    ]);
}

/// Nested functions take parameters numbered by depth, and outputs of a
/// function that a later statement uses go through its object.
#[test]
fn nested_functions_return_what_their_parents_use() {
    assert_statements(&[(
        "xs: [2] { a: int }\nk = sum(i in xs: i.a)\n",
        &[
            "const k1 = b.field(\"xs\").each(2);",
            "const [xs, o1] = k1.block((s1) => {",
            "  const av = s1.field(\"a\").read(int());",
            "  return { av };",
            "});",
            "const e1 = over(xs).sum((iv) => iv.get(o1.av));",
            "const kv = b.compute(\"k\", e1);",
        ],
    )]);
    // Functions deeper than eight return nothing, so that nested blocks do
    // not return ever more definitions; their handles are declared.
    let deep: String = (0..12).map(|level| format!("b{level}: {{\n")).collect();
    let code = code(&format!("{deep}v: int\n{}", "}\n".repeat(12)));
    assert!(code.contains("  s12.field(\"v\").read(int());\n"), "{code}");
    assert!(
        code.contains("    b0_b1_b2_b3_b4_b5_b6_b7_b8: o1.b8,\n"),
        "{code}"
    );
    assert!(
        code.contains("    b0_b1_b2_b3_b4_b5_b6_b7_b8_b9_b10_b11_v: h4,\n"),
        "{code}"
    );
}

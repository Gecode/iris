//! The Kotlin text of each production, the handles and imports of a builder
//! program, and each identifier and layout rule that the backend takes from
//! ktfmt's kotlinlang style and the scopes of `dev.gecode.iris.kotlin.build`.
//! `gecode-iris`'s `builder_round_trip_kotlin` test runs ktfmt, detekt and
//! kotlinc on the programs of every 1.0 case and runs them.
use gecode_iris_gen::{Language, ViewError, builder_code};
use gecode_iris_sema::analyze;
use gecode_iris_syntax::{LanguageVersion, parse};

fn program(source: &str) -> Result<String, ViewError> {
    let parsed = parse(source.as_bytes(), "test.iris", LanguageVersion::V1_0).unwrap();
    let analysis = analyze(&parsed);
    builder_code(&parsed, &analysis, Language::Kotlin)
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

#[test]
fn the_program_defines_its_handles_and_a_builder_and_prints_its_source() {
    let source = "n: int\njobs: [n] line {\n  m: int\n  \
                  steps: [m] { machine: 0..<m, duration: 0.. }\n}\n";
    let expected = r#"import dev.gecode.iris.build.Builder
import dev.gecode.iris.kotlin.build.array
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.int
import dev.gecode.iris.kotlin.build.int1
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.intField
import dev.gecode.iris.kotlin.build.irisBuilder
import dev.gecode.iris.kotlin.build.record1
import dev.gecode.iris.kotlin.build.record2

private val n = intField("n")
private val jobs = record1("jobs")
private val jobsM = int1("jobs.m")
private val jobsSteps = record2("jobs.steps")
private val jobsStepsMachine = int2("jobs.steps.machine")
private val jobsStepsDuration = int2("jobs.steps.duration")

fun specBuilder(): Builder = irisBuilder {
    read(n, int())
    read(jobs, array(n).line()) {
        read(jobsM, int())
        read(jobsSteps, array(jobsM)) {
            read(jobsStepsMachine, atLeast(0).below(jobsM))
            read(jobsStepsDuration, atLeast(0))
        }
    }
}

fun main() {
    print(specBuilder().source())
}
"#;
    assert_eq!(code(source), expected);
}

#[test]
fn settings() {
    assert_statements(&[
        ("format \"demo\"\n", &["format(\"demo\")"]),
        ("comment \"c\" \"%\"\n", &["comment(\"c\", \"%\")"]),
        ("stop \"EOF\"\n", &["stop(\"EOF\")"]),
        ("ignore blank lines\n", &["ignoreBlankLines()"]),
        ("separators \",\"\n", &["separators(\",\")"]),
        // A parameter is a constant, which types its argument.
        (
            "param scale: int = 2\nx = scale\n",
            &["private val scale = intParam(\"scale\")"],
        ),
        (
            "param scale: int = 2\nx = scale\n",
            &["param(scale, int().withDefault(2))"],
        ),
        ("param p: word\n", &["param(p, word())"]),
    ]);
}

#[test]
fn scalar_readers() {
    assert_statements(&[
        ("n: 1..\n", &["read(n, atLeast(1))"]),
        ("n: int\nx: 0..<n\n", &["read(x, atLeast(0).below(n))"]),
        ("y: ..0\n", &["read(y, atMost(0))"]),
        // The operator needs an end that is no literal: `1..5` is Kotlin's.
        ("r: 1..5\n", &["read(r, range(1, 5))"]),
        ("n: int\nr: 1..n + 1\n", &["read(r, 1..n + 1)"]),
        ("n: int\nr: n..5\n", &["read(r, n..5)"]),
        ("z: 1n..\n", &["read(z, bigintAtLeast(1))"]),
        ("f: -1.5..1.5\n", &["read(f, floatRange(-1.5, 1.5))"]),
        ("a: 0.. subtract 1\n", &["read(a, atLeast(0).subtract(1))"]),
        ("d: decimal places 1 > 0\n", &["read(d, decimal(1).gt(0))"]),
        ("w: line rest\n", &["read(w, line(rest()))"]),
        (
            "k: one of \"a\" | \"b\" as indices from 1\n",
            &["read(k, oneOf(\"a\", \"b\").asIndicesFrom(1))"],
        ),
        (
            "cs: line chars \"ab\" as indices from 0\n",
            &["read(cs, line(chars(\"ab\").asIndicesFrom(0)))"],
        ),
        ("r: line raw\n", &["read(r, line(raw()))"]),
        ("_: word\n", &["discard(word())"]),
        (
            "type Count = 1..\nn: Count\n",
            &[
                "val count = defineType(\"Count\", atLeast(1))",
                "read(n, count)",
            ],
        ),
        // Kotlin types an integer literal by its value, except the least.
        (
            "b: line chars \"ab\" as indices from 9007199254740993\n",
            &["read(b, line(chars(\"ab\").asIndicesFrom(9007199254740993)))"],
        ),
        (
            "i: [until -9223372036854775808] int\n",
            &["read(i, arrayUntil(Long.MIN_VALUE, int()))"],
        ),
    ]);
}

#[test]
fn arrays_and_matrices() {
    assert_statements(&[
        ("n: int\nxs: [n] int\n", &["read(xs, array(n, int()))"]),
        ("ys: [] line int\n", &["read(ys, openArray(line(int())))"]),
        ("zs: [until 0] int\n", &["read(zs, arrayUntil(0, int()))"]),
        (
            "ws: [until \"end\"] word\n",
            &["read(ws, arrayUntil(\"end\", word()))"],
        ),
        (
            "bs: [until blank] line int\n",
            &["read(bs, arrayUntilBlank(line(int())))"],
        ),
        // The arrays and lines around a block are an opening, unless the
        // elements have an index.
        (
            "bs: [until blank] line { x: int }\n",
            &[
                "read(bs, arrayUntilBlank().line()) {",
                "    read(bsX, int())",
                "}",
            ],
        ),
        (
            "n: int\nps: [n as i] { v: int, check v >= i \"order\" }\n",
            &[
                "read(ps, arrayIndexed(n)) { i ->",
                "    read(psV, int())",
                "    check(psV ge i, \"order\")",
                "}",
            ],
        ),
        (
            "n: int\nps: [n as i] line [2] { v: 0..i }\n",
            &[
                "read(ps, arrayIndexed(n).line().array(2)) { i ->",
                "    read(psV, 0..i)",
                "}",
            ],
        ),
        // An opening holds one index, and only its block uses it.
        (
            "n: int\nps: [n as i] [2 as j] { v: i..j }\n",
            &[
                "read(",
                "    ps,",
                "    array(n) { i ->",
                "        array(2) { j ->",
                "            block {",
                "                read(psV, i..j)",
                "            }",
                "        }",
                "    },",
                ")",
            ],
        ),
        (
            "n: int\nm: matrix[n, n] 0.. strict\n",
            &["read(m, matrix(n, n, atLeast(0)).strict())"],
        ),
        (
            "n: int\ng: matrix[n, n] int wrapped\n",
            &["read(g, matrix(n, n, int()).wrapped())"],
        ),
        // The type `Order` and the field `order` would have one name.
        (
            "type Order = layouts { \"L\" => lower by rows }\norder: Order\n\
             lm: matrix[2, 2] int layout order\n",
            &[
                "val order2 = defineType(\"Order\", layouts(layout(\"L\", Layout.Packing.LOWER_BY_ROWS)))",
                "read(order, order2)",
                "read(lm, matrix(2, 2, int()).layout(order))",
            ],
        ),
        (
            "ks: keyed 2 by id from 1 line { id: int, x: int }\n",
            &[
                "read(ks, keyed(2, ksId, from = 1)) {",
                "    read(ksId, int())",
                "    read(ksX, int())",
                "}",
            ],
        ),
    ]);
}

#[test]
fn line_statements_and_patterns() {
    assert_statements(&[
        ("expect \"go\"\n", &["expect(\"go\")"]),
        ("skip blank lines\n", &["skipBlankLines()"]),
        ("line of \"*\"\n", &["lineOf(\"*\")"]),
        (
            "line \"{a:int} and {_:word}\"\n",
            &["readLine(\"{} and {}\", capture(a, int()), ignored(word()))"],
        ),
        (
            "line { u: int, v: int }\n",
            &[
                "readLine {",
                "    read(u, int())",
                "    read(v, int())",
                "}",
            ],
        ),
        // Literal braces stay doubled, as in the pattern.
        (
            "line \"size {{c}} \\\\ {n:int}\"\n",
            &["readLine(\"size {{c}} \\\\ {}\", capture(n, int()))"],
        ),
    ]);
}

#[test]
fn sections() {
    assert_statements(&[
        (
            "n: int\nsections until eof skip other {\n  optional title: \"T\" word\n  \
             many notes: \"N\" | \"M\" int\n  w: \"W\" int default 3\n  \
             required when n > 1 k: \"K\" int\n  pts: after \"P\" [n] line int\n  \
             qs: after \"Q\" [n] line { q: int }\n  optional b: \"B\" { x: int }\n  \
             _: \"Z\" word\n}\n",
            &[
                "sections(untilEof(), skipOther = true) {",
                "    arm(title, \"T\", word(), optional())",
                "    arm(notes, labels(\"N\", \"M\"), int(), many())",
                "    arm(w, \"W\", int().withDefault(3))",
                "    arm(k, \"K\", int(), requiredWhen(n gt 1))",
                "    arm(pts, after(\"P\"), array(n, line(int())))",
                "    arm(qs, after(\"Q\"), array(n).line()) {",
                "        read(qsQ, int())",
                "    }",
                "    arm(b, \"B\", optional()) {",
                "        read(bX, int())",
                "    }",
                "    discardArm(\"Z\", word())",
                "}",
            ],
        ),
        (
            "sections until \"END\" {\n  n: \"N\" int\n}\n",
            &[
                "sections(until(\"END\")) {",
                "    arm(n, \"N\", int())",
                "}",
            ],
        ),
    ]);
}

#[test]
fn choices_and_conditionals() {
    assert_statements(&[
        (
            "v: choice {\n  \"p\" => p { q: int }\n  otherwise => none {}\n}\n",
            &[
                "read(v, choice()) {",
                "    whenToken(\"p\", \"p\") {",
                "        read(vQ, int())",
                "    }",
                "    otherwise(\"none\") {}",
                "}",
            ],
        ),
        // Two arms with one field have one handle.
        (
            "u: choice {\n  line \"a\" => a { x: int }\n  line \"b\" => b { x: int }\n}\n\
             check u is a \"first\"\n",
            &[
                "read(u, choice()) {",
                "    whenLine(\"a\", \"a\") {",
                "        read(uX, int())",
                "    }",
                "    whenLine(\"b\", \"b\") {",
                "        read(uX, int())",
                "    }",
                "}",
                "check(u isTag \"a\", \"first\")",
            ],
        ),
        (
            "n: int\nc: if n > 1 then int else 0..\n",
            &["read(c, ifThenElse(n gt 1, int(), atLeast(0)))"],
        ),
    ]);
}

#[test]
fn instances() {
    assert_statements(&[
        (
            "instances key name {\n  name: word\n  x: int\n}\n",
            &[
                "instances(key = name) {",
                "    read(name, word())",
                "    read(x, int())",
                "}",
            ],
        ),
        (
            "instances 3 {\n  x: int\n}\n",
            &["instances(count = lit(3)) {", "    read(x, int())", "}"],
        ),
        ("instances {\n  x: int\n}\n", &["instances {"]),
    ]);
}

#[test]
fn expressions_are_operators_and_infix_functions() {
    let declarations = "x: int\nxs: [2] int\nv: choice { \"p\" => p {} }\nps: [2] { a: int }\n";
    let cases: &[(&str, &[&str])] = &[
        ("total = sum(xs) * 2", &["compute(total, sum(xs) * 2)"]),
        // A local that nothing uses gets no variable.
        ("let half = x / 2", &["let(\"half\", x / 2)"]),
        (
            "let half = x / 2\ny = half + 1",
            &["val half = let(\"half\", x / 2)", "compute(y, half + 1)"],
        ),
        // Every infix function has one precedence, below the operators.
        (
            "check x >= 0 && !(x < 0) \"sign\"",
            &["check((x ge 0) and !(x lt 0), \"sign\")"],
        ),
        (
            "check x > 0 && x > 1 && x > 2 \"run\"",
            &["check((x gt 0) and (x gt 1) and (x gt 2), \"run\")"],
        ),
        (
            "check v is p || x == 1 \"tag\"",
            &["check((v isTag \"p\") or (x eq 1), \"tag\")"],
        ),
        (
            "y = -x + 1 > 0 || x != 2",
            &["compute(y, (-x + 1 gt 0) or (x ne 2))"],
        ),
        ("y = (x + 1) * -x % 3", &["compute(y, (x + 1) * -x % 3)"]),
        ("y = -(x * 2)", &["compute(y, -(x * 2))"]),
        ("y = x - -5", &["compute(y, x - -5)"]),
        (
            "s = sum(e in xs where e > 0: e % 3)",
            &["compute(s, over(xs).filter { e -> e gt 0 }.sum { e -> e % 3 })"],
        ),
        (
            "a = any(e in xs: e == 0)",
            &["compute(a, over(xs).any { e -> e eq 0 })"],
        ),
        (
            "k = sum(p in ps: p.a) + ps[1].a",
            &["compute(k, over(ps).sum { p -> p[psA] } + ps.at(1)[psA])"],
        ),
        (
            "m = max(xs) + min(xs) + size(xs)",
            &["compute(m, max(xs) + min(xs) + size(xs))"],
        ),
        ("d = distinct(xs)", &["compute(d, distinct(xs))"]),
        (
            "check all(e in xs: e > 0) at xs \"positive\"",
            &["checkAt(over(xs).all { e -> e gt 0 }, xs, \"positive\")"],
        ),
        // A literal takes `lit` only before another one or a comparison.
        ("y = x - (1 - x)", &["compute(y, x - (1 - x))"]),
        ("y = 2 * x + 1", &["compute(y, 2 * x + 1)"]),
        ("y = 1 + 2 + x", &["compute(y, lit(1) + 2 + x)"]),
        ("y = 2 * (3 % x)", &["compute(y, 2 * (3 % x))"]),
        ("y = 1 < x", &["compute(y, lit(1) lt x)"]),
        (
            "y = x * 0 + 9007199254740993",
            &["compute(y, x * 0 + 9007199254740993)"],
        ),
        ("y = 3.0 + 1.5", &["compute(y, lit(3.0) + 1.5)"]),
        ("y = \"a\" == \"b\"", &["compute(y, lit(\"a\") eq \"b\")"]),
        // The builder does not know the type of a library constant.
        (
            "y = iris.max_int + 1",
            &["compute(y, (library(\"iris\", \"max_int\") + 1).asInt())"],
        ),
    ];
    for (statement, expected) in cases {
        assert_statements(&[(&format!("{declarations}{statement}\n"), expected)]);
    }
}

/// kotlinc infers the type of a sum from its lambda, and refuses the inference
/// of too many sums in each other.
#[test]
fn a_sum_deep_inside_others_names_its_type() {
    let four = "sum(a in xs: sum(b in xs: sum(c in xs: sum(d in xs: d))))";
    let shallow = code(&format!("xs: [2] int\ny = {four} + {four}\n"));
    assert!(!shallow.contains("sum<"), "{shallow}");
    let deep = code(
        "xs: [2] float\ny = sum(a in xs: sum(b in xs: sum(c in xs: sum(d in xs: sum(e in xs: e)))))\n",
    );
    assert_eq!(deep.matches("over(xs).sum { ").count(), 4, "{deep}");
    assert!(
        deep.contains("over(xs).sum<FloatExpr> { e -> e }"),
        "{deep}"
    );
    assert!(
        deep.contains("import dev.gecode.iris.build.FloatExpr\n"),
        "{deep}"
    );
}

/// A program imports each function, operator and class that it names, and no
/// member: detekt refuses a wildcard, and ktfmt removes what is not used.
#[test]
fn imports_are_what_the_program_names() {
    let code = code(
        "n: int\nr: 1..n\nx = -n + 2\nb = 10000000000000000000n\nc = !(n > 1)\n\
         type Order = layouts { \"L\" => lower by rows }\n",
    );
    let imports: Vec<_> = code
        .lines()
        .filter_map(|line| line.strip_prefix("import "))
        .collect();
    let functions = [
        "bigintField",
        "boolField",
        "gt",
        "int",
        "intField",
        "irisBuilder",
        "layout",
        "layouts",
        "lit",
        "rangeTo",
        "unaryMinus",
    ];
    let mut expected = vec![
        "dev.gecode.iris.build.Builder".to_owned(),
        "dev.gecode.iris.build.Layout".to_owned(),
    ];
    expected.extend(functions.map(|name| format!("dev.gecode.iris.kotlin.build.{name}")));
    expected.push("java.math.BigInteger".into());
    assert_eq!(imports, expected, "{code}");
}

/// A handle outside the result stands for the fields of a named type or a
/// discarded block, after those of the result.
#[test]
fn handles_follow_the_success_schema_and_leave_out_locals() {
    let checked = code(
        "stations: [2] {\n  sections until \"END\" { optional elevation: \"E\" int }\n  \
         check present(elevation) \"missing\"\n}\nlet twice = 2\n",
    );
    assert!(
        checked.contains("private val stationsElevation = int1(\"stations.elevation\")\n"),
        "{checked}"
    );
    assert!(!checked.contains("twice ="), "{checked}");
    let named = code("type S = { a: int }\nxs: [2] S\n_: { q: int }\n");
    assert!(
        named.contains(
            "private val xs = record1(\"xs\")\nprivate val xsA = int1(\"xs.a\")\n\
             private val a = intField(\"a\")\nprivate val q = intField(\"q\")\n"
        ),
        "{named}"
    );
    assert!(named.contains("        read(a, int())\n"), "{named}");
}

/// A check that settles the arm of a choice gives the result that arm's
/// type; the other arms read handles of their own at the same path.
#[test]
fn an_arm_that_a_check_rules_out_reads_its_own_handle() {
    let source = concat!(
        "v: choice {\n",
        "  \"a\" => a { w: int }\n",
        "  \"b\" => b { w: word, check w != \"x\" \"not x\" }\n",
        "  \"c\" => c { w: [2] int }\n",
        "}\n",
        "check v is a \"not a\"\n",
        "check v.w > 10 \"big\"\n",
    );
    assert_statements(&[
        (source, &["private val vW = intField(\"v.w\")"]),
        (
            source,
            &["private val vW2 = optional(stringField(\"v.w\"))"],
        ),
        (source, &["read(vW, int())"]),
        (
            source,
            &["read(vW2, word())", "check(vW2 ne \"x\", \"not x\")"],
        ),
        (source, &["read(vW3, array(2, int()))"]),
        (source, &["check(vW gt 10, \"big\")"]),
        // A computed field is a record or a choice as its value is.
        (
            "v: choice { \"a\" => a {}, \"b\" => b {} }\nx = v\n",
            &["compute(x, v)"],
        ),
        (
            concat!(
                "u: choice { \"a\" => a {}, \"b\" => b {} }\n",
                "v: choice { \"a\" => a { w: int }, \"b\" => b { w = u } }\n",
                "check v is a \"not a\"\n",
            ),
            &["compute(vW2, u.dynamic())"],
        ),
    ]);
}

#[test]
fn strings_are_ascii_without_templates() {
    assert_statements(&[
        ("expect \"it's\"\n", &["expect(\"it's\")"]),
        (
            "expect \"say \\\"hi\\\"\"\n",
            &["expect(\"say \\\"hi\\\"\")"],
        ),
        ("expect \"$x ${y}\"\n", &["expect(\"\\$x \\${y}\")"]),
        (
            "expect \"\u{e9}\\t\u{1f600}\"\n",
            &["expect(\"\\u00e9\\t\\ud83d\\ude00\")"],
        ),
    ]);
}

/// A handle is its path in camel case, with a suffix where Kotlin reserves
/// the name or the program calls a function of it. A variable gives way to the
/// names in its scope.
#[test]
fn identifiers_are_camel_case_and_avoid_the_names_of_kotlin() {
    let code = code(
        "in: int\nval: int\nover: int\ncamelCase: int\nn_jobs: int\n\
         xs: [2] { is: int }\nlet new_ = in + 1\ny = new_\nlet y_ = y\nz = y_\n\
         k = sum(fun_ in xs: fun_.is)\n",
    );
    for statement in [
        "read(inField, int())",
        "read(valField, int())",
        "read(camelCase, int())",
        "read(nJobs, int())",
        "read(xsIs, int())",
        "val new = let(\"new_\", inField + 1)",
        "val y2 = let(\"y_\", y)",
    ] {
        assert!(code.contains(statement), "{statement}\n{code}");
    }
}

#[test]
fn handle_names_that_clash_are_errors() {
    let both = program("a_b: int\na: { b: int }\n").unwrap_err();
    assert!(
        matches!(&both, ViewError::HandleName { identifier, path, other: Some(other) }
            if identifier == "aB" && path == "a.b" && other == "a_b"),
        "{both:?}"
    );
}

/// Blocks nested four deep go to a function of their own, which extends the
/// scope of their statements and takes the variables they use, so that no
/// line runs far to the right.
#[test]
fn deep_blocks_are_functions() {
    let open: String = (0..5).map(|level| format!("b{level}: {{\n")).collect();
    let deep = format!("p: int\nlet l = p + 1\n{open}v: 0..<l\n{}", "}\n".repeat(5));
    let choice = format!(
        "{}c: choice {{ \"a\" => a {{}} }}\n{}",
        open.replacen("b4: {\n", "", 1),
        "}\n".repeat(4)
    );
    assert_statements(&[
        (&deep, &["read(b0B1B2B3) { b3Body(l) }"]),
        (
            &deep,
            &[
                "private fun StatementScope.b3Body(l: IntExpr) {",
                "    read(b0B1B2B3B4) {",
                "        read(b0B1B2B3B4V, atLeast(0).below(l))",
                "    }",
                "}",
            ],
        ),
        (&choice, &["private fun StatementScope.b3Body() {"]),
    ]);
}

#[test]
fn layouts_are_those_of_ktfmt() {
    let long = "n".repeat(60);
    let text = "t".repeat(90);
    let wide = "n".repeat(96);
    assert_statements(&[
        // A list of several items on several lines ends in a comma.
        (
            &format!("{wide}: int\ncheck {wide} > 0 \"m\"\n"),
            &[
                "check(",
                &format!("    {wide} gt"),
                "        0,",
                "    \"m\",",
                ")",
            ],
        ),
        (
            &format!("comment \"{text}\"\n"),
            &["comment(", &format!("    \"{text}\""), ")"],
        ),
        (
            &format!("let {wide} = 1\na: [{wide}] int\n"),
            &[
                &format!("val {wide} ="),
                "    let(",
                &format!("        \"{wide}\","),
                "        lit(1),",
                "    )",
            ],
        ),
        (
            &format!("{long}: int\n"),
            &[
                &format!("private val {long} ="),
                &format!("    intField(\"{long}\")"),
            ],
        ),
        // An operator ends its line.
        (
            &format!("{long}: int\ncheck {long} + {long} > {long} \"m\"\n"),
            &[
                "check(",
                &format!("    {long} +"),
                &format!("        {long} gt"),
                &format!("        {long},"),
                "    \"m\",",
                ")",
            ],
        ),
    ]);
}

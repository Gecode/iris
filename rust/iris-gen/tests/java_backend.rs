//! The Java text of each production, the handles and imports of a builder
//! program, and each identifier and layout rule that the backend takes from
//! google-java-format and the types of `dev.gecode.iris.build`.
//! `gecode-iris`'s `builder_round_trip_java` test runs google-java-format
//! and javac on the programs of every 1.0 case and runs them.
use gecode_iris_gen::{Language, ViewError, builder_code};
use gecode_iris_sema::analyze;
use gecode_iris_syntax::{LanguageVersion, parse};

fn program(source: &str) -> Result<String, ViewError> {
    let parsed = parse(source.as_bytes(), "test.iris", LanguageVersion::V1_0).unwrap();
    let analysis = analyze(&parsed);
    builder_code(&parsed, &analysis, Language::Java)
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
    let expected = r#"import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Value;
import dev.gecode.iris.build.Builder;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordField;
import java.util.List;

final class SpecBuilder {
  static final IntField<Long> n = intField("n");
  static final RecordField<List<Value.RecordValue>> jobs = record1("jobs");
  static final IntField<long[]> jobsM = int1("jobs.m");
  static final RecordField<List<List<Value.RecordValue>>> jobsSteps = record2("jobs.steps");
  static final IntField<List<long[]>> jobsStepsMachine = int2("jobs.steps.machine");
  static final IntField<List<long[]>> jobsStepsDuration = int2("jobs.steps.duration");

  private SpecBuilder() {}

  static Builder specBuilder() {
    return builder(SpecBuilder::body);
  }

  private static void body() {
    read(n, intType());
    read(
        jobs,
        array(
            n,
            line(
                block(() -> {
                  read(jobsM, intType());
                  read(
                      jobsSteps,
                      array(
                          jobsM,
                          block(() -> {
                            read(jobsStepsMachine, atLeast(0).below(jobsM));
                            read(jobsStepsDuration, atLeast(0));
                          })));
                }))));
  }

  public static void main(String[] args) {
    System.out.print(specBuilder().source());
  }
}
"#;
    assert_eq!(code(source), expected);
}

#[test]
fn settings() {
    assert_statements(&[
        ("format \"demo\"\n", &["format(\"demo\");"]),
        ("comment \"c\" \"%\"\n", &["comment(\"c\", \"%\");"]),
        ("stop \"EOF\"\n", &["stop(\"EOF\");"]),
        ("ignore blank lines\n", &["ignoreBlankLines();"]),
        ("separators \",\"\n", &["separators(\",\");"]),
        // A parameter is a private constant, which types its argument.
        (
            "param scale: int = 2\nx = scale\n",
            &["private static final IntParam scale = intParam(\"scale\");"],
        ),
        (
            "param scale: int = 2\nx = scale\n",
            &["param(scale, intType().withDefault(2));"],
        ),
        ("param p: word\n", &["param(p, word());"]),
    ]);
}

#[test]
fn scalar_readers() {
    assert_statements(&[
        ("n: 1..\n", &["read(n, atLeast(1));"]),
        ("n: int\nx: 0..<n\n", &["read(x, atLeast(0).below(n));"]),
        ("y: ..0\n", &["read(y, atMost(0));"]),
        ("z: 1n..\n", &["read(z, bigintAtLeast(1));"]),
        ("f: -1.5..1.5\n", &["read(f, floatRange(-1.5, 1.5));"]),
        ("a: 0.. subtract 1\n", &["read(a, atLeast(0).subtract(1));"]),
        ("d: decimal places 1 > 0\n", &["read(d, decimal(1).gt(0));"]),
        ("w: line rest\n", &["read(w, line(rest()));"]),
        (
            "k: one of \"a\" | \"b\" as indices from 1\n",
            &["read(k, oneOf(\"a\", \"b\").asIndicesFrom(1));"],
        ),
        (
            "cs: line chars \"ab\" as indices from 0\n",
            &["read(cs, line(chars(\"ab\").asIndicesFrom(0)));"],
        ),
        ("r: line raw\n", &["read(r, line(raw()));"]),
        ("_: word\n", &["discard(word());"]),
        (
            "type Count = 1..\nn: Count\n",
            &[
                "var count = defineType(\"Count\", atLeast(1));",
                "read(n, count);",
            ],
        ),
        // An int beyond an `int` takes the suffix of a `long`.
        (
            "b: line chars \"ab\" as indices from 9007199254740993\n",
            &["read(b, line(chars(\"ab\").asIndicesFrom(9007199254740993L)));"],
        ),
        (
            "i: [until -9223372036854775808] int\n",
            &["read(i, arrayUntil(Long.MIN_VALUE, intType()));"],
        ),
    ]);
}

#[test]
fn arrays_and_matrices() {
    assert_statements(&[
        ("n: int\nxs: [n] int\n", &["read(xs, array(n, intType()));"]),
        (
            "ys: [] line int\n",
            &["read(ys, openArray(line(intType())));"],
        ),
        (
            "zs: [until 0] int\n",
            &["read(zs, arrayUntil(0, intType()));"],
        ),
        (
            "ws: [until \"end\"] word\n",
            &["read(ws, arrayUntil(\"end\", word()));"],
        ),
        (
            "bs: [until blank] line int\n",
            &["read(bs, arrayUntilBlank(line(intType())));"],
        ),
        (
            "n: int\nps: [n as i] { v: int, check v >= i \"order\" }\n",
            &[
                "read(",
                "    ps,",
                "    array(",
                "        n,",
                "        i ->",
                "            block(() -> {",
                "              read(psV, intType());",
                "              check(psV.ge(i), \"order\");",
                "            })));",
            ],
        ),
        (
            "n: int\nm: matrix[n, n] 0.. strict\n",
            &["read(m, matrix(n, n, atLeast(0)).strict());"],
        ),
        (
            "n: int\ng: matrix[n, n] int wrapped\n",
            &["read(g, matrix(n, n, intType()).wrapped());"],
        ),
        // The type `Order` and the field `order` would have one name.
        (
            "type Order = layouts { \"L\" => lower by rows }\norder: Order\n\
             lm: matrix[2, 2] int layout order\n",
            &[
                "var order2 = defineType(\"Order\", layouts(layout(\"L\", Layout.Packing.LOWER_BY_ROWS)));",
                "read(order, order2);",
                "read(lm, matrix(2, 2, intType()).layout(order));",
            ],
        ),
        (
            "ks: keyed 2 by id from 1 line { id: int, x: int }\n",
            &[
                "read(",
                "    ks,",
                "    keyed(",
                "        2,",
                "        ksId,",
                "        1,",
                "        () -> {",
                "          read(ksId, intType());",
                "          read(ksX, intType());",
                "        }));",
            ],
        ),
    ]);
}

#[test]
fn line_statements_and_patterns() {
    assert_statements(&[
        ("expect \"go\"\n", &["expect(\"go\");"]),
        ("skip blank lines\n", &["skipBlankLines();"]),
        ("line of \"*\"\n", &["lineOf(\"*\");"]),
        (
            "line \"{a:int} and {_:word}\"\n",
            &["readLine(\"{} and {}\", capture(a, intType()), ignored(word()));"],
        ),
        (
            "line { u: int, v: int }\n",
            &[
                "readLine(() -> {",
                "  read(u, intType());",
                "  read(v, intType());",
                "});",
            ],
        ),
        // Literal braces stay doubled, as in the pattern.
        (
            "line \"size {{c}} \\\\ {n:int}\"\n",
            &["readLine(\"size {{c}} \\\\ {}\", capture(n, intType()));"],
        ),
    ]);
}

#[test]
fn sections() {
    assert_statements(&[
        (
            "n: int\nsections until eof skip other {\n  optional title: \"T\" word\n  \
             many notes: \"N\" int\n  w: \"W\" int default 3\n  \
             required when n > 1 k: \"K\" int\n  pts: after \"P\" [n] line int\n  \
             _: \"Z\" word\n}\n",
            &[
                "sections(",
                "    untilEof(),",
                "    skipOther(),",
                "    () -> {",
                "      arm(title, \"T\", optional(), word());",
                "      arm(notes, \"N\", many(), intType());",
                "      arm(w, \"W\", intType().withDefault(3));",
                "      arm(k, \"K\", requiredWhen(n.gt(1)), intType());",
                "      arm(pts, after(\"P\"), array(n, line(intType())));",
                "      discardArm(\"Z\", word());",
                "    });",
            ],
        ),
        (
            "sections until \"END\" {\n  n: \"N\" int\n}\n",
            &[
                "sections(",
                "    until(\"END\"),",
                "    () -> {",
                "      arm(n, \"N\", intType());",
                "    });",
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
                "read(",
                "    v,",
                "    choice(() -> {",
                "      when(",
                "          \"p\",",
                "          \"p\",",
                "          () -> {",
                "            read(vQ, intType());",
                "          });",
                "      otherwise(\"none\", () -> {});",
                "    }));",
            ],
        ),
        // Two arms with one field have one handle.
        (
            "u: choice {\n  line \"a\" => a { x: int }\n  line \"b\" => b { x: int }\n}\n\
             check u is a \"first\"\n",
            &[
                "read(",
                "    u,",
                "    choice(() -> {",
                "      whenLine(",
                "          \"a\",",
                "          \"a\",",
                "          () -> {",
                "            read(uX, intType());",
                "          });",
                "      whenLine(",
                "          \"b\",",
                "          \"b\",",
                "          () -> {",
                "            read(uX, intType());",
                "          });",
                "    }));",
                "check(u.is(\"a\"), \"first\");",
            ],
        ),
        (
            "n: int\nc: if n > 1 then int else 0..\n",
            &["read(c, ifThenElse(n.gt(1), intType(), atLeast(0)));"],
        ),
    ]);
}

#[test]
fn instances() {
    assert_statements(&[
        (
            "instances key name {\n  name: word\n  x: int\n}\n",
            &[
                "instances(",
                "    key(name),",
                "    () -> {",
                "      read(name, word());",
                "      read(x, intType());",
                "    });",
            ],
        ),
        (
            "instances 3 {\n  x: int\n}\n",
            &["instances(", "    lit(3),", "    () -> {"],
        ),
    ]);
}

#[test]
fn expressions_are_methods_and_functions() {
    let declarations = "x: int\nxs: [2] int\nv: choice { \"p\" => p {} }\nps: [2] { a: int }\n";
    let cases: &[(&str, &[&str])] = &[
        (
            "total = sum(xs) * 2",
            &["compute(total, sum(xs).times(2));"],
        ),
        // A local that nothing uses gets no variable.
        ("let half = x / 2", &["let(\"half\", x.div(2));"]),
        (
            "let half = x / 2\ny = half + 1",
            &[
                "var half = let(\"half\", x.div(2));",
                "compute(y, half.plus(1));",
            ],
        ),
        (
            "check x >= 0 && !(x < 0) \"sign\"",
            &["check(x.ge(0).and(x.lt(0).not()), \"sign\");"],
        ),
        (
            "check v is p || x == 1 \"tag\"",
            &["check(v.is(\"p\").or(x.eq(1)), \"tag\");"],
        ),
        (
            "s = sum(e in xs where e > 0: e % 3)",
            &["compute(s, over(xs).filter(e -> e.gt(0)).sum(e -> e.rem(3)));"],
        ),
        (
            "a = any(e in xs: e == 0)",
            &["compute(a, over(xs).any(e -> e.eq(0)));"],
        ),
        (
            "k = sum(p in ps: p.a) + ps[1].a",
            &["compute(k, over(ps).sum(p -> p.get(psA)).plus(ps.at(1).get(psA)));"],
        ),
        (
            "m = max(xs) + min(xs) + size(xs)",
            &["compute(m, max(xs).plus(min(xs)).plus(size(xs)));"],
        ),
        ("d = distinct(xs)", &["compute(d, distinct(xs));"]),
        (
            "check all(e in xs: e > 0) at xs \"positive\"",
            &["checkAt(over(xs).all(e -> e.gt(0)), xs, \"positive\");"],
        ),
        // A literal receiver takes `lit`, an argument does not.
        (
            "y = x - (1 - x)",
            &["compute(y, x.minus(lit(1).minus(x)));"],
        ),
        (
            "y = x * 0 + 9007199254740993",
            &["compute(y, x.times(0).plus(9007199254740993L));"],
        ),
        ("y = 3.0 + 1.5", &["compute(y, lit(3.0).plus(1.5));"]),
        // As Double.toString prints it, which Error Prone asks for.
        ("y = -5e-324", &["compute(y, lit(-4.9e-324));"]),
        ("y = \"a\" == \"b\"", &["compute(y, lit(\"a\").eq(\"b\"));"]),
        (
            "y = -x + 1 > 0 || x != 2",
            &["compute(y, x.neg().plus(1).gt(0).or(x.ne(2)));"],
        ),
        // The builder does not know the type of a library constant.
        (
            "y = iris.max_int + 1",
            &["compute(y, library(\"iris\", \"max_int\").plus(1).asInt());"],
        ),
    ];
    for (statement, expected) in cases {
        assert_statements(&[(&format!("{declarations}{statement}\n"), expected)]);
    }
}

/// A handle outside the result is private and stands for the fields of a
/// named type or a discarded block.
#[test]
fn handles_follow_the_success_schema_and_leave_out_locals() {
    let checked = code(
        "stations: [2] {\n  sections until \"END\" { optional elevation: \"E\" int }\n  \
         check present(elevation) \"missing\"\n}\nlet twice = 2\n",
    );
    assert!(
        checked.contains(
            "  static final IntField<long[]> stationsElevation = int1(\"stations.elevation\");\n"
        ),
        "{checked}"
    );
    assert!(!checked.contains("twice ="), "{checked}");
    let named = code("type S = { a: int }\nxs: [2] S\n_: { q: int }\n");
    for handle in [
        "  static final IntField<long[]> xsA = int1(\"xs.a\");\n",
        "  private static final IntField<Long> a = intField(\"a\");\n",
        "  private static final IntField<Long> q = intField(\"q\");\n",
        "      read(a, intType());\n",
    ] {
        assert!(named.contains(handle), "{handle}\n{named}");
    }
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
        (
            source,
            &["static final IntField<Long> vW = intField(\"v.w\");"],
        ),
        (
            source,
            &[
                "private static final StringField<@Nullable String> vW2 = optional(stringField(\"v.w\"));",
            ],
        ),
        (source, &["read(vW, intType());"]),
        (
            source,
            &["read(vW2, word());", "check(vW2.ne(\"x\"), \"not x\");"],
        ),
        (source, &["read(vW3, array(2, intType()));"]),
        (source, &["check(vW.gt(10), \"big\");"]),
        // A computed field is a record or a choice as its value is.
        (
            "v: choice { \"a\" => a {}, \"b\" => b {} }\nx = v\n",
            &["compute(x, v);"],
        ),
        (
            concat!(
                "u: choice { \"a\" => a {}, \"b\" => b {} }\n",
                "v: choice { \"a\" => a { w: int }, \"b\" => b { w = u } }\n",
                "check v is a \"not a\"\n",
            ),
            &["compute(vW2, u.dynamic());"],
        ),
    ]);
}

#[test]
fn strings_are_ascii() {
    assert_statements(&[
        ("expect \"it's\"\n", &["expect(\"it's\");"]),
        (
            "expect \"say \\\"hi\\\"\"\n",
            &["expect(\"say \\\"hi\\\"\");"],
        ),
        (
            "expect \"\u{e9}\\t\u{1f600}\"\n",
            &["expect(\"\\u00e9\\t\\ud83d\\ude00\");"],
        ),
    ]);
}

/// A handle is its path in camel case, with a suffix where Java reserves the
/// name. A variable gives way to the names in its scope.
#[test]
fn identifiers_are_camel_case_and_avoid_the_names_of_java() {
    let code = code(
        "in: int\nnew: int\nover: int\ncamelCase: int\nn_jobs: int\njava: int\n\
         xs: [2] { catch: int }\nlet new_ = in + 1\ny = new_\nlet y_ = y\nz = y_\n\
         k = sum(in_ in xs: in_.catch)\n",
    );
    for statement in [
        "read(in, intType());",
        "read(newField, intType());",
        "read(over, intType());",
        "read(camelCase, intType());",
        "read(nJobs, intType());",
        "read(javaField, intType());",
        "read(xsCatch, intType());",
        "var y2 = let(\"y_\", y);",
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

/// Blocks nested four deep go to a method of their own, which takes the
/// variables it uses, so that no line runs far to the right.
#[test]
fn deep_blocks_are_methods() {
    let open: String = (0..5).map(|level| format!("b{level}: {{\n")).collect();
    let deep = format!("p: int\nlet l = p + 1\n{open}v: 0..<l\n{}", "}\n".repeat(5));
    assert_statements(&[
        (&deep, &["read(b0B1B2B3, block(() -> b3Body(l)));"]),
        (
            &deep,
            &[
                "private static void b3Body(IntExpr l) {",
                "  read(",
                "      b0B1B2B3B4,",
                "      block(() -> {",
                "        read(b0B1B2B3B4V, atLeast(0).below(l));",
                "      }));",
                "}",
            ],
        ),
    ]);
}

#[test]
fn layouts_are_those_of_google_java_format() {
    let long = "n".repeat(60);
    let text = "t".repeat(90);
    let wide = "n".repeat(96);
    assert_statements(&[
        // Names wider than a line: a receiver, a parameter and a variable.
        (
            &format!("{wide}: int\ncheck {wide} > 0 \"m\"\n"),
            &[
                "check(",
                &format!("    {wide}"),
                "        .gt(0),",
                "    \"m\");",
            ],
        ),
        (
            &format!("a: [3] int\nb = sum({wide} in a: {wide})\n"),
            &[
                ".sum(",
                &format!("    {wide} ->"),
                &format!("        {wide}));"),
            ],
        ),
        (
            &format!("let {wide} = 1\na: [{wide}] int\n"),
            &["var", &format!("    {wide} =")],
        ),
        (
            &format!("comment \"{text}\"\n"),
            &["comment(", &format!("    \"{text}\");")],
        ),
        (
            &format!("{long}: int\n"),
            &[
                &format!("static final IntField<Long> {long} ="),
                &format!("    intField(\"{long}\");"),
            ],
        ),
        (
            &format!("type T{long} = 1..9\nx: T{long}\n"),
            &[
                &format!("var t{long} ="),
                &format!("    defineType(\"T{long}\", range(1, 9));"),
            ],
        ),
        // A chain that does not fit breaks before every call after the first.
        (
            &format!("{long}: int\ncheck {long} + {long} > {long} \"m\"\n"),
            &[
                "check(",
                &format!("    {long}"),
                &format!("        .plus({long})"),
                &format!("        .gt({long}),"),
                "    \"m\");",
            ],
        ),
    ]);
}

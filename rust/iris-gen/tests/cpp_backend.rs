//! The C++ text of each production, the handles of a builder program, its
//! includes and layout, and each identifier rule. `gecode-iris`'s
//! `builder_round_trip_cpp` test compiles, formats and runs the programs.
use gecode_iris_gen::{Language, builder_code};
use gecode_iris_sema::analyze;
use gecode_iris_syntax::{LanguageVersion, parse};

fn code(source: &str) -> String {
    let parsed = parse(source.as_bytes(), "test.iris", LanguageVersion::V1_0).unwrap();
    let analysis = analyze(&parsed);
    builder_code(&parsed, &analysis, Language::Cpp).expect("the spec is accepted")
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

#[test]
fn settings() {
    assert_statements(&[
        ("format \"demo\"\n", &["b.format(\"demo\");"]),
        ("comment \"c\" \"%\"\n", &["b.comment({\"c\", \"%\"});"]),
        ("stop \"EOF\"\n", &["b.stop(\"EOF\");"]),
        ("ignore blank lines\n", &["b.ignore_blank_lines();"]),
        ("separators \",\"\n", &["b.separators(\",\");"]),
        (
            "param scale: int = 2\nx = scale\n",
            &[
                "auto scale = b.param_or(\"scale\", int_(), 2);",
                "auto x = b.compute(\"x\", scale);",
            ],
        ),
    ]);
}

#[test]
fn scalar_readers() {
    assert_statements(&[
        (
            "n: 1..\n",
            &["auto n = b.field(\"n\").read(range({.from = 1}));"],
        ),
        (
            "n: int\nx: 0..<n\n",
            &["auto x = b.field(\"x\").read(range({.from = 0, .below = n}));"],
        ),
        (
            "y: ..0\n",
            &["auto y = b.field(\"y\").read(range({.to = 0}));"],
        ),
        (
            "z: 1n..\n",
            &["auto z = b.field(\"z\").read(bigint_range({.from = big(\"1\")}));"],
        ),
        (
            "f: -1.5..1.5\n",
            &["auto f = b.field(\"f\").read(float_range({.from = -1.5, .to = 1.5}));"],
        ),
        (
            "a: 0.. subtract 1\n",
            &["auto a = b.field(\"a\").read(range({.from = 0}).subtract(1));"],
        ),
        (
            "d: decimal places 1 > 0\n",
            &["auto d = b.field(\"d\").read(decimal(1).gt(0));"],
        ),
        (
            "w: line rest\n",
            &["auto w = b.field(\"w\").line().read(rest());"],
        ),
        (
            "k: one of \"a\" | \"b\" as indices from 1\n",
            &["auto k = b.field(\"k\").read(one_of({\"a\", \"b\"}).as_indices_from(1));"],
        ),
        (
            "cs: line chars \"ab\" as indices from 0\n",
            &["auto cs = b.field(\"cs\").line().read(chars_of(\"ab\").as_indices_from(0));"],
        ),
        (
            "r: line raw\n",
            &["auto r = b.field(\"r\").line().read(raw());"],
        ),
        ("_: word\n", &["b.discard().read(word());"]),
        (
            "type Count = 1..\nn: Count\n",
            &[
                "auto count = b.define_type(",
                "\"Count\", [&](auto r1) { return r1.read(range({.from = 1})); });",
                "auto n = b.field(\"n\").read(ty(count));",
            ],
        ),
    ]);
}

#[test]
fn arrays_and_matrices() {
    assert_statements(&[
        (
            "n: int\nxs: [n] int\n",
            &["auto xs = b.field(\"xs\").each(n).read(int_());"],
        ),
        (
            "ys: [] line int\n",
            &["auto ys = b.field(\"ys\").open().line().read(int_());"],
        ),
        (
            "zs: [until 0] int\n",
            &["auto zs = b.field(\"zs\").until_number(0).read(int_());"],
        ),
        (
            "ws: [until \"end\"] word\n",
            &["auto ws = b.field(\"ws\").until(\"end\").read(word());"],
        ),
        (
            "ns: [until -1] int\n",
            &["auto ns = b.field(\"ns\").until_number(-1).read(int_());"],
        ),
        (
            "bs: [until blank] line int\n",
            &["auto bs = b.field(\"bs\").until_blank().line().read(int_());"],
        ),
        (
            "n: int\nps: [n as i] { v: int, check v >= i \"order\" }\n",
            &[
                "auto [r1, i] = b.field(\"ps\").each_as(n);",
                "auto t2 = r1.block([&](auto &s1) {",
                "auto v = s1.field(\"v\").read(int_());",
                "s1.check(v >= i, \"order\");",
                "return v;",
                "});",
                "auto [ps, v] = t2;",
            ],
        ),
        (
            "n: int\nm: matrix[n, n] 0.. strict\n",
            &["auto m = b.field(\"m\").read(matrix(n, n, range({.from = 0})).strict());"],
        ),
        (
            "n: int\ng: matrix[n, n] int wrapped\n",
            &["auto g = b.field(\"g\").read(matrix(n, n, int_()).wrapped());"],
        ),
        (
            "ks: keyed 2 by id from 1 line { id: int, x: int }\n",
            &[
                "auto t1 = b.field(\"ks\").keyed(2, \"id\", 1, [&](auto &s1) {",
                "auto id = s1.field(\"id\").read(int_());",
                "auto x = s1.field(\"x\").read(int_());",
                "return std::tuple(id, x);",
                "});",
                "auto [ks, t2] = t1;",
                "auto [id, x] = t2;",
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
                "auto a = b.capture(\"a\", int_());",
                "b.line(pattern(\"{} and {}\", a, discard_capture(word())));",
            ],
        ),
        (
            "line { u: int, v: int }\n",
            &[
                "auto t1 = b.line_block([&](auto &s1) {",
                "auto u = s1.field(\"u\").read(int_());",
                "auto v = s1.field(\"v\").read(int_());",
                "return std::tuple(u, v);",
                "});",
                "auto [u, v] = t1;",
            ],
        ),
    ]);
}

#[test]
fn sections() {
    assert_statements(&[(
        "sections until eof {\n  _: \"T\" word\n  n: \"N\" int\n}\n",
        &[
            "auto t1 = b.sections(eof()).arms([&](auto &a1) {",
            "a1.discard({\"T\"}).read(word());",
            "auto n = a1.arm(\"n\", {\"N\"}).read(int_());",
            "return n;",
            "});",
            "auto n = t1;",
        ],
    )]);
}

#[test]
fn choices_and_conditionals() {
    assert_statements(&[
        (
            "v: choice {\n  \"p\" => p { q: int }\n  otherwise => none {}\n}\n",
            &[
                "auto t2 = b.field(\"v\").choice([&](auto &c1) {",
                "auto t1 = c1.token(\"p\", [&](auto &s2) {",
                "s2.pattern(pattern(\"p\"));",
                "auto q = s2.field(\"q\").read(int_());",
                "return q;",
                "});",
                "auto q = t1;",
                "c1.otherwise(\"none\", [&](auto &) {});",
                "return q;",
                "});",
                "auto [v, q] = t2;",
            ],
        ),
        (
            "n: int\nc: if n > 1 then int else 0..\n",
            &[
                "auto f1 = [&](auto r2) { return r2.read(int_()); };",
                "auto f2 = [&](auto r2) { return r2.read(range({.from = 0})); };",
                "auto t3 = b.field(\"c\").if_(n > 1, f1, f2);",
                "auto c = std::get<0>(t3);",
            ],
        ),
    ]);
}

#[test]
fn instances() {
    assert_statements(&[(
        "instances key name {\n  name: word\n  x: int\n}\n",
        &[
            "auto t1 = b.instances([&](auto &i1) {",
            "auto name_2 = i1.field(\"name\").read(word());",
            "auto x = i1.field(\"x\").read(int_());",
            "i1.key(name_2);",
            "return std::tuple(name_2, x);",
            "});",
            "auto [name_2, x] = t1;",
        ],
    )]);
}

#[test]
fn expressions_locals_and_comprehensions() {
    assert_statements(&[
        (
            "x: int\ny = x * 0\n",
            &["auto y = b.compute(\"y\", x * 0);"],
        ),
        (
            "x: int\ny = x + 1 > 0 && x > 0\n",
            &["auto y = b.compute(\"y\", x + 1 > 0 && x > 0);"],
        ),
        // `!` on a literal stays in the spec; C++ would fold it.
        (
            "x: int\ncheck x > 0 && !(!false) \"not\"\ncheck !true \"t\"\n",
            &[
                "b.check(x > 0 && !(!lit(false)), \"not\");",
                "b.check(!lit(true), \"t\");",
            ],
        ),
        (
            "x: int\nlet y = x + 1\nz = y\n",
            &[
                "auto y = b.let(\"y\", x + 1);",
                "auto z = b.compute(\"z\", y);",
            ],
        ),
        (
            "xs: [2] int\nt = sum(x in xs: x * 2)\ncheck all(x in xs: x > 0) \"pos\"\n",
            &[
                "auto t = b.compute(\"t\", over(xs).sum([&](const auto &x) { return x * 2; }));",
                "b.check(over(xs).all([&](const auto &x_2) { return x_2 > 0; }), \"pos\");",
            ],
        ),
    ]);
}

#[test]
fn handles_follow_the_success_schema_and_leave_out_locals() {
    let code = code("n: 1..\nlet m = n + 1\nrows: [n] { v: int }\n");
    assert!(
        code.contains(
            "struct Handles {\n  Field<std::int64_t> n;\n  Field<Record, 1> rows;\n  \
             Field<std::int64_t, 1> rows_v;\n};"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "  Handles handles{\n      .n = n,\n      .rows = rows,\n      .rows_v = v,\n  };"
        ),
        "{code}"
    );
    assert!(!code.contains(".m ="), "{code}");
}

#[test]
fn a_program_includes_what_it_uses_and_prints_its_spec() {
    let program = code("format \"demo\"\n");
    assert!(
        program.starts_with("#include <iris/build.hpp>\n\n#include <exception>\n"),
        "{program}"
    );
    assert!(
        program.contains("\nnamespace {\n\nusing namespace iris::build;\n"),
        "{program}"
    );
    assert!(
        program.contains("  return {std::move(b), Handles{}};\n"),
        "{program}"
    );
    assert!(program.ends_with(
        "int main() {\n  try {\n    std::cout << builder().first.source();\n  } catch (const \
         std::exception &error) {\n    std::cerr << error.what() << '\\n';\n    return 1;\n  }\n  \
         return 0;\n}\n"
    ));
    assert!(code("n: int\nxs: [n] { v: int, w: int }\n").contains("#include <tuple>\n"));
}

#[test]
fn identifiers_are_snake_case_and_avoid_keywords_and_the_api() {
    assert_statements(&[
        (
            "camelCase: int\n",
            &["auto camel_case = b.field(\"camelCase\").read(int_());"],
        ),
        (
            "class: int\n",
            &["auto class_2 = b.field(\"class\").read(int_());"],
        ),
        ("b: int\n", &["auto b_2 = b.field(\"b\").read(int_());"]),
        (
            "over: int\n",
            &["auto over_2 = b.field(\"over\").read(int_());"],
        ),
    ]);
}

#[test]
fn a_handle_named_like_a_keyword_or_a_macro_keeps_a_suffix() {
    let code = code("class: int\nassert: int\nstd: int\n");
    for member in [
        "Field<std::int64_t> class_field;",
        "Field<std::int64_t> assert_field;",
        "Field<std::int64_t> std_field;",
    ] {
        assert!(code.contains(member), "{member}: {code}");
    }
}

#[test]
fn deep_blocks_become_functions_before_the_builder() {
    let nested = |depth: usize| -> String {
        let open: String = (0..depth).map(|level| format!("b{level}: {{\n")).collect();
        format!("{open}v: int\n{}", "}\n".repeat(depth))
    };
    let deep = code(&nested(12));
    let helper = deep
        .find("auto block_1(Scope<0, Presence::Required> &s8) {")
        .unwrap_or_else(|| panic!("no helper in:\n{deep}"));
    assert!(
        helper
            < deep
                .find("std::pair<SpecBuilder, Handles> builder()")
                .unwrap()
    );
    assert!(
        deep.contains("[&](auto &s8) { return block_1(s8); }"),
        "{deep}"
    );
    assert!(!code(&nested(4)).contains("block_1"));
}

/// A spec of ten nested blocks inside `outer`, the innermost holding `v` of
/// type `field`, so that a function holds the innermost blocks.
fn deep(outer: &str, field: &str) -> String {
    let open: String = (1..=10).map(|level| format!("a{level}: {{\n")).collect();
    format!(
        "{outer}{open}v: {field}\ncheck v > 0 \"positive\"\n{}",
        "}\n".repeat(10)
    )
}

#[test]
fn a_function_takes_the_outer_variables_it_uses_and_no_method_names() {
    let text = code(&deep("read: int\nfield: int\n", "0..read"));
    assert!(
        text.contains("\nauto block_1(Scope<0, Presence::Required> &s8, const auto &read) {\n"),
        "{text}"
    );
    assert!(text.contains("return block_1(s8, read);"), "{text}");
    let text = code(&deep("read: int\nfield: int\n", "int"));
    assert!(
        text.contains("\nauto block_1(Scope<0, Presence::Required> &s8) {\n"),
        "{text}"
    );
}

#[test]
fn a_long_function_signature_wraps_as_clang_format_wraps_it() {
    let text = code(&deep(
        "first_bound_value: int\nsecond_bound_value: int\n",
        "0..first_bound_value + second_bound_value",
    ));
    assert!(
        text.contains(
            "\nauto block_1(Scope<0, Presence::Required> &s8, const auto &first_bound_value,\n\
             \x20            const auto &second_bound_value) {\n"
        ),
        "{text}"
    );
}

/// The thirteen readers of the format library, by file name.
fn formats() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../formats");
    let mut specs = Vec::new();
    for entry in std::fs::read_dir(&root).expect("the format library") {
        let directory = entry.expect("a format directory").path();
        let Ok(files) = std::fs::read_dir(&directory) else {
            continue;
        };
        for file in files {
            let path = file.expect("a format file").path();
            if path
                .extension()
                .is_some_and(|extension| extension == "iris")
            {
                let text = std::fs::read_to_string(&path).expect("a reader spec");
                specs.push((path.display().to_string(), text));
            }
        }
    }
    specs.sort();
    specs
}

#[test]
fn the_format_library_needs_no_clang_format_off_region() {
    let specs = formats();
    assert_eq!(specs.len(), 13, "the thirteen readers");
    for (path, text) in specs {
        let code = code(&text);
        assert!(
            !code.contains("// clang-format off"),
            "{path} has a clang-format off region:\n{code}"
        );
    }
}

#[test]
fn literals_lists_and_lambdas_lay_out_as_clang_format_lays_them_out() {
    let spec = concat!(
        "line \"number of jobs, number of machines, initial seed, upper bound and lower ",
        "bound :\"\n",
        "type Packing = layouts {\n",
        "  \"FULL_MATRIX\" => full\n",
        "  \"LOWER_ROW\" => lower by rows\n",
        "  \"UPPER_ROW\" => upper by rows\n",
        "}\n",
        "packing: Packing\n",
        "rows: [2] [3] int\n",
        "check all(r in rows: size(r) == 1 || (size(r) > 1 && min(r) > 0)) \"bad\"\n",
        "check all(r in rows: sum(r) + size(r) - 1 <= 10000000) \"wide\"\n",
    );
    let text = code(spec);
    for expected in [
        // A string literal too long for a line, split after spaces.
        concat!(
            "  auto e1 = pattern(\"number of jobs, number of machines, initial seed, upper \"\n",
            "                    \"bound and lower bound :\");\n",
        ),
        // A braced list of braced lists, an element a line.
        concat!(
            "    auto e2 = layouts({{\"FULL_MATRIX\", Packing::Full},\n",
            "                       {\"LOWER_ROW\", Packing::LowerByRows},\n",
            "                       {\"UPPER_ROW\", Packing::UpperByRows}});\n",
        ),
        // A lambda whose body goes on a line of its own.
        concat!(
            "  auto e4 = e3.all([&](const auto &r) {\n",
            "    return size(r) == 1 || (size(r) > 1 && min(r) > 0);\n",
            "  });\n",
        ),
        // A lambda joined on the line after the bracket.
        concat!(
            "  auto e6 = e5.all(\n",
            "      [&](const auto &r_2) { return sum(r_2) + size(r_2) - 1 <= 10000000; });\n",
        ),
    ] {
        assert!(text.contains(expected), "lacks\n{expected}in:\n{text}");
    }
}

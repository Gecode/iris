//! Preparation stays near linear in the size of a reader spec, and the
//! indexes that make it so keep the first error and what facts guarantee.
use gecode_iris_sema::{
    analyze,
    prepare::{Field, Schema},
};
use gecode_iris_syntax::{LanguageVersion, parse};
use std::time::{Duration, Instant};

/// The code of the first error of `source`, with its first span.
fn error(source: &str) -> Option<(String, std::ops::Range<usize>)> {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    let analysis = analyze(&parsed);
    analysis.first_error().map(|error| {
        let bytes = error.range.start().into()..error.range.end().into();
        (error.code.as_str().to_owned(), bytes)
    })
}
/// The schema of the valid reader spec `source`.
fn schema(source: &str) -> Schema {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    let analysis = analyze(&parsed);
    assert_eq!(analysis.first_error(), None, "{source}");
    analysis.prepared.unwrap().schema
}
/// The optional fields of the valid reader spec `source`.
fn optional(source: &str) -> Vec<String> {
    let Schema::Record(fields) = schema(source) else {
        panic!("a record")
    };
    let optional = |Field { name, schema }: Field| match schema {
        Schema::Optional(_) => Some(name),
        _ => None,
    };
    fields.into_iter().filter_map(optional).collect()
}
/// Require the first error of `source` to be `code` at the last `at` in it.
fn fails_at_last(source: &str, code: &str, at: &str) {
    let start = source.rfind(at).unwrap();
    let expected = (code.to_owned(), start..start + at.len());
    assert_eq!(error(source), Some(expected), "{source}");
}
/// `count` pieces of a reader spec, one on each line.
fn lines(count: usize, piece: impl Fn(usize) -> String) -> String {
    let pieces: Vec<_> = (0..count).map(piece).collect();
    pieces.join("\n")
}

/// A reader spec of a form that grows with its argument.
type Family = (&'static str, fn(usize) -> String);
const FAMILIES: [Family; 21] = [
    ("arms", |n| {
        let arms = lines(n, |i| format!("a{i}: \"L{i}\" int"));
        format!("sections until eof {{\n{arms}\n}}")
    }),
    ("arms that use the arm before", |n| {
        let arms = lines(n, |i| format!("a{}: \"L{i}\" 0..a{i}", i + 1));
        format!("sections until eof {{\na0: \"L\" int\n{arms}\n}}")
    }),
    ("labels", |n| {
        let labels: Vec<_> = (0..n).map(|i| format!("\"L{i}\"")).collect();
        format!(
            "sections until eof {{ many a: {} int }}",
            labels.join(" | ")
        )
    }),
    ("branches", |n| {
        let branches = lines(n, |i| format!("\"q{i}\" => t{i} {{ v: int }}"));
        format!("c: choice {{\n{branches}\n}}")
    }),
    ("branches that checks name", |n| {
        let branches = lines(n, |i| format!("\"q{i}\" => t{i} {{ v{i}: int }}"));
        let checks = lines(n, |i| {
            format!("check c is t{i} || present(c.v{i}) || true \"m\"")
        });
        format!("c: choice {{\n{branches}\n}}\n{checks}")
    }),
    ("fields that later statements use", |n| {
        let fields = lines(n, |i| format!("a{i}: int"));
        let uses = lines(n, |i| format!("b{i} = a{i}"));
        format!("{fields}\n{uses}")
    }),
    ("fields of a record", |n| {
        let fields = lines(n, |i| format!("a{i}: int"));
        let uses = lines(n, |i| format!("b{i} = r.a{i}"));
        format!("r: {{\n{fields}\n}}\n{uses}")
    }),
    ("named tests", |n| {
        let tests = lines(n, |i| format!("let b{i} = k == {i}"));
        let checks = lines(n, |i| format!("check !b{i} \"m\""));
        format!("k: int\n{tests}\n{checks}")
    }),
    ("names for one boolean", |n| {
        let names = lines(n, |i| format!("b{} = b{i}", i + 1));
        format!("k: int\nb0 = k > 0\n{names}")
    }),
    ("elements of one record", |n| {
        let copies = lines(n, |i| format!("r{} = r{i}\nx{i} = r{i}.x", i + 1));
        format!("r0: {{ x: int }}\n{copies}")
    }),
    ("types", |n| {
        let types = lines(n, |i| format!("type T{i} = 0..{i}"));
        let uses = lines(n, |i| format!("a{i}: T{i}"));
        format!("{types}\n{uses}")
    }),
    ("arms that a condition requires", |n| {
        let arms = lines(n, |i| format!("required when k == {i} a{i}: \"L{i}\" int"));
        let checks = lines(n, |i| format!("check k != {i} \"m\""));
        format!("k: int\nsections until eof {{\n{arms}\n}}\n{checks}")
    }),
    ("arms that a bound requires", |n| {
        let arms = lines(n, |i| format!("required when k > {i} a{i}: \"L{i}\" int"));
        let checks = lines(n, |i| format!("check k > {i} \"m\""));
        format!("k: int\nsections until eof {{\n{arms}\n}}\n{checks}")
    }),
    ("arms that one test requires", |n| {
        let tests = lines(n, |i| format!("let b{} = b{i} && b{i}", i + 1));
        format!(
            "k: int\nlet b0 = k == 1\n{tests}\nsections until eof {{\nrequired when b{n} a: \"L\" int\n}}"
        )
    }),
    ("fields that checks find present", |n| {
        let first = lines(n, |i| format!("optional a{i}: \"L{i}\" int"));
        let second = lines(n, |i| {
            format!("required when present(a{i}) b{i}: \"M{i}\" int")
        });
        let third = lines(n, |i| format!("check present(a{i}) \"m\""));
        let fourth = lines(n, |i| format!("c{i} = b{i}"));
        format!("sections until eof {{\n{first}\n{second}\n}}\n{third}\n{fourth}\n")
    }),
    ("arms that the arm before requires", |n| {
        let first = lines(n, |i| {
            let next = i + 1;
            format!("required when present(a{i}) a{next}: \"L{i}\" int")
        });
        format!(
            "sections until eof {{\noptional a0: \"L\" int\n{first}\n}}\ncheck present(a0) \"m\"\n"
        )
    }),
    ("named tests of arms that they require", |n| {
        let first = lines(n, |i| {
            let next = i + 1;
            format!(
                "sections until \"E\" {{ required when t{i} a{next}: \"L\" int }}\nlet t{next} = present(a{next})"
            )
        });
        format!(
            "sections until \"E\" {{ optional a0: \"L\" int }}\nlet t0 = present(a0)\n{first}\ncheck t0 \"m\"\n"
        )
    }),
    ("elements that a literal index selects", |n| {
        let first = lines(n, |i| format!("c{i} = rows[{i}].x"));
        let second = lines(n, |i| format!("check present(rows[{i}].x) \"m\""));
        let third = lines(n, |i| {
            format!("required when present(rows[{i}].x) a{i}: \"L{i}\" int")
        });
        format!(
            "rows: [9] {{ sections until \".\" {{ optional x: \"x\" int }} }}\n{first}\n{second}\nsections until eof {{\n{third}\n}}\n"
        )
    }),
    ("copies of one element", |n| {
        let first = lines(n, |i| {
            format!("c{i} = rows[0].x\ncheck present(rows[0].x) \"m\"")
        });
        format!("rows: [9] {{ sections until \".\" {{ optional x: \"x\" int }} }}\n{first}\n")
    }),
    ("facts of inline lines", |n| {
        let first = lines(n, |i| format!("line {{ a{i}: int, check a{i} > 0 \"m\" }}"));
        let second = lines(n, |i| format!("required when a{i} > 0 b{i}: \"L{i}\" int"));
        format!("{first}\nsections until eof {{\n{second}\n}}\n")
    }),
    ("comment prefixes", |n| {
        let prefixes: Vec<_> = (0..n).map(|i| format!("\"c{i}#\"")).collect();
        format!("comment {}\nn: int", prefixes.join(" "))
    }),
];

/// The time of `count` analyses of `source`.
fn time(source: &str, count: u32) -> Duration {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    let start = Instant::now();
    for _ in 0..count {
        let analysis = analyze(&parsed);
        assert_eq!(analysis.first_error().map(|error| &error.message), None);
    }
    start.elapsed()
}

#[test]
fn preparation_scales_linearly() {
    for (name, family) in FAMILIES {
        let (small, large) = (family(500), family(4_000));
        // One analysis of a reader spec eight times as long may take four
        // times as long as eight analyses, where a scan of all earlier names,
        // arms or facts takes eight times. Both take about as long, so other
        // processes slow both alike, and the least times of all attempts
        // count.
        let mut least = (Duration::MAX, Duration::MAX);
        let linear = (0..15).any(|_| {
            least = (least.0.min(time(&small, 8)), least.1.min(time(&large, 1)));
            println!("{name}: 8 of N=500 {:?}; N=4000 {:?}", least.0, least.1);
            least.1 <= least.0 * 4
        });
        assert!(linear, "{name}");
    }
}

#[test]
fn a_long_chain_of_named_tests_needs_no_stack() {
    let source = |check: &str| {
        let tests = lines(20_000, |i| format!("let b{} = b{i} && b0", i + 1));
        format!(
            "k: int\nlet b0 = k == 1\n{tests}\nsections until eof {{\n  required when b20000 a: \"a\" int\n}}\n{check}"
        )
    };
    assert_eq!(optional(&source("")), ["a"]);
    // The first test decides the last, which requires the arm.
    assert!(optional(&source("check b0 \"one\"")).is_empty());
}

#[test]
fn the_first_label_that_overlaps_an_earlier_one_is_the_error() {
    let labels = |labels: &[&str]| {
        let arms: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| format!("  many a{i}: {label} {{}}\n"))
            .collect();
        format!("sections until eof {{\n{}}}\n", arms.concat())
    };
    for legal in [
        // Neither ends at a token boundary in the other.
        &["\"A\"", "\"AB\"", "\"ABC\""][..],
        &["\"A B\"", "\"A C\"", "\"AB C\""],
        // An `after` label wins on a bare line and matches no other.
        &["\"A\"", "after \"A\""],
        &["after \"A\"", "\"A\"", "after \"B:\""],
        &["after \"A\"", "after \"A B\"", "\"A B C\""],
    ] {
        assert_eq!(error(&labels(legal)), None, "{legal:?}");
    }
    for (overlapping, at) in [
        (&["\"A\"", "\"B\"", "\"A B\"", "\"B C\""][..], "\"A B\""),
        (&["\"A B\"", "\"C\"", "\"A\"", "\"C D\""], "\"A\""),
        (&["\"Z\"", "\"A\"", "\"Y\"", "\"A:\""], "\"A:\""),
        (&["\"A:\"", "\"A:B\""], "\"A:B\""),
        (&["after \"A\"", "\"B\"", "after \"A\""], "\"A\""),
        (&["\"A\"", "after \"A\"", "after \"A:\""], "\"A:\""),
        (&["\"A\"", "\"C\"", "after \"A B\""], "\"A B\""),
        (&["after \"A B\"", "\"C\"", "\"A\""], "\"A\""),
        // The last overlap in the order of the labels' texts comes first.
        (&["\"Z\"", "\"Z Z\"", "\"A\"", "\"A A\""], "\"Z Z\""),
        // The first label of an arm is before its second.
        (&["\"B\" | \"A\"", "\"A A\" | \"B B\""], "\"A A\""),
    ] {
        fails_at_last(&labels(overlapping), "E-SOURCE-DUPLICATE", at);
    }
}
#[test]
fn facts_decide_the_arms_that_a_condition_requires() {
    let source = |checks: &str| {
        format!(
            "k: int\nlet first = k == 1\nlet named = first || k == 2\nsections until eof {{\n  \
             required when k == 1 a: \"a\" int\n  required when named b: \"b\" int\n  \
             required when present(a) c: \"c\" int\n  required when k == 2 d: \"d\" int\n}}\n{checks}\n"
        )
    };
    for (checks, expected) in [
        ("", &["a", "b", "c", "d"][..]),
        // That an arm is present is a fact, which decides the next one.
        ("check k == 1 \"m\"", &["d"]),
        ("check first \"m\"", &["d"]),
        ("check k == 2 \"m\"", &["a", "c"]),
        ("check k == 3 \"m\"", &["a", "b", "c", "d"]),
        ("check present(a) \"m\"", &["b", "d"]),
        ("check named \"m\"", &["a", "b", "c", "d"]),
        // The facts of a repetition's element end with it.
        ("rows: [k] { check k == 1 \"m\" }", &["a", "b", "c", "d"]),
    ] {
        assert_eq!(optional(&source(checks)), expected, "{checks}");
    }
}
#[test]
fn bounds_decide_the_arms_that_a_condition_requires() {
    let source = |checks: &str, condition: &str| {
        format!(
            "k: int\nb: bigint\nxs: [k] int\nsections until eof {{\n  \
             required when {condition} a: \"a\" int\n}}\n{checks}\n"
        )
    };
    for (known, condition, required) in [
        ("k > 0", "k > 0", true),
        ("k > 0", "0 < k", true),
        ("k > 0", "k >= 1", true),
        ("k > 0", "k > 1", false),
        ("k > 0", "k < 1", false),
        ("k > 0", "!(k < 1)", true),
        ("k > 0", "k != 0", true),
        ("k > 0", "k == 1", false),
        ("k > 0", "k != 1", false),
        ("!(k > 0)", "k <= 0", true),
        ("!(k <= 0)", "k > 0", true),
        ("0 >= k", "k < 1", true),
        ("0 > k", "k <= -1", true),
        ("0 <= k", "k > -1", true),
        ("k == 3", "k > 2 && k < 4", true),
        ("!(k != 3)", "k >= 3", true),
        ("k != 3", "k > 3 || k < 3", false),
        ("k >= 3 && k <= 3", "k == 3", true),
        ("k >= 3 && k < 5", "k != 5 && k != 2", true),
        ("k > 5 || k > 3", "k >= 4", true),
        ("k > 5 || k > 3", "k >= 5", false),
        ("k > 5 || b > 3n", "k > 5", false),
        ("k > 0 && (k > 5 || b > 3n)", "k > 0", true),
        ("!(k > 5 && b > 3n)", "k <= 5", false),
        ("!(k > 5 || b > 3n)", "k <= 5 && b <= 3n", true),
        // Where the first holds, the second need not.
        ("k <= 0 || k == 7", "k <= 7", true),
        // A minus sign belongs to the literal, also outside parentheses.
        ("k > -2", "k >= -(1)", true),
        ("b > -(2n)", "b >= -1n", true),
        ("b == -5n", "b == -(5n)", true),
        ("k >= iris.max_int", "k == 9223372036854775807", false),
        ("k > iris.max_int", "k == 0", false),
        ("k > iris.max_int", "k != iris.max_int", true),
        (
            "b < 100000000000000000000n",
            "b <= 99999999999999999999n",
            true,
        ),
        ("size(xs) > 0", "size(xs) != 0", true),
        ("size(xs) > 0", "k > 0", false),
        ("size(xs) == 0", "size(xs) == 0", true),
        ("size(xs) != 0", "size(xs) > 0", false),
        // Only a comparison with a literal gives a bound.
        ("k + 0 > 0", "k > 0", false),
        ("k > size(xs) && size(xs) >= 0", "k > 0", false),
        ("all(x in xs: k > 0 && x > 0)", "k > 0", false),
        // No value satisfies these, and the first fact decides.
        ("k > 5 && k < 3", "k == 5", false),
        ("k > 5 && k < 3", "k > 4", true),
        ("k < 3 && k > 5", "k > 4", false),
        ("k < 3 && k > 5", "k < 4", true),
        ("k == 1 && k == 2", "k < 2", true),
        ("k == 1 && k == 2", "k == 2", false),
        ("k != 3 && k == 3", "k == 3", false),
        ("k != 3 && k == 3", "k > 2", true),
        ("k != 0 && k >= 0 && k <= 0", "k != 0", true),
        ("k >= 0 && k <= 0 && k != 0", "k == 0", true),
        ("k < 10 && k > 7 && k < 5", "k < 8", false),
        ("k < 10 && k > 7 && k < 5", "k > 7", true),
    ] {
        let checks = format!("check {known} \"m\"");
        let named = format!("let known = {known}\nlet test = {condition}");
        let expected: &[_] = if required { &[] } else { &["a"] };
        let after = source(&checks, condition);
        assert_eq!(optional(&after), expected, "{known}: {condition}");
        // The check before the sections, both conditions under a name, and
        // the parts of a conjunction in checks of their own.
        let sections = "sections until eof {";
        let before = source("", condition).replace(sections, &format!("{checks}\n{sections}"));
        assert_eq!(optional(&before), expected, "{before}");
        let named = source("", "test").replace(sections, &format!("{named}\n{sections}"))
            + "check known \"m\"";
        assert_eq!(optional(&named), expected, "{named}");
        if !known.contains(['|', '(']) {
            let checks: Vec<_> = known
                .split(" && ")
                .map(|known| format!("check {known} \"m\"\n"))
                .collect();
            let apart = source(&checks.concat(), condition);
            assert_eq!(optional(&apart), expected, "{apart}");
        }
    }
}
#[test]
fn a_bound_holds_only_where_its_condition_does() {
    let sections = "sections until \"END\" { required when k > 0 a: \"a\" int }";
    for (source, required) in [
        (format!("k: int\n{{}}\n{sections}"), false),
        (
            format!("k: int\ntype Rest = {{ {sections} }}\ncheck k > 0 \"m\"\nr: Rest"),
            false,
        ),
        (
            format!("k: int\ncheck k > 0 \"m\"\ntype Rest = {{ {sections} }}\nr: Rest"),
            true,
        ),
        (
            format!(
                "k: int\ntest: if k > 0 then {{ {sections} }} else {{ {} }}",
                sections.replace("k > 0", "k <= 0")
            ),
            true,
        ),
        (
            format!("k: int\nr: if k > 1 then {{ {sections} }} else {{ {sections} }}"),
            false,
        ),
        (
            format!("k: int\ncheck k > 0 \"m\"\ninstances {{ {sections} }}"),
            true,
        ),
        (
            format!("instances {{ k: int, {sections}, check k > 0 \"m\" }}"),
            true,
        ),
        (
            format!("instances {{ k: int, check k > 0 \"m\", {sections} }}"),
            true,
        ),
        (
            format!("k: int\ncheck k > 0 \"m\"\nr: {{ k: int, {sections} }}"),
            false,
        ),
    ] {
        let source = source.replace("\n{}\n", "\n");
        let schema = format!("{:?}", schema(&source));
        assert_eq!(!schema.contains("Optional"), required, "{source}\n{schema}");
    }
}

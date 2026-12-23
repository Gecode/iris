mod support;

use gecode_iris_syntax::{FormatError, FormatOptions, LanguageVersion, format};
use support::checked;

#[test]
fn guide_examples() {
    let guide = include_str!("../../../docs/formatting.md");
    let mut blocks = Vec::new();
    let mut width = 100;
    let mut lines = guide.lines();
    while let Some(line) = lines.next() {
        if line.starts_with("##") {
            width = if line.contains("width 40") { 40 } else { 100 };
        }
        if line == "```iris" {
            let mut block = String::new();
            for line in lines.by_ref() {
                if line == "```" {
                    break;
                }
                block.push_str(line);
                block.push('\n');
            }
            blocks.push((width, block));
        }
    }
    assert_eq!(blocks.len(), 36);
    let mut failures = Vec::new();
    for (index, pair) in blocks.as_chunks::<2>().0.iter().enumerate() {
        let (width, before) = &pair[0];
        let after = &pair[1].1;
        let output = checked(before, *width);
        if &output != after {
            failures.push(format!(
                "pair {} width {width}\nEXPECTED:\n{after}ACTUAL:\n{output}",
                index + 1
            ));
        }
        let formatted_after = checked(after, *width);
        if formatted_after != *after {
            failures.push(format!("after {}: {formatted_after}", index + 1));
        }
    }
    println!("guide pairs checked: {}", blocks.len() / 2);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn rule_snapshots_at_three_widths() {
    let source = include_str!("fixtures/format/rules.iris");
    for (width, expected) in [
        (40, include_str!("fixtures/format/rules.40.txt")),
        (80, include_str!("fixtures/format/rules.80.txt")),
        (100, include_str!("fixtures/format/rules.100.txt")),
    ] {
        assert_eq!(checked(source, width), expected, "rule snapshot at {width}");
    }
}

#[test]
fn supported_readers_and_checks_format_without_changing_their_tree() {
    for width in [40, 80, 100] {
        for source in [
            "n:1..\nrows:[n]line{m:0..\nsteps:[m]{machine:0..<m\nduration:0..}\ncheck distinct(steps.machine) \"duplicate\"}",
            "x: [2] [3] int\ncheck x[0][1] > 0 \"positive\"",
            "number_of_available_machine_types: 1..100\nmachine_after_initial_maintenance: 0..<100",
            "# comment\nn: int\n\nrows: [n] line int",
            "type P = layouts { \"A\" => full, \"B\" => lower diagonal by rows }\nm: matrix[2, 2] int layout p",
            "sections until \"EOF\" {\nrequired when n > 0 xs: after \"XS\" keyed n by id from 1 line { id: int, x: decimal places 2 >= 0 }\n}",
        ] {
            checked(source, width);
        }
    }
}

/// Every syntax diagnostic refuses the whole spec, including an incomplete
/// tree of each 1.0 form, without partial output.
#[test]
fn source_failures_return_no_output() {
    let options = FormatOptions::default();
    assert!(matches!(
        format(b"\xff", "bad", LanguageVersion::SUPPORTED, options),
        Err(FormatError::Source(_))
    ));
    for source in [
        "@",
        "x:",
        "x: int y: int",
        "let x=+ after:int",
        "let x=\"bad\\q\"",
        "line \"{x\"",
        "x: [n",
        "x: [n] {",
        "x: if c then int",
        "x: if c then { a: int }",
        "x: one of \"a\" |",
        "x: decimal places",
        "x: decimal places 2 in 0..",
        "x: keyed n by id from 1 line",
        "x: matrix[2] int",
        "x: matrix[2, 2] int layout",
        "x: 0.. subtract",
        "type P = layouts { \"A\" => }",
        "type P = layouts { \"A\" => lower by }",
        "sections until \"END\" {",
        "sections until \"END\" { a: \"A\" }",
        "sections until \"END\" { a: \"A\" keyed 1.. of int }",
        "sections until \"END\" { required when a: \"A\" int }",
        "sections until \"END\" { a: after int }",
        "check x > 0",
        "check x > 0 at \"message\"",
        "check all(v in xs where : v) \"message\"",
    ] {
        assert!(
            matches!(
                format(
                    source.as_bytes(),
                    "bad",
                    LanguageVersion::SUPPORTED,
                    options
                ),
                Err(FormatError::Syntax(_))
            ),
            "{source}"
        );
    }
    assert_eq!(
        format(
            b"",
            "empty",
            LanguageVersion::SUPPORTED,
            FormatOptions { line_width: 0 }
        ),
        Err(FormatError::InvalidWidth)
    );
}

#[test]
fn source_trivia_and_token_boundaries() {
    for width in [40, 80, 100] {
        for (before, after) in [
            ("", ""),
            (" \t\r\n\n", ""),
            // A comment ends before the carriage return of a CRLF line
            // break, which the formatter writes as a line feed.
            ("\n# comment  \r\n\n\n", "# comment  \n"),
            ("x: [0] {\n\n}\n", "x: [0] {}\n"),
            (
                "x: [1] {\n\n a:int\n\n b:int\n\n}\n",
                "x: [1] {\n  a: int\n\n  b: int\n}\n",
            ),
            (
                "sections until eof {\n\na: \"A\" int\n\nb: \"B\" {\n\n x:int\n\n} \n\n}",
                "sections until eof {\n  a: \"A\" int\n\n  b: \"B\" {\n    x: int\n  }\n}\n",
            ),
            ("let x=1\n\n+2", "let x = 1\n\n  + 2\n"),
            (
                "let x=1 # same token  \r\n+2",
                "let x = 1 # same token  \n  + 2\n",
            ),
            ("a:int , b:int", "a: int,\nb: int\n"),
            (
                "line \"{x:0 .. 9}\\t{y: word} \\\"\\u{e9}\\\\\"",
                "line \"{x:0 .. 9}\\t{y: word} \\\"\\u{e9}\\\\\"\n",
            ),
            ("x:raw", "x: raw\n"),
        ] {
            assert_eq!(checked(before, width), after, "width {width}");
        }
    }
}

#[test]
fn width_boundaries_and_atomic_overflow() {
    // Each scalar counts once, including combining marks, rather than counting
    // UTF-8 bytes or terminal cells. The default line fits at precisely 40.
    let source = format!("let label=\"{}\"", "é".repeat(26));
    assert_eq!(
        checked(&source, 40),
        format!("let label = \"{}\"\n", "é".repeat(26))
    );
    assert_eq!(
        checked(&source, 39),
        format!("let label =\n  \"{}\"\n", "é".repeat(26))
    );
    for width in [1, 2, 5, 40, 80, 100] {
        assert_eq!(
            checked("let long_unbreakable_name=short", width),
            if width >= 33 {
                "let long_unbreakable_name = short\n"
            } else if width >= 7 {
                "let long_unbreakable_name =\n  short\n"
            } else {
                "let long_unbreakable_name = short\n"
            }
        );
    }
    assert_eq!(
        checked(
            "check first_value>0 \"message\" # comment is allowed to overflow the line",
            40
        ),
        "check first_value > 0 \"message\" # comment is allowed to overflow the line\n"
    );
}

#[test]
fn hard_trivia_at_punctuation_and_joins() {
    for width in [40, 80, 100] {
        for (source, expected) in [
            (
                "x: [1] # header\n{a:int}",
                "x: [1] # header\n  {\n  a: int\n}\n",
            ),
            (
                "x: if c then {} # join\nelse {}",
                "x: if c then {} # join\n  else {}\n",
            ),
            (
                "x: [1] {\n\n# body\n\na:int\n\n}",
                "x: [1] {\n  # body\n\n  a: int\n}\n",
            ),
            (
                "type P = layouts { # words\n\"A\" => full # first\n}",
                "type P = layouts { # words\n  \"A\" => full # first\n}\n",
            ),
        ] {
            assert_eq!(checked(source, width), expected);
        }
    }
}

/// A header ends at its first brace. A long line in a nested block does not
/// break the outer header, and a nested header breaks at its own indentation.
#[test]
fn nested_headers_break_at_their_own_indentation() {
    let source = "rows: [2] {\n  m: matrix[2, 2] int layout order\n  a_rather_long_field_name_for_overflow: int\n}\n";
    assert_eq!(checked(source, 44), source);
    assert_eq!(
        checked(source, 36),
        "rows: [2] {\n  m: matrix[2, 2] int layout order\n  a_rather_long_field_name_for_overflow:\n    int\n}\n"
    );
    assert_eq!(
        checked(source, 30),
        "rows: [2] {\n  m: matrix[2, 2] int\n    layout order\n  a_rather_long_field_name_for_overflow:\n    int\n}\n"
    );
}

#[test]
fn readers_added_in_1_0_wrap_at_their_own_breaks() {
    for (source, width, expected) in [
        (
            "x: if flag then 0..100 else 0..1000000",
            20,
            "x: if flag\n  then 0..100\n  else 0..1000000\n",
        ),
        (
            "x: one of \"alpha\" | \"beta\" | \"gamma\" as indices from 1",
            30,
            "x: one of\n  \"alpha\" |\n  \"beta\" |\n  \"gamma\" as indices from 1\n",
        ),
        (
            "x: [count_of_rows * count_of_columns] int",
            36,
            "x: [\n  count_of_rows * count_of_columns\n] int\n",
        ),
        (
            "x: matrix[2, 2] 0..1000 subtract 1 wrapped",
            24,
            "x: matrix[2, 2] 0..1000\n  subtract 1\n  wrapped\n",
        ),
        (
            "check present(x) at x \"x must be present\"",
            20,
            "check present(x)\n  at x\n  \"x must be present\"\n",
        ),
        (
            "check all(v in values where v > 0: v < 9) \"small\"",
            24,
            "check all(\n  v in values\n    where v > 0:\n  v < 9\n)\n  \"small\"\n",
        ),
        (
            "x: if kind == 0 then {a:int} else if kind == 1 && some_long_flag_name > 0 \
             && another_flag_name > 0 then {b:int} else {c:int}",
            40,
            "x: if kind == 0 then {\n  a: int\n} else if kind == 1 &&\n  some_long_flag_name > 0 &&\n  \
             another_flag_name > 0\n  then {\n  b: int\n} else {\n  c: int\n}\n",
        ),
        (
            "x: if c then {a:int} else 0..(some_rather_long_name_aaaa + another_rather_long_name_bbbb)",
            40,
            "x: if c then {\n  a: int\n} else 0..(\n  some_rather_long_name_aaaa +\n    \
             another_rather_long_name_bbbb\n)\n",
        ),
        (
            "x: if c then {a:int} else matrix[2, 2] 0..1000 subtract 1 wrapped",
            30,
            "x: if c then {\n  a: int\n} else matrix[2, 2] 0..1000\n  subtract 1\n  wrapped\n",
        ),
        (
            "sections until eof {\nw: \"n\" keyed 1 .. 4 of 1.. default 1\n}",
            100,
            "sections until eof {\n  w: \"n\" keyed 1..4 of 1.. default 1\n}\n",
        ),
        (
            "instances  problems  key  shop.seed {shop: line \"{seed:int}\"}",
            100,
            "instances problems key shop.seed {\n  shop: line \"{seed:int}\"\n}\n",
        ),
        ("instances{x:int}", 100, "instances {\n  x: int\n}\n"),
        ("x: line  chars", 100, "x: line chars\n"),
        (
            "x: line chars \".#\"  as indices from 1",
            100,
            "x: line chars \".#\" as indices from 1\n",
        ),
    ] {
        assert_eq!(checked(source, width), expected, "{source} at {width}");
    }
}

#[test]
fn choices_put_each_branch_on_its_own_line() {
    let source = "x: [] line choice { \"a {n:int}\" => a {}, otherwise => b { w: 1n.. } }\n\
                  check x[0] is a || -2n < 18446744073709551615n \"tag\"\n";
    let expected = "x: [] line choice {\n  \"a {n:int}\" => a {},\n  otherwise => b {\n    w: 1n..\n  }\n}\n\
                    check x[0] is a || -2n < 18446744073709551615n \"tag\"\n";
    for width in [40, 80, 100] {
        let output = checked(source, width);
        if width == 40 {
            assert_eq!(
                output,
                "x: [] line choice {\n  \"a {n:int}\" => a {},\n  otherwise => b {\n    w: 1n..\n  }\n}\n\
                 check x[0] is a ||\n  -2n < 18446744073709551615n\n  \"tag\"\n"
            );
        } else {
            assert_eq!(output, expected);
        }
    }
}

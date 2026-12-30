use gecode_iris_syntax::{LanguageVersion, parse};
#[test]
fn readers_expressions_and_recovery_keep_exact_source_bytes() {
    for source in [
        "n: 1..\njobs: [n] line { m: 0..\nsteps: [m] { machine: 0..<m\nduration: 0.. }\ncheck distinct(steps.machine) \"duplicate\" }",
        "rows: [2] line [3] int",
        "n: int\nx: [n] int\ncheck x[0] >= 0 \"nonnegative\"",
        "x:",
        "jobs: [2] { x:",
        "repeat 2 {x:int}",
        "x: int y: int",
        "x: if f == 1 then { a: int } else 0..1",
        "xs: keyed n by id from 1 line { id: int, x: -1e9..1e9 }",
        "x: decimal places 2 in 0..<100\ny: decimal places 1 > 0",
        "type P = layouts {\n\"A\" => full, \"B\" => upper diagonal by columns\n}",
        "r = round(x) + floor(x) + ceil(x)",
        "type P = layouts { \"A\" => lower }",
    ] {
        let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
        assert_eq!(parsed.syntax().to_string(), source);
        if [
            "x:",
            "jobs: [2] { x:",
            "repeat 2 {x:int}",
            "x: int y: int",
            "type P = layouts { \"A\" => lower }",
        ]
        .contains(&source)
        {
            assert!(!parsed.diagnostics().is_empty(), "{source}");
        } else {
            assert!(
                parsed.diagnostics().is_empty(),
                "{source} {:?}",
                parsed.diagnostics()
            );
        }
    }
}

mod support;

#[test]
fn choices_tag_tests_and_bigint_literals_have_their_own_nodes() {
    let cases = [
        (
            "x: choice { line \"p {n:int}\" => a {}, otherwise => b { w: bigint } }",
            "(Root(Declaration Ident:\"x\" Punct:\":\"(Type(Choice Ident:\"choice\" Punct:\"{\"\
             (Branch Ident:\"line\"(Pattern Quote:\"\\\"\"(PatternText PatternToken:\"p\")\
             (PatternBlank PatternToken:\" \")(Capture Punct:\"{\" Ident:\"n\" Punct:\":\"\
             (Type(BaseType Ident:\"int\")) Punct:\"}\") Quote:\"\\\"\") Punct:\"=>\" Ident:\"a\"\
             (Block Punct:\"{\" Punct:\"}\")) Punct:\",\"(Branch Ident:\"otherwise\" Punct:\"=>\" \
             Ident:\"b\"(Block Punct:\"{\"(Declaration Ident:\"w\" Punct:\":\"\
             (Type(BaseType Ident:\"bigint\"))) Punct:\"}\")) Punct:\"}\"))))",
        ),
        (
            "check v is soft && w < 18n \"m\"",
            "(Root(Check Ident:\"check\"(Binary(TagTest(Name Ident:\"v\") Ident:\"is\" \
             Ident:\"soft\") Punct:\"&&\"(Binary(Name Ident:\"w\") Punct:\"<\"\
             (Literal BigInteger:\"18n\"))) String:\"\\\"m\\\"\"))",
        ),
        (
            "xs: [until -0n] 1n..",
            "(Root(Declaration Ident:\"xs\" Punct:\":\"(Type(ArrayReader Punct:\"[\"\
             (Until Ident:\"until\"(Unary Punct:\"-\"(Literal BigInteger:\"0n\"))) Punct:\"]\"\
             (Type(Range(Literal BigInteger:\"1n\") Punct:\"..\"))))))",
        ),
    ];
    for (source, expected) in cases {
        let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
        assert!(
            parsed.diagnostics().is_empty(),
            "{source} {:?}",
            parsed.diagnostics()
        );
        assert_eq!(support::tree(&parsed.syntax()), expected, "{source}");
    }
    // An `n` that a name continues is a separate name, as before.
    let parsed = parse(b"x = 1nx", "reader", LanguageVersion::SUPPORTED).unwrap();
    assert!(!parsed.diagnostics().is_empty());
}

#[test]
fn instances_take_an_optional_count_and_key_path() {
    for source in [
        "instances { x: int }",
        "instances 3 { x: int }",
        "instances key name { name: word }",
        "instances problems key shop.seed { shop: line \"{seed:int}\" }",
        "instances (key) { x: int }",
        "instances n key ids[0] { ids: [1] int }",
        "x: line chars",
        "x: line chars \".#\"",
        "x: line chars \"01\" as indices from 1",
    ] {
        let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
        assert_eq!(parsed.syntax().to_string(), source);
        assert!(
            parsed.diagnostics().is_empty(),
            "{source} {:?}",
            parsed.diagnostics()
        );
    }
    for source in [
        "instances key { x: int }",
        "instances 3",
        "x: line chars as indices from 1",
    ] {
        let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
        assert_eq!(parsed.syntax().to_string(), source);
        assert!(!parsed.diagnostics().is_empty(), "{source}");
    }
    // A parenthesized `key` is a count expression, not the key keyword.
    let parsed = parse(
        b"instances (key) { x: int }",
        "reader",
        LanguageVersion::SUPPORTED,
    )
    .unwrap();
    let tree = support::tree(&parsed.syntax());
    assert!(tree.contains("(Parenthesized"), "{tree}");
}

/// The code and raw span of the first diagnostic of `source`.
fn first_diagnostic(source: &str) -> (&'static str, std::ops::Range<usize>) {
    let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
    let diagnostic = parsed.diagnostics().first().expect("a diagnostic");
    (
        diagnostic.code.as_str(),
        diagnostic.range.start().into()..diagnostic.range.end().into(),
    )
}

#[test]
fn only_line_feeds_spaces_and_tabs_are_blank() {
    for (source, span) in [
        ("x: int # a\0b\n", 10..11),
        ("x: int\ry: int\n", 6..7),
        ("x:\u{b}int\n", 2..3),
        ("x:\u{c}int\n", 2..3),
        // The first one is reported, a NUL like any other, also in a string
        // and before an invalid escape, and before a syntax error.
        ("x:\u{c}int # \0\n", 2..3),
        ("x int # \0 \u{b}\n", 8..9),
        ("s = \"a\u{b}\0\\q\"\n", 6..7),
        ("s = \"a\0b\"\n", 6..7),
        ("x = 2 ^ 3\n", 6..7),
    ] {
        assert_eq!(
            first_diagnostic(source),
            ("E-SOURCE-CHARACTER", span),
            "{source:?}"
        );
    }
    let crlf = parse(
        b"x: int\r\ny: int # c\r\n",
        "reader",
        LanguageVersion::SUPPORTED,
    )
    .unwrap();
    assert!(crlf.diagnostics().is_empty(), "{:?}", crlf.diagnostics());
}

#[test]
fn strings_hold_no_raw_control_characters_and_escapes_end_on_characters() {
    for (source, span) in [("x = \"a\tb\"\n", 4..7), ("expect \"\\u{1ß}\"\n", 7..14)] {
        assert_eq!(
            first_diagnostic(source),
            ("E-SOURCE-STRING", span),
            "{source:?}"
        );
    }
}

#[test]
fn syntax_errors_are_at_the_unexpected_token() {
    for (source, span) in [
        // Numbers lex as the grammar's INT, FLOAT and BIG and no further.
        ("x = 1.\n", 5..6),
        ("x = 1.5e\n", 7..8),
        ("k = 5.e3\n", 5..6),
        ("x: [2else] int\n", 5..9),
        ("type C = -1e1.5..2\n", 13..14),
        // A format's name is a string.
        ("format dimacs\nx: int\n", 7..13),
        // Comparisons do not chain.
        ("x: int\nb = x == 1 == true\n", 18..20),
        // Only a scalar in an arm without `after` takes a default.
        (
            "sections until eof { a: \"A\" [2] int default 3 }\n",
            36..43,
        ),
        (
            "sections until eof { a: \"A\" keyed 1..3 of [2] int default 3 }\n",
            50..57,
        ),
        // A matrix element and a parameter take a scalar reader.
        ("m: matrix[1, 1] choice { \"A\" => a {} }\n", 16..22),
        ("param p: [2] int\n", 9..10),
        // Labels follow `after`.
        ("sections until eof { a: after int }\n", 30..33),
        // A name that starts no statement.
        ("x int\n", 2..5),
        ("x", 1..1),
        ("optional b: \"B\" {}\n", 9..10),
        // Only a path, which starts with a name, takes fields and indices.
        ("xs: [2] int\nx = (xs)[0]\n", 20..21),
        ("xs: [2] int\nx = size(xs)[0]\n", 24..25),
        ("x = \"ab\".k\n", 8..9),
        // Nor is a parenthesized name a reader.
        ("type T = int\nx: (T) y\n", 20..21),
    ] {
        assert_eq!(
            first_diagnostic(source),
            ("E-SOURCE-SYNTAX", span),
            "{source:?}"
        );
    }
}

#[test]
fn every_call_may_take_a_binder() {
    for source in [
        "xs: [2] int\nx = max(v in xs: v)\n",
        "x = foo(v in xs: v)\n",
    ] {
        let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
        assert!(
            parsed.diagnostics().is_empty(),
            "{source} {:?}",
            parsed.diagnostics()
        );
    }
}

#[test]
fn a_string_where_a_reader_belongs_names_labels() {
    // The span is the unexpected token; the message explains the string.
    let parsed = parse(b"value: \"v\" 0..\n", "reader", LanguageVersion::SUPPORTED).unwrap();
    let diagnostic = &parsed.diagnostics()[0];
    assert_eq!(
        diagnostic.range,
        gecode_iris_syntax::TextRange::new(11.into(), 12.into())
    );
    assert!(
        diagnostic.message.starts_with("a string is no reader")
            && diagnostic
                .message
                .ends_with("(labels belong in 'sections')"),
        "{}",
        diagnostic.message
    );
}

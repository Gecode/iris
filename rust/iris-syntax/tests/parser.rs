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

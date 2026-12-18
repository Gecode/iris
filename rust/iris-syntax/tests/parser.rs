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

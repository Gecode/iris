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
    ] {
        let parsed = parse(source.as_bytes(), "reader", LanguageVersion::SUPPORTED).unwrap();
        assert_eq!(parsed.syntax().to_string(), source);
        if ["x:", "jobs: [2] { x:", "repeat 2 {x:int}", "x: int y: int"].contains(&source) {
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

use gecode_iris_sema::{analyze, prepare::Schema};
use gecode_iris_syntax::{LanguageVersion, parse};
#[test]
fn schema_and_names_are_prepared_before_any_input() {
    let source = b"n: int\njobs: [n] line { m: 0..\nsteps: [m] { machine: 0..<m\nduration: 0.. }\ncheck distinct(steps.machine) \"duplicate\" }";
    let parsed = parse(source, "reader", LanguageVersion::SUPPORTED).unwrap();
    let analysis = analyze(&parsed);
    assert!(analysis.is_valid(), "{:?}", analysis.diagnostics);
    let Schema::Record(fields) = analysis.prepared.unwrap().schema else {
        panic!()
    };
    assert_eq!(
        fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["n", "jobs"]
    );
    assert!(matches!(fields[1].schema, Schema::Array(_)));
    let unbound = parse(
        b"rows: [0] { machine: 0..<unknown }",
        "reader",
        LanguageVersion::SUPPORTED,
    )
    .unwrap();
    assert!(!analyze(&unbound).is_valid());
}

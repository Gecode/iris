//! Live generation probes cover the supported reader constructs. The archived
//! generator's full 0.1 probes stay with the historical differential tests.
use std::collections::BTreeMap;

use gecode_iris_conformance::differential;
use gecode_iris_core::{Failure, Library, Params, Spec};

#[test]
fn generated_supported_readers_prepare_and_read() {
    let mut read = 0;
    for index in 0..400 {
        let count = index % 17;
        let width = index % 5;
        let (source, input) = match index % 3 {
            0 => (
                "n: int\nrows: [n] line int\ncheck size(rows) == n \"row count\"".to_owned(),
                format!("{count}\n{}", "7\n".repeat(count)),
            ),
            1 => (
                format!("rows: [{count}] [{width}] int"),
                "7 ".repeat(count * width),
            ),
            _ => (
                format!("rows: [{count}] line {{ n: 0..\nvalues: [n] int }}"),
                format!("{width} {}\n", "7 ".repeat(width)).repeat(count),
            ),
        };
        let checked = gecode_iris_cli::check_spec(source.as_bytes(), "generated");
        let spec = Spec::parse(source.as_bytes(), "generated");
        assert_eq!(checked.is_ok(), spec.is_ok());
        let result = spec
            .unwrap()
            .read(input.as_bytes(), "input", &Params::new());
        assert!(result.is_ok(), "{source} {input:?} {result:?}");
        read += 1;
    }
    assert_eq!(read, 400);
}

/// The generator is of use only while most of its specs are valid and many
/// of its inputs reach the end of a read.
#[test]
fn most_generated_1_0_cases_are_valid_and_many_read() {
    const CASES: u64 = 600;
    let mut outcomes = BTreeMap::<String, u64>::new();
    let (mut valid, mut read) = (0, 0);
    for index in 0..CASES {
        let case = differential::generate_1_0(1, index);
        let libraries: Vec<Library> = case
            .libraries
            .iter()
            .filter_map(|library| Library::parse(library, "library").ok())
            .collect();
        let code = |failure: &Failure| match failure {
            Failure::Language(error) => error.code.to_string(),
            other => format!("host: {other:?}"),
        };
        let outcome = match Spec::parse_with_libraries(&case.spec, "generated", &libraries) {
            Err(failure) => {
                format!("spec {}", code(&failure))
            }
            Ok(spec) => {
                valid += 1;
                let mut params = Params::new();
                let given: BTreeMap<String, String> = case
                    .params
                    .as_deref()
                    .map(|text| serde_json::from_str(text).unwrap())
                    .unwrap_or_default();
                for (name, value) in &given {
                    params.set(name.as_str(), value.as_str());
                }
                match spec.read_all(&case.input, "input", &params) {
                    Ok(_) => {
                        read += 1;
                        "read".into()
                    }
                    Err(failure) => {
                        format!("read {}", code(&failure))
                    }
                }
            }
        };
        *outcomes.entry(outcome).or_default() += 1;
    }
    println!("{CASES} generated cases: {outcomes:#?}");
    assert!(valid * 100 >= CASES * 90, "{valid} valid specs");
    assert!(read * 100 >= CASES * 35, "{read} successful reads");
}

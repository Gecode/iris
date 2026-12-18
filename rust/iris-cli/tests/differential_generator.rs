//! Live generation probes cover the supported reader constructs. The archived
//! generator's full 0.1 probes stay with the historical differential tests.
use gecode_iris_core::{Params, Spec};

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

mod support;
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
            support::checked(source, width);
        }
    }
}
#[test]
fn source_failures_return_no_output() {
    use gecode_iris_syntax::*;
    assert!(
        format(
            b"\xff",
            "bad",
            LanguageVersion::SUPPORTED,
            FormatOptions::default()
        )
        .is_err()
    );
    assert!(
        format(
            b"x:",
            "bad",
            LanguageVersion::SUPPORTED,
            FormatOptions::default()
        )
        .is_err()
    );
}

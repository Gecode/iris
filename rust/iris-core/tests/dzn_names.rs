//! Entry names in dzn when the host builds the data. Read data has only Iris
//! names (Specification §5.4), which appendix B.2 spells; other names are
//! quoted when MiniZinc can quote them, and otherwise rendering fails with
//! `E-EXPORT-NAME`.

use gecode_iris_core::{Data, Entry, Failure, Value};

fn data(names: &[&str]) -> Data {
    let entries = names
        .iter()
        .map(|&name| Entry::new(name, Value::from_ints(vec![1], vec![]).unwrap()))
        .collect();
    Data::from_entries(entries).unwrap()
}

fn dzn(names: &[&str]) -> String {
    data(names).to_dzn().unwrap()
}

#[test]
fn quotes_a_name_that_is_not_an_identifier() {
    assert_eq!(dzn(&["a b"]), "'a b' = 1;\n");
    assert_eq!(dzn(&["a-b"]), "'a-b' = 1;\n");
    assert_eq!(dzn(&["a.b"]), "'a.b' = 1;\n");
    assert_eq!(dzn(&["aé"]), "'aé' = 1;\n");
    assert_eq!(dzn(&["a\\b\t\"c%"]), "'a\\b\t\"c%' = 1;\n");
}

#[test]
fn spells_iris_names_as_appendix_b_says() {
    assert_eq!(
        dzn(&["x", "Var", "annotation_2", "var", "_", "_name", "1a", "é"]),
        "x = 1;\nVar = 1;\nannotation_2 = 1;\n'var' = 1;\n'_' = 1;\n'_name' = 1;\n'1a' = 1;\n'é' = 1;\n"
    );
}

#[test]
fn quotes_the_assignment_but_not_the_type_comment() {
    let ragged = Value::from_ints(vec![1, 2, 3], vec![vec![0, 2], vec![0, 1, 3]]).unwrap();
    let data = Data::from_entries(vec![Entry::new("a b", ragged)]).unwrap();
    assert_eq!(
        data.to_dzn().unwrap(),
        "% a b: array[int] of tuple(array[int] of int)\n'a b' = [([1],), ([2, 3],)];\n"
    );
}

#[test]
fn fails_before_writing_for_a_name_dzn_cannot_quote() {
    for (name, shown) in [
        ("", r#""""#),
        ("a'b", r#""a'b""#),
        ("a\nb", r#""a\nb""#),
        ("a\rb", r#""a\x0db""#),
        ("a\0b", r#""a\x00b""#),
    ] {
        let mut out = Vec::new();
        let Failure::Language(error) = data(&["first", name]).write_dzn(&mut out).unwrap_err()
        else {
            panic!("{shown}: a language error")
        };
        assert_eq!(error.code.as_str(), "E-EXPORT-NAME", "{shown}");
        assert_eq!(
            error.message(),
            format!(
                "entry name {shown} has no dzn form: a quoted name must be nonempty and contain \
                 no apostrophe, line feed, carriage return, or NUL"
            )
        );
        assert!(out.is_empty(), "{shown}");
    }
}

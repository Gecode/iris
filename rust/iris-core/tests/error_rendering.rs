//! How a read error shows its input line: the excerpt and caret follow the
//! policy of `gecode_iris_syntax::Excerpt`, and the text has a bounded length
//! whatever the token length or column. (The workspace forbids the unsafe code
//! that counting allocations would take; the excerpt is built from at most 101
//! bytes, and `Display` copies no text.)

use gecode_iris_core::{Error, Failure, Params, Spec};

/// The error of reading `input` with `spec`.
fn read_error(spec: &str, input: &[u8]) -> Error {
    let spec = Spec::parse(spec.as_bytes(), "spec.iris").unwrap();
    match spec.read(input, "input.txt", &Params::new()) {
        Err(Failure::Language(error)) => error,
        other => panic!("expected a language error, got {other:?}"),
    }
}

/// The excerpt and caret lines of `error`'s text.
fn excerpt_lines(error: &Error) -> String {
    let text = error.to_string();
    text.lines().skip(1).take(2).collect::<Vec<_>>().join("\n")
}

/// The longest text these tests accept for one error.
const BOUND: usize = 1024;

#[test]
fn a_long_token_is_quoted_in_part() {
    let token = "a".repeat(1 << 20);
    let error = read_error("x: int", token.as_bytes());
    assert_eq!(
        error.message(),
        format!("expected int, found '{}...'", "a".repeat(100))
    );
    let text = error.to_string();
    assert!(text.len() < BOUND, "{} bytes of text", text.len());
    assert_eq!(
        excerpt_lines(&error),
        format!("     1 | {}...\n       | ^", "a".repeat(100))
    );
}

#[test]
fn a_quoted_token_is_cut_at_a_character_boundary() {
    let token = format!("{}é", "a".repeat(99));
    let error = read_error("x: int", token.as_bytes());
    assert_eq!(
        error.message(),
        format!("expected int, found '{}...'", "a".repeat(99))
    );
    let error = read_error("x: int", "a".repeat(100).as_bytes());
    assert_eq!(
        error.message(),
        format!("expected int, found '{}'", "a".repeat(100))
    );
}

#[test]
fn an_error_far_along_the_line_points_at_the_cut() {
    let mut input = " ".repeat(999_999).into_bytes();
    input.extend_from_slice(b"bad");
    let error = read_error("x: int", &input);
    assert_eq!(error.input_location().unwrap().column, Some(1_000_000));
    let text = error.to_string();
    assert!(text.len() < BOUND, "{} bytes of text", text.len());
    assert_eq!(
        excerpt_lines(&error),
        format!(
            "     1 | {}...\n       | {}^",
            " ".repeat(100),
            " ".repeat(100)
        )
    );
}

#[test]
fn tabs_expand_and_the_caret_follows() {
    let error = read_error("x: int", b"\t\tbad");
    assert_eq!(error.input_location().unwrap().column, Some(3));
    assert_eq!(
        excerpt_lines(&error),
        format!("     1 | {0}bad\n       | {0}^", " ".repeat(16))
    );
    let error = read_error("a: word x: int", b"ab\tbad");
    assert_eq!(error.input_location().unwrap().column, Some(4));
    assert_eq!(
        excerpt_lines(&error),
        format!("     1 | ab      bad\n       | {}^", " ".repeat(8))
    );
}

#[test]
fn wide_characters_take_two_cells() {
    let error = read_error("a: word x: int", "語é bad".as_bytes());
    assert_eq!(error.input_location().unwrap().column, Some(7));
    assert_eq!(excerpt_lines(&error), "     1 | 語é bad\n       |     ^");
}

#[test]
fn a_long_layout_value_is_quoted_in_part() {
    let mut input = "q".repeat(1 << 20).into_bytes();
    input.extend_from_slice(b" 1 2 3 4");
    let error = read_error("f: word  w[2][2]: int layout f", &input);
    assert_eq!(
        error.message(),
        format!("unknown matrix layout '{}...'", "q".repeat(100))
    );
    let json = error.to_json().unwrap();
    assert!(json.len() < BOUND, "{} bytes of JSON", json.len());
    let text = error.to_string();
    assert!(text.len() < BOUND, "{} bytes of text", text.len());
}

#[test]
fn a_long_layout_of_a_rectangular_matrix_is_quoted_in_part() {
    let mut input = "q".repeat(1 << 20).into_bytes();
    input.extend_from_slice(b" 1 2 3 4 5 6");
    let error = read_error("f: word  w[2][3]: int layout f", &input);
    assert_eq!(
        error.message(),
        format!("layout {}... needs a square matrix", "q".repeat(100))
    );
    let json = error.to_json().unwrap();
    assert!(json.len() < BOUND, "{} bytes of JSON", json.len());
}

#[test]
fn a_long_unexpected_string_literal_is_quoted_in_part() {
    let source = format!("x: int \"{}\"\n", "q".repeat(1 << 20));
    let Err(Failure::Language(error)) = Spec::parse(source.as_bytes(), "spec.iris") else {
        panic!("expected a language error");
    };
    let quoted = format!("\"{}...\"", "q".repeat(100));
    assert!(
        error.message().ends_with(&format!("found {quoted}")),
        "{}",
        error.message()
    );
    let json = error.to_json().unwrap();
    assert!(json.len() < BOUND, "{} bytes of JSON", json.len());
}

#[test]
fn a_long_unknown_spec_token_is_quoted_in_part() {
    let source = format!("{}\n", "q".repeat(1 << 20));
    let Err(Failure::Language(error)) = Spec::parse(source.as_bytes(), "spec.iris") else {
        panic!("expected a language error");
    };
    assert_eq!(
        error.message(),
        format!("unknown statement '{}...'", "q".repeat(100))
    );
    let json = error.to_json().unwrap();
    assert!(json.len() < BOUND, "{} bytes of JSON", json.len());
}

#[test]
fn wide_characters_beyond_the_cjk_blocks_take_two_cells() {
    let error = read_error("a: word x: int", "🚀 bad".as_bytes());
    assert_eq!(excerpt_lines(&error), "     1 | 🚀 bad\n       |    ^");
}

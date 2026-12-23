//! The spelling of literals in Iris text.

/// `text` as a string literal. Control characters, which a string cannot
/// hold raw, become escapes.
pub(crate) fn quoted(text: &str) -> String {
    let mut literal = String::with_capacity(text.len() + 2);
    literal.push('"');
    for character in text.chars() {
        match character {
            '"' => literal.push_str("\\\""),
            '\\' => literal.push_str("\\\\"),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                literal.push_str(&format!("\\u{{{:x}}}", u32::from(control)));
            }
            other => literal.push(other),
        }
    }
    literal.push('"');
    literal
}

/// The magnitude of a float as an Iris literal, or `None` when the float is
/// not finite. Rust's shortest round-trip spelling is a valid Iris float
/// after the sign: `1.0`, `0.5`, `1e300` and `1.5e-7`.
pub(crate) fn float_magnitude(value: f64) -> Option<String> {
    value.is_finite().then(|| format!("{:?}", value.abs()))
}

/// Why `name` cannot be printed where a name is required, if it cannot:
/// it is not an identifier, or it is `_`.
pub(crate) fn name_problem(name: &str) -> Option<String> {
    (!is_name(name) || name == "_")
        .then(|| format!("{name:?} is not a name; names are identifiers other than `_`"))
}

/// Whether `name` is an Iris name.
pub(crate) fn is_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_keep_a_point_or_an_exponent() {
        assert_eq!(float_magnitude(1.0).unwrap(), "1.0");
        assert_eq!(float_magnitude(-2.5).unwrap(), "2.5");
        assert_eq!(float_magnitude(1e300).unwrap(), "1e300");
        assert_eq!(float_magnitude(1.5e-7).unwrap(), "1.5e-7");
        assert_eq!(float_magnitude(f64::NAN), None);
    }

    #[test]
    fn control_characters_are_escaped() {
        assert_eq!(quoted("a\"b\\\n\u{1}"), "\"a\\\"b\\\\\\n\\u{1}\"");
    }
}

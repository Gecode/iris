//! The messages of failed checks that a 1.0 case expects.
//!
//! The message of `E-CHECK-FAILED` is the string that ends the check
//! statement, so the reader spec already states it. A case leaves the
//! `message` of its expected error empty, and the runner takes the message
//! from the statement that `spec_span` selects. A case whose expected message
//! is not empty is compared with that message.
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::canonical::Outcome;

/// Fill the empty message of an expected failed check, and those of the
/// rejections in an expected catalog, from the reader spec at `spec`.
pub(crate) fn fill(spec: &Path, expected: &mut Outcome) -> Result<(), String> {
    let errors: Vec<&mut Value> = match expected {
        Outcome::DraftError(error) => vec![error],
        Outcome::DraftData(document) => document
            .get_mut("catalog")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
            .map(|entry| &mut entry["rejection"])
            .filter(|rejection| !rejection.is_null())
            .collect(),
        _ => Vec::new(),
    };
    for error in errors {
        if error["class"] != "check" || error["message"] != "" {
            continue;
        }
        let source = fs::read(spec).map_err(|error| format!("{}: {error}", spec.display()))?;
        let span = &error["spec_span"];
        let message = match (span["start"].as_u64(), span["end"].as_u64()) {
            (Some(start), Some(end)) => statement_message(&source, start, end),
            _ => None,
        };
        let message = message.ok_or(
            "spec_span of a failed check must select the check keyword of a statement \
             that ends in its message",
        )?;
        error["message"] = json!(message);
    }
    Ok(())
}

/// The message of the statement whose keyword `check` is at `start..end`.
///
/// A check is `check EXPR [at PATH] "MESSAGE"`. The message is the first
/// string outside brackets that does not stand where an operand must, which
/// is after a binary operator or after `check` itself. Line breaks are blanks
/// inside brackets, after an operator and before the message; elsewhere a
/// break, like a comma or a closing brace, ends a statement without a message.
fn statement_message(source: &[u8], start: u64, end: u64) -> Option<String> {
    let (start, end) = (usize::try_from(start).ok()?, usize::try_from(end).ok()?);
    if source.get(start..end)? != b"check" {
        return None;
    }
    let source = std::str::from_utf8(&source[end..]).ok()?;
    let mut rest = source;
    let mut depth = 0_usize;
    let mut operand_next = true;
    // Whether a break came after a complete expression.
    let mut after_break = false;
    while let Some(next) = rest.chars().next() {
        match next {
            ' ' | '\t' | '\r' => rest = &rest[1..],
            '#' => rest = &rest[rest.find('\n')?..],
            '\n' => {
                after_break |= depth == 0 && !operand_next;
                rest = &rest[1..];
            }
            '"' => {
                let (text, after) = string(rest)?;
                if depth == 0 && !operand_next {
                    return Some(text);
                }
                operand_next = false;
                rest = after;
            }
            _ if after_break => return None,
            '}' => return None,
            ',' if depth == 0 => return None,
            _ => {
                match next {
                    '(' | '[' => depth += 1,
                    ')' | ']' => depth = depth.checked_sub(1)?,
                    _ => {}
                }
                operand_next = "=<>!&|+-*/%".contains(next);
                rest = &rest[next.len_utf8()..];
            }
        }
    }
    None
}

/// The value of the string literal that starts `source`, and what follows it.
fn string(source: &str) -> Option<(String, &str)> {
    let mut value = String::new();
    let mut chars = source.strip_prefix('"')?.chars();
    loop {
        match chars.next()? {
            '"' => return Some((value, chars.as_str())),
            '\n' => return None,
            '\\' => value.push(match chars.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'u' => {
                    let (digits, after) = chars.as_str().strip_prefix('{')?.split_once('}')?;
                    chars = after.chars();
                    char::from_u32(u32::from_str_radix(digits, 16).ok()?)?
                }
                quoted @ ('"' | '\\') => quoted,
                _ => return None,
            }),
            other => value.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::statement_message;

    fn message(source: &str) -> Option<String> {
        let start = source.find("check").unwrap();
        statement_message(source.as_bytes(), start as u64, start as u64 + 5)
    }

    #[test]
    fn the_message_is_the_string_that_ends_the_statement() {
        for (source, expected) in [
            ("x: int\ncheck x > 0 \"positive\"", "positive"),
            ("check x > 0 \"positive\"\ny: word \"later\"\n", "positive"),
            (
                "xs: [2] { x: int, check x > 0 \"in a block\" }",
                "in a block",
            ),
            ("check x > 0 \"first\", y: word", "first"),
            ("check x > 0 \"first\", check y > 0 \"second\"", "first"),
            (
                "check kind == \"a\" \"must be a\" # not \"this\"\n",
                "must be a",
            ),
            ("check max(a, b) < 3 at xs[0] \"small\"\r\n", "small"),
            (
                r#"check x > 0 "a \"b\" \\ \t\u{e5}""#,
                "a \"b\" \\ \t\u{e5}",
            ),
            ("# \u{e5}\ncheck x > 0 \"\"", ""),
            ("check x > 0\n\"next line\"", "next line"),
            (
                "check x > 0 # why\n\n  # more\n  \"after comments\"",
                "after comments",
            ),
            ("check k ==\n  \"a\"\n  \"must be a\"", "must be a"),
            ("check k == \"a\" &&\r\n  x > 0 \"both\"", "both"),
            (
                "check one_of(k,\n  \"a\", # not \"this\"\n  \"b\"\n) at xs[\n0]\n\"known\"",
                "known",
            ),
            ("check x > 0 \"first\"\nexpect \"END\"", "first"),
        ] {
            assert_eq!(message(source).as_deref(), Some(expected), "{source}");
        }
    }

    #[test]
    fn a_span_without_a_message_has_none() {
        for source in [
            "check x > 0\ny: word \"later\"",
            "check x > 0, y: word \"later\"",
            "check \"a\" == x",
            "check x > 0 \"open\n",
            "check x) \"m\"",
            "checks > 0 \"m",
        ] {
            assert_eq!(message(source), None, "{source}");
        }
        assert_eq!(statement_message(b"x: int \"m\"", 0, 5), None);
        assert_eq!(statement_message(b"check", 0, 90), None);
    }
}

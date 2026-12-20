use std::{ops::Range, sync::Arc};

use crate::{
    Diagnostic, DiagnosticCode, DiagnosticPhase, SourceLocation, SyntaxKind as K,
    diagnostic::text_range, shown_text,
};

#[derive(Debug, Clone)]
pub(crate) struct Token {
    pub kind: K,
    pub range: Range<usize>,
    pub line: usize,
}

impl Token {
    pub fn is_trivia(&self) -> bool {
        matches!(self.kind, K::Whitespace | K::Comment)
    }
}

pub(crate) struct Lexed {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Scan the complete source before the parser sees any token.
pub(crate) fn lex(source: &str, origin: Arc<str>) -> Lexed {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    let mut offset = 0;
    let mut line = 1;
    while offset < bytes.len() {
        let start = offset;
        let mut error = None;
        let mut string_error = None;
        let kind = match bytes[offset] {
            b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => {
                offset += 1;
                while offset < bytes.len() && bytes[offset].is_ascii_whitespace() {
                    offset += 1;
                }
                K::Whitespace
            }
            b'#' => {
                offset += 1;
                while offset < bytes.len() && bytes[offset] != b'\n' {
                    offset += 1;
                }
                K::Comment
            }
            b'"' => {
                let scan = scan_string(source, offset);
                offset = scan.end;
                match scan.failure {
                    None => K::String,
                    Some(failure) => {
                        string_error = Some(failure);
                        error = Some(DiagnosticCode::String);
                        K::Invalid
                    }
                }
            }
            b'0'..=b'9' => {
                offset = scan_number(bytes, offset);
                if big_integer_suffix(bytes, start, offset) {
                    offset += 1;
                    K::BigInteger
                } else {
                    match number_kind(&source[start..offset]) {
                        Some(kind) => kind,
                        None => {
                            error = Some(DiagnosticCode::Number);
                            K::Invalid
                        }
                    }
                }
            }
            byte if is_name_start(byte) => {
                offset += 1;
                while offset < bytes.len() && is_name_character(bytes[offset]) {
                    offset += 1;
                }
                if &source[start..offset] == "gecode"
                    && bytes.get(offset) == Some(&b'.')
                    && bytes
                        .get(offset + 1)
                        .is_some_and(|&byte| is_name_character(byte))
                {
                    offset += 2;
                    while offset < bytes.len() && is_name_character(bytes[offset]) {
                        offset += 1;
                    }
                }
                K::Ident
            }
            _ => {
                let rest = &source[offset..];
                if let Some(punct) = ["..<", "..", "=>", "==", "!=", "<=", ">=", "&&", "||"]
                    .into_iter()
                    .find(|punct| rest.starts_with(punct))
                {
                    offset += punct.len();
                    K::Punct
                } else {
                    let ch = rest.chars().next().expect("offset precedes EOF");
                    offset += ch.len_utf8();
                    if "{}[]()=<>+-*/%^!,.:|".contains(ch) {
                        K::Punct
                    } else {
                        error = Some(DiagnosticCode::Character);
                        K::Invalid
                    }
                }
            }
        };
        if let Some(code) = error {
            // A string's span runs through its invalid escape, or to the end
            // of the source when it is unclosed; its token still ends at the
            // line break, so that parsing can recover on the next line.
            let (message, end) = match code {
                DiagnosticCode::String => {
                    let failure = string_error.take().expect("failed string scan");
                    (failure.message, failure.end)
                }
                DiagnosticCode::Number => (
                    format!("bad number {}", shown_text(&source[start..offset])),
                    offset,
                ),
                _ => (
                    format!(
                        "unexpected character '{}'",
                        shown_text(&source[start..offset])
                    ),
                    offset,
                ),
            };
            diagnostics.push(Diagnostic {
                code,
                message,
                range: text_range(start, end),
                location: SourceLocation {
                    origin: origin.clone(),
                    line,
                    column: Some(source[..start].rsplit('\n').next().unwrap_or("").len() + 1),
                },
                phase: DiagnosticPhase::Lexing,
            });
        }
        tokens.push(Token {
            kind,
            range: start..offset,
            line,
        });
        line += bytes[start..offset]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count();
    }
    Lexed {
        tokens,
        diagnostics,
    }
}

pub(crate) fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}
pub(crate) fn is_name_character(byte: u8) -> bool {
    is_name_start(byte) || byte.is_ascii_digit()
}
pub(crate) fn is_name(text: &str) -> bool {
    text.as_bytes()
        .first()
        .is_some_and(|&byte| is_name_start(byte))
        && text.bytes().all(is_name_character)
}

/// A scanned string literal: where its token ends, and its first failure.
struct StringScan {
    end: usize,
    failure: Option<StringFailure>,
}

/// An invalid string literal and where its diagnostic span ends.
struct StringFailure {
    message: String,
    end: usize,
}

/// Scans the string literal at `start` to its closing quote. An unclosed
/// string ends its token at the line break and its diagnostic at the end of
/// the source; otherwise the first invalid escape, including a backslash
/// before a line break, ends the diagnostic.
fn scan_string(source: &str, start: usize) -> StringScan {
    let bytes = source.as_bytes();
    let mut offset = start + 1;
    let mut failure = None;
    let unclosed = |offset, failure: Option<StringFailure>| StringScan {
        end: offset,
        failure: Some(failure.unwrap_or_else(|| StringFailure {
            message: "unterminated string".into(),
            end: source.len(),
        })),
    };
    while offset < bytes.len() {
        match bytes[offset] {
            b'"' => {
                return StringScan {
                    end: offset + 1,
                    failure,
                };
            }
            b'\n' => return unclosed(offset, failure),
            b'\\' => match scan_escape(source, offset) {
                Ok(next) => offset = next,
                Err(end) if bytes.get(end).is_none() && end == offset + 1 => {
                    return unclosed(end, failure);
                }
                // A backslash before a line break is an invalid escape that
                // includes the break; the token still ends at the break.
                Err(end) if bytes.get(end) == Some(&b'\n') && end == offset + 1 => {
                    let failure = failure.unwrap_or_else(|| StringFailure {
                        message: "invalid escape before a line break in string".into(),
                        end: end + 1,
                    });
                    return unclosed(end, Some(failure));
                }
                Err(end) => {
                    failure.get_or_insert_with(|| StringFailure {
                        message: format!(
                            "invalid escape '{}' in string (use \\n, \\r, \\t, \\\\, \\\" or \\u{{...}} for one Unicode scalar)",
                            shown_text(&source[offset..end])
                        ),
                        end,
                    });
                    offset = end;
                }
            },
            _ => offset += source[offset..].chars().next().expect("not EOF").len_utf8(),
        }
    }
    unclosed(offset, failure)
}

/// The offset after the valid escape at `offset`, or the end of the invalid
/// escape there: the character after the backslash, or more of a `\u{...}`
/// escape. An escape cannot run into a quote or a line break.
fn scan_escape(source: &str, offset: usize) -> Result<usize, usize> {
    let bytes = source.as_bytes();
    match bytes.get(offset + 1) {
        Some(b'n' | b'r' | b't' | b'\\' | b'"') => Ok(offset + 2),
        Some(b'u') => scan_unicode_escape(bytes, offset + 2),
        None | Some(b'\n') => Err(offset + 1),
        Some(_) => {
            let ch = source[offset + 1..].chars().next().expect("not EOF");
            Err(offset + 1 + ch.len_utf8())
        }
    }
}

/// Scans `{h...}` at `offset`: one to six hex digits naming a Unicode scalar.
fn scan_unicode_escape(bytes: &[u8], offset: usize) -> Result<usize, usize> {
    if bytes.get(offset) != Some(&b'{') {
        return Err(offset);
    }
    let digits_start = offset + 1;
    let mut end = digits_start;
    while bytes.get(end).is_some_and(u8::is_ascii_hexdigit) {
        end += 1;
    }
    if bytes.get(end) != Some(&b'}') {
        return Err(if matches!(bytes.get(end), None | Some(b'"' | b'\n')) {
            end
        } else {
            end + 1
        });
    }
    let digits = &bytes[digits_start..end];
    let scalar = (1..=6).contains(&digits.len()).then(|| {
        let text = std::str::from_utf8(digits).expect("hex digits are ASCII");
        u32::from_str_radix(text, 16).ok().and_then(char::from_u32)
    });
    match scalar.flatten() {
        Some(_) => Ok(end + 1),
        None => Err(end + 1),
    }
}

fn scan_number(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() {
        if bytes[end..].starts_with(b"..") {
            break;
        }
        let byte = bytes[end];
        if byte.is_ascii_digit()
            || matches!(byte, b'.' | b'e' | b'E')
            || (matches!(byte, b'+' | b'-') && end > start && matches!(bytes[end - 1], b'e' | b'E'))
        {
            end += 1;
        } else {
            break;
        }
    }
    end
}

/// Whether the digits at `start..end` carry the suffix of a `bigint`
/// literal: an `n` directly after them that no name character continues.
fn big_integer_suffix(bytes: &[u8], start: usize, end: usize) -> bool {
    bytes[start..end].iter().all(u8::is_ascii_digit)
        && bytes.get(end) == Some(&b'n')
        && !bytes
            .get(end + 1)
            .is_some_and(|&byte| is_name_character(byte))
}

fn number_kind(text: &str) -> Option<K> {
    if text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Some(K::Integer);
    }
    let bytes = text.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        pos += 1;
    }
    if bytes.get(pos) == Some(&b'.') {
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
    }
    let significand_end = pos;
    if matches!(bytes.get(pos), Some(b'e' | b'E')) {
        pos += 1;
        if matches!(bytes.get(pos), Some(b'+' | b'-')) {
            pos += 1;
        }
        let exponent_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == exponent_start {
            return None;
        }
    }
    if pos != bytes.len() {
        return None;
    }
    let value = text.parse::<f64>().ok()?;
    let exact_zero = bytes[..significand_end]
        .iter()
        .all(|&byte| matches!(byte, b'0' | b'.'));
    if !value.is_finite() || (!exact_zero && (value == 0.0 || value.is_subnormal())) {
        None
    } else {
        Some(K::Float)
    }
}

/// Decoded byte boundaries map back to raw source boundaries. Escape spellings
/// remain intact when a pattern or its re-lexed types emit raw leaf text.
pub(crate) fn decode_string(text: &str) -> (String, Vec<usize>) {
    let mut decoded = String::new();
    let mut boundaries = vec![1];
    let mut offset = 1;
    while offset < text.len() - 1 {
        let escaped = text.as_bytes()[offset] == b'\\';
        let (ch, next) = decode_string_character(text, offset);
        decoded.push(ch);
        if escaped {
            // Every decoded byte of an escape maps to the end of its spelling.
            boundaries.extend(std::iter::repeat_n(next, ch.len_utf8()));
        } else {
            boundaries.extend(offset + 1..=next);
        }
        offset = next;
    }
    (decoded, boundaries)
}

/// The start of the lexically valid string literal `text`, decoded: its
/// characters until more than `limit` bytes are decoded, so that a message can
/// quote a long literal without decoding all of it.
pub(crate) fn decode_string_start(text: &str, limit: usize) -> String {
    let mut decoded = String::new();
    let mut offset = 1;
    while offset < text.len() - 1 && decoded.len() <= limit {
        let (ch, next) = decode_string_character(text, offset);
        decoded.push(ch);
        offset = next;
    }
    decoded
}

/// The character of the string literal `text` that starts at `offset`, with
/// escapes decoded, and the offset after its spelling.
fn decode_string_character(text: &str, offset: usize) -> (char, usize) {
    if text.as_bytes()[offset] == b'\\' {
        let ch = match text.as_bytes()[offset + 1] {
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'\\' => '\\',
            b'"' => '"',
            b'u' => {
                let close = offset + text[offset..].find('}').expect("valid escape is closed");
                let scalar = u32::from_str_radix(&text[offset + 3..close], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .expect("only lexically valid strings are decoded");
                return (scalar, close + 1);
            }
            _ => unreachable!("only lexically valid strings are decoded"),
        };
        (ch, offset + 2)
    } else {
        let ch = text[offset..].chars().next().expect("inside string");
        (ch, offset + ch.len_utf8())
    }
}

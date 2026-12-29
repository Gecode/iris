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
///
/// The diagnostics are in the order in which a scan of the source finds
/// them, so the first is the first invalid character or string. Only LF,
/// CRLF, space and tab are blank. NUL, a lone CR, a vertical tab and a form
/// feed are forbidden characters anywhere, comments and strings included;
/// one in a string precedes an error that a later character of the string
/// causes.
pub(crate) fn lex(source: &str, origin: Arc<str>) -> Lexed {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    let mut offset = 0;
    let mut line = 1;
    let located = |start: usize, end: usize, line: usize, code, message: String| Diagnostic {
        code,
        message,
        range: text_range(start, end),
        location: SourceLocation {
            origin: origin.clone(),
            line,
            column: Some(source[..start].rsplit('\n').next().unwrap_or("").len() + 1),
        },
        phase: DiagnosticPhase::Lexing,
    };
    while offset < bytes.len() {
        let start = offset;
        let mut failure = None;
        let kind = match bytes[offset] {
            b' ' | b'\t' | b'\n' => {
                offset = blank_end(bytes, offset);
                K::Whitespace
            }
            b'\r' if bytes.get(offset + 1) == Some(&b'\n') => {
                offset = blank_end(bytes, offset);
                K::Whitespace
            }
            b'#' => {
                offset += 1;
                // Only spaces, tabs and line breaks are blank, so a form feed
                // or a vertical tab ends the comment as an invalid character.
                while offset < bytes.len() && !matches!(bytes[offset], b'\n' | b'\r' | 0x0b | 0x0c)
                {
                    offset += 1;
                }
                K::Comment
            }
            b'"' => {
                let scan = scan_string(source, offset);
                offset = scan.end;
                match scan.failure {
                    None => K::String,
                    Some(string) => {
                        failure = Some((DiagnosticCode::String, string.message, string.end));
                        K::Invalid
                    }
                }
            }
            b'0'..=b'9' => {
                let (end, kind) = scan_number(bytes, offset);
                offset = end;
                kind
            }
            byte if is_name_start(byte) => {
                offset += 1;
                while offset < bytes.len() && is_name_character(bytes[offset]) {
                    offset += 1;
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
                    if "{}[]()=<>+-*/%!,.:|".contains(ch) {
                        K::Punct
                    } else {
                        failure =
                            Some((DiagnosticCode::Character, forbidden_character(ch), offset));
                        K::Invalid
                    }
                }
            }
        };
        // A string's span runs through its first invalid character or
        // escape, or to the end of the source when it is unclosed; its token
        // still ends at the line break, so that parsing can recover on the
        // next line.
        let mut failure =
            failure.map(|(code, message, end)| located(start, end, line, code, message));
        let failed_at = failure
            .as_ref()
            .map_or(offset, |failure| failure.range.end().into());
        if source[start..].starts_with(['"', '#']) {
            for at in (start..offset).filter(|at| is_forbidden(bytes, *at)) {
                if at >= failed_at {
                    diagnostics.extend(failure.take());
                }
                let message = forbidden_character(bytes[at].into());
                diagnostics.push(located(
                    at,
                    at + 1,
                    line,
                    DiagnosticCode::Character,
                    message,
                ));
            }
        }
        diagnostics.extend(failure);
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

/// The end of the blank run at `offset`: spaces, tabs, LFs and CRLFs.
fn blank_end(bytes: &[u8], mut offset: usize) -> usize {
    while let Some(&byte) = bytes.get(offset) {
        match byte {
            b' ' | b'\t' | b'\n' => offset += 1,
            b'\r' if bytes.get(offset + 1) == Some(&b'\n') => offset += 2,
            _ => break,
        }
    }
    offset
}

/// Whether the character at `offset` cannot occur anywhere in a source: NUL,
/// a vertical tab, a form feed or a CR that no LF follows.
fn is_forbidden(bytes: &[u8], offset: usize) -> bool {
    match bytes[offset] {
        0 | 0x0b | 0x0c => true,
        b'\r' => bytes.get(offset + 1) != Some(&b'\n'),
        _ => false,
    }
}

/// The message for a character that no token admits here.
fn forbidden_character(ch: char) -> String {
    match ch {
        '\0' => "a reader spec cannot contain NUL".into(),
        '\r' => "a carriage return must be followed by a line feed".into(),
        '^' => "unexpected character '^' (Iris 1.0 has no power operator)".into(),
        _ => format!("unexpected character '{}'", shown_text(&ch.to_string())),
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

/// Names that a declaration, a `let` or a library constant may not have.
const RESERVED_NAMES: &[&str] = &[
    "true",
    "false",
    "until",
    "line",
    "int",
    "float",
    "word",
    "rest",
    "format",
    "comment",
    "stop",
    "ignore",
    "separators",
    "param",
    "instances",
    "let",
    "type",
    "check",
    "expect",
    "skip",
    "sections",
    "if",
    "raw",
    "chars",
    "keyed",
    "matrix",
    "choice",
    "bigint",
    "decimal",
    "one",
    "layouts",
];
/// Whether Source reserves the name `text`.
#[doc(hidden)]
pub fn is_reserved_name(text: &str) -> bool {
    RESERVED_NAMES.contains(&text)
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
            // A forbidden character is reported on its own.
            _ if is_forbidden(bytes, offset) => offset += 1,
            b'\n' | b'\r' => return unclosed(offset, failure),
            control @ 0x01..=0x1f => {
                failure.get_or_insert_with(|| StringFailure {
                    message: format!(
                        "a string cannot contain the control character U+{control:04X} (use \\t, \\n, \\r or \\u{{...}})"
                    ),
                    end: offset + 1,
                });
                offset += 1;
            }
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
                    // A quote or line break that ends the escape also ends
                    // the string.
                    offset = end - usize::from(end > offset + 2 && ends_string(bytes[end - 1]));
                }
            },
            _ => offset += source[offset..].chars().next().expect("not EOF").len_utf8(),
        }
    }
    unclosed(offset, failure)
}

/// Whether `byte` ends a string literal, closed or not.
fn ends_string(byte: u8) -> bool {
    matches!(byte, b'"' | b'\n' | b'\r')
}

/// The offset after the valid escape at `offset`, or the end of the invalid
/// escape there: the character after the backslash, or more of a `\u{...}`
/// escape.
fn scan_escape(source: &str, offset: usize) -> Result<usize, usize> {
    let bytes = source.as_bytes();
    match bytes.get(offset + 1) {
        Some(b'n' | b'r' | b't' | b'\\' | b'"') => Ok(offset + 2),
        Some(b'u') => scan_unicode_escape(source, offset + 2),
        None | Some(b'\n') => Err(offset + 1),
        Some(_) => {
            let ch = source[offset + 1..].chars().next().expect("not EOF");
            Err(offset + 1 + ch.len_utf8())
        }
    }
}

/// Scans `{h...}` at `offset`: one to six hex digits naming a Unicode scalar.
/// An invalid escape ends after the first character that cannot continue
/// it, also when that character ends the string or its line.
fn scan_unicode_escape(source: &str, offset: usize) -> Result<usize, usize> {
    let bytes = source.as_bytes();
    if bytes.get(offset) != Some(&b'{') {
        return Err(offset);
    }
    let digits_start = offset + 1;
    let mut end = digits_start;
    while bytes.get(end).is_some_and(u8::is_ascii_hexdigit) {
        end += 1;
    }
    if bytes.get(end) != Some(&b'}') {
        return Err(end + source[end..].chars().next().map_or(0, char::len_utf8));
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

/// The end and kind of the number at `start`, spelled exactly as the
/// grammar's `BIG`, `FLOAT` or `INT`: digits and `n`; digits, then a point
/// and digits with an optional complete exponent, or a complete exponent
/// alone; or digits. A point or exponent marker that does not complete a
/// float is left for the next token. Whether the value is representable is
/// for preparation to decide.
fn scan_number(bytes: &[u8], start: usize) -> (usize, K) {
    let digits_end = |from: usize| {
        let mut end = from;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        end
    };
    let integer = digits_end(start);
    if bytes.get(integer) == Some(&b'n') {
        return (integer + 1, K::BigInteger);
    }
    let exponent = |from: usize| {
        if !matches!(bytes.get(from), Some(b'e' | b'E')) {
            return None;
        }
        let digits = from + 1 + usize::from(matches!(bytes.get(from + 1), Some(b'+' | b'-')));
        let end = digits_end(digits);
        (end > digits).then_some(end)
    };
    if bytes.get(integer) == Some(&b'.') && bytes.get(integer + 1).is_some_and(u8::is_ascii_digit) {
        let fraction = digits_end(integer + 1);
        return (exponent(fraction).unwrap_or(fraction), K::Float);
    }
    match exponent(integer) {
        Some(end) => (end, K::Float),
        None => (integer, K::Integer),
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

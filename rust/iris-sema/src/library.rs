//! Host libraries: named immutable tables of scalar constants, supplied when
//! a reader spec is prepared (ADR 0024).
//!
//! Every library has a portable declaration. A typed table renders one, so
//! the spans of its failures, and of a later duplicate or reserved
//! namespace, point into that text under the origin `<library NAME>`.
use crate::{BigInt, Error, ErrorCode};
use gecode_iris_syntax::{
    DiagnosticCode, LiteralValue, SourceLocation, TextRange, TextSize, parse_library,
};
use std::{
    fmt::{self, Write as _},
    ops::Range,
    sync::Arc,
};

/// A library: its namespace and its constants in declaration order.
#[derive(Debug, Clone, PartialEq)]
pub struct Library {
    namespace: String,
    pub(crate) namespace_range: TextRange,
    pub(crate) constants: Vec<Constant>,
    declaration: String,
    origin: Arc<str>,
}
/// One constant of a library and where its declaration names it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Constant {
    pub(crate) name: String,
    pub(crate) name_range: TextRange,
    pub(crate) value: LibraryValue,
}
/// The typed value of a library constant.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryValue {
    Int(i64),
    BigInt(BigInt),
    /// A finite float.
    Float(f64),
    String(String),
    Bool(bool),
}
impl Library {
    /// Parse the portable declaration `source`, whose failures name
    /// `origin`.
    pub fn parse(source: &[u8], origin: &str) -> Result<Self, LibraryError> {
        let parsed = parse_library(source, origin)
            .map_err(|diagnostic| LibraryError(Error::from(&diagnostic)))?;
        let constants = parsed
            .constants
            .into_iter()
            .map(|constant| Constant {
                name: constant.name,
                name_range: constant.name_range,
                value: match constant.value {
                    LiteralValue::Int(value) => LibraryValue::Int(value),
                    LiteralValue::BigInt(digits) => {
                        LibraryValue::BigInt(digits.parse().expect("canonical bigint digits"))
                    }
                    LiteralValue::Float(value) => LibraryValue::Float(value),
                    LiteralValue::String(text) => LibraryValue::String(text),
                    LiteralValue::Bool(value) => LibraryValue::Bool(value),
                },
            })
            .collect();
        Ok(Self {
            namespace: parsed.namespace,
            namespace_range: parsed.namespace_range,
            constants,
            // Valid UTF-8, or the parse would have failed.
            declaration: String::from_utf8_lossy(source).into_owned(),
            origin: origin.into(),
        })
    }
    /// A typed table: its portable declaration, parsed. A namespace that is
    /// not a name fails with `E-SOURCE-LIBRARY`; a constant name that is not
    /// a name, a repeated name or a float that is not finite fails with
    /// `E-LIBRARY-CONSTANT`. A subnormal float is valid, as its literal is
    /// in a reader spec.
    pub fn new<N: Into<String>>(
        namespace: &str,
        constants: impl IntoIterator<Item = (N, LibraryValue)>,
    ) -> Result<Self, LibraryError> {
        let origin = format!("<library {namespace}>");
        let mut declaration = format!("library {namespace}\n");
        let namespace_range = range(8, 8 + namespace.len());
        if !is_name(namespace) {
            return Err(LibraryError(located(
                &declaration,
                &origin,
                ErrorCode::Library,
                "a library namespace must be a name",
                namespace_range,
            )));
        }
        for (name, value) in constants {
            let name = name.into();
            let start = declaration.len() + 4;
            write!(declaration, "let {name} = ").expect("writing to a string cannot fail");
            let literal = declaration.len();
            write_literal(&mut declaration, &value);
            let failure = if !is_name(&name) {
                Some((
                    "a library constant must have a name",
                    range(start, start + name.len()),
                ))
            } else if matches!(value, LibraryValue::Float(value) if !value.is_finite()) {
                Some((
                    "a library float must be finite",
                    range(literal, declaration.len()),
                ))
            } else {
                None
            };
            if let Some((message, at)) = failure {
                return Err(LibraryError(located(
                    &declaration,
                    &origin,
                    ErrorCode::Syntax(DiagnosticCode::LibraryConstant),
                    message,
                    at,
                )));
            }
            declaration.push('\n');
        }
        Self::parse(declaration.as_bytes(), &origin)
    }
    pub fn namespace(&self) -> &str {
        &self.namespace
    }
    /// The bytes of the declaration that name the namespace.
    pub fn namespace_range(&self) -> Range<usize> {
        self.namespace_range.into()
    }
    /// The bytes of the declaration that name the constant `name`.
    pub fn constant_range(&self, name: &str) -> Option<Range<usize>> {
        self.constants
            .iter()
            .find(|constant| constant.name == name)
            .map(|constant| constant.name_range.into())
    }
    /// The value of the constant `name`.
    pub fn get(&self, name: &str) -> Option<&LibraryValue> {
        self.constants
            .iter()
            .find(|constant| constant.name == name)
            .map(|constant| &constant.value)
    }
    /// Each constant's name and value in declaration order.
    pub fn constants(&self) -> impl ExactSizeIterator<Item = (&str, &LibraryValue)> {
        self.constants
            .iter()
            .map(|constant| (constant.name.as_str(), &constant.value))
    }
    /// The portable declaration, which [`Library::parse`] reads back as
    /// this library.
    pub fn declaration(&self) -> &str {
        &self.declaration
    }
    /// The name of the declaration in failures.
    pub fn origin(&self) -> &str {
        &self.origin
    }
    /// The source error `code` at this library's namespace name.
    pub(crate) fn namespace_error(&self, code: ErrorCode, message: &str) -> Error {
        located(
            &self.declaration,
            &self.origin,
            code,
            message,
            self.namespace_range,
        )
    }
}
/// Why [`Library::parse`] or [`Library::new`] rejected a declaration.
///
/// It displays as `origin:line:column: message`. `gecode-iris` converts it
/// into its `Error` and `Failure`, which carry the location and the span, so
/// a caller that declares a library and parses a reader spec can use `?` for
/// both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryError(Error);
impl LibraryError {
    /// The registered code, such as `E-LIBRARY-CONSTANT`.
    pub fn code(&self) -> &'static str {
        self.0.code.as_str()
    }
    /// The message, without the location.
    pub fn message(&self) -> &str {
        &self.0.message
    }
}
impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for LibraryError {}
impl From<LibraryError> for Error {
    fn from(error: LibraryError) -> Self {
        error.0
    }
}
/// The literal of `value`, which a declaration reads back as `value`.
fn write_literal(out: &mut String, value: &LibraryValue) {
    match value {
        LibraryValue::Int(value) => write!(out, "{value}"),
        LibraryValue::BigInt(value) => write!(out, "{value}n"),
        // The shortest round-trip spelling, which Rust writes with a point or
        // an exponent, as a float literal requires.
        LibraryValue::Float(value) => write!(out, "{value:?}"),
        LibraryValue::Bool(value) => write!(out, "{value}"),
        LibraryValue::String(text) => {
            out.push('"');
            for character in text.chars() {
                match character {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    '\0'..='\u{1f}' => {
                        write!(out, "\\u{{{:x}}}", u32::from(character))
                            .expect("writing to a string cannot fail");
                    }
                    _ => out.push(character),
                }
            }
            out.push('"');
            Ok(())
        }
    }
    .expect("writing to a string cannot fail");
}
fn is_name(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}
fn range(start: usize, end: usize) -> TextRange {
    let size = |offset: usize| TextSize::new(u32::try_from(offset).expect("a short declaration"));
    TextRange::new(size(start), size(end))
}
/// An error at `at` in the declaration `source` named `origin`.
fn located(source: &str, origin: &str, code: ErrorCode, message: &str, at: TextRange) -> Error {
    let prefix = &source[..usize::from(at.start())];
    Error {
        code,
        message: message.into(),
        range: at,
        owner: None,
        location: SourceLocation {
            origin: origin.into(),
            line: prefix.bytes().filter(|byte| *byte == b'\n').count() + 1,
            column: Some(prefix.rsplit('\n').next().unwrap_or("").len() + 1),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_table_round_trips_through_its_declaration() {
        let library = Library::new(
            "Host",
            [
                ("small", LibraryValue::Int(i64::MIN)),
                (
                    "big",
                    LibraryValue::BigInt("-18446744073709551615".parse().unwrap()),
                ),
                ("scale", LibraryValue::Float(-0.0)),
                ("tiny", LibraryValue::Float(1e-300)),
                ("label", LibraryValue::String("a\"b\\c\n\u{1}é".into())),
                ("on", LibraryValue::Bool(false)),
            ],
        )
        .unwrap();
        let again = Library::parse(library.declaration().as_bytes(), "copy").unwrap();
        assert_eq!(again.constants, library.constants);
        assert!(
            matches!(again.get("scale"), Some(LibraryValue::Float(zero)) if zero.is_sign_negative())
        );
        assert_eq!(library.origin(), "<library Host>");
    }

    #[test]
    fn a_typed_table_checks_names_and_values() {
        let code = |namespace: &str, name: &str, value| {
            let error = Library::new(namespace, [(name, value)]).unwrap_err();
            (error.code(), Error::from(error).location.line)
        };
        assert_eq!(
            code("A b", "x", LibraryValue::Int(1)),
            ("E-SOURCE-LIBRARY", 1)
        );
        assert_eq!(
            code("A", "x y", LibraryValue::Int(1)),
            ("E-LIBRARY-CONSTANT", 2)
        );
        assert_eq!(
            code("A", "x", LibraryValue::Float(f64::INFINITY)),
            ("E-LIBRARY-CONSTANT", 2)
        );
        let subnormal = f64::MIN_POSITIVE / 2.0;
        let library = Library::new("A", [("x", LibraryValue::Float(subnormal))]).unwrap();
        assert_eq!(library.get("x"), Some(&LibraryValue::Float(subnormal)));
        let repeated = Library::new(
            "A",
            [("x", LibraryValue::Int(1)), ("x", LibraryValue::Int(2))],
        );
        assert_eq!(repeated.unwrap_err().code(), "E-LIBRARY-CONSTANT");
    }
}

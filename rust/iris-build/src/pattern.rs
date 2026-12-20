//! Line patterns, written with `pattern!`.
use crate::error::BuildErrorKind;
use crate::field::{Field, Origin};
use crate::reader::Scalar;
use crate::state::{Opaque, State, Token};
use crate::text::quoted;
use gecode_iris_core::CallSite;

/// A piece of a pattern.
#[derive(Debug, Clone)]
pub enum Part {
    /// Literal text; braces are doubled when printed.
    Text(String),
    /// A capture made with `Scope::capture`.
    Capture(CaptureRef),
    /// A capture that keeps nothing, `{_:T}`.
    Discard(Opaque),
}

/// The capture a field handle stands for in a pattern.
#[derive(Debug, Clone, Copy)]
pub struct CaptureRef(pub(crate) Origin);

/// Anything a pattern can hold: text, a capture handle or a discarded
/// capture.
pub trait PatternPart {
    fn part(self) -> Part;
}

impl PatternPart for &str {
    fn part(self) -> Part {
        Part::Text(self.into())
    }
}

impl PatternPart for String {
    fn part(self) -> Part {
        Part::Text(self)
    }
}

impl<V, D, O> PatternPart for Field<V, D, O> {
    fn part(self) -> Part {
        Part::Capture(CaptureRef(self.origin))
    }
}

impl PatternPart for Part {
    fn part(self) -> Part {
        self
    }
}

/// `{_:T}`: a capture that checks its text and keeps nothing.
pub fn discard_capture<V>(scalar: Scalar<V>) -> Part {
    Part::Discard(Opaque(scalar.tokens))
}

/// A line pattern: literal text and captures. Build one with `pattern!`.
#[derive(Debug, Clone, Default)]
pub struct Pattern {
    pub(crate) parts: Vec<Part>,
}

impl Pattern {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append literal text.
    pub fn text(mut self, text: &str) -> Self {
        self.parts.push(Part::Text(text.into()));
        self
    }

    /// Append a part: text, a capture handle or a discarded capture.
    pub fn part(mut self, part: impl PatternPart) -> Self {
        self.parts.push(part.part());
        self
    }

    /// The pattern as a string literal, binding its captures. Problems
    /// become issues of `state`.
    pub(crate) fn tokens(self, state: &mut State, scope: usize, site: CallSite) -> Vec<Token> {
        let mut tokens = vec![Token::Text("\"".into())];
        let mut previous_capture = false;
        for part in self.parts {
            let capture = !matches!(part, Part::Text(_));
            if capture && previous_capture {
                state.issue(
                    BuildErrorKind::Printable,
                    "a pattern cannot hold two adjacent captures",
                    site,
                );
            }
            previous_capture = capture;
            match part {
                Part::Text(text) => {
                    let literal = quoted(&text);
                    let inner = &literal[1..literal.len() - 1];
                    tokens.push(Token::Text(inner.replace('{', "{{").replace('}', "}}")));
                }
                Part::Capture(CaptureRef(origin)) => match state.bind_capture(origin, site) {
                    Some((name, scalar)) => {
                        tokens.push(Token::Text(format!("{{{name}:")));
                        tokens.push(Token::InString(true));
                        tokens.extend(scalar);
                        tokens.push(Token::InString(false));
                        tokens.push(Token::Text("}".into()));
                    }
                    None => tokens.push(Token::Text("{_:word}".into())),
                },
                Part::Discard(scalar) => {
                    tokens.push(Token::Text("{_:".into()));
                    tokens.push(Token::InString(true));
                    for token in scalar.0 {
                        tokens.push(match token {
                            Token::Expr(ops, level) => {
                                Token::Expr(state.resolve(scope, ops, site), level)
                            }
                            other => other,
                        });
                    }
                    tokens.push(Token::InString(false));
                    tokens.push(Token::Text("}".into()));
                }
            }
        }
        tokens.push(Token::Text("\"".into()));
        tokens
    }
}

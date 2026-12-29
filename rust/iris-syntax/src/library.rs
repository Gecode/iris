//! Portable library declarations: `library NAME` and then `let NAME =
//! LITERAL` lines, as `library_file` in the Specification's grammar
//! recognizes them.
use std::{ops::Range, sync::Arc};

use crate::{
    Diagnostic, DiagnosticCode, DiagnosticPhase, SourceLocation, SyntaxKind as K, TextRange,
    diagnostic::text_range,
    lexer::{self, Token},
};

/// A parsed portable library declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryDeclaration {
    pub namespace: String,
    /// The namespace name after `library`.
    pub namespace_range: TextRange,
    /// The constants in declaration order, with distinct names.
    pub constants: Vec<DeclaredConstant>,
}
/// One `let NAME = LITERAL` of a library declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclaredConstant {
    pub name: String,
    pub name_range: TextRange,
    pub value: LiteralValue,
    /// The literal, including its sign.
    pub value_range: TextRange,
}
/// The value of a library literal, typed by its spelling.
#[derive(Debug, Clone, PartialEq)]
pub enum LiteralValue {
    Int(i64),
    /// An exact integer: an optional minus sign and decimal digits, without
    /// the `n` suffix or leading zeros.
    BigInt(String),
    /// A finite float.
    Float(f64),
    String(String),
    Bool(bool),
}

/// Parse a portable library declaration. A malformed declaration fails with
/// `E-LIBRARY-SYNTAX` at its first forbidden character or invalid string, a
/// NUL before others, then at its first unexpected token, or at the
/// zero-width end for a missing one, which is the end of its line for a break
/// that cannot stand there. In a declaration without such an error, a literal
/// that its type cannot represent, a reserved name, or a second constant of
/// one name, fails with `E-LIBRARY-CONSTANT`. Invalid UTF-8 fails with
/// `E-SPEC-UTF8`, as in a reader spec.
pub fn parse_library(source: &[u8], origin: &str) -> Result<LibraryDeclaration, Diagnostic> {
    let origin: Arc<str> = origin.into();
    let text = match std::str::from_utf8(source) {
        Ok(text) => text,
        Err(error) => {
            let start = error.valid_up_to();
            let end = start + error.error_len().unwrap_or(source.len() - start);
            let prefix = String::from_utf8_lossy(&source[..start]);
            return Err(LibraryParser::located(
                &prefix,
                &origin,
                DiagnosticCode::Utf8,
                "library declaration is not valid UTF-8",
                start..end,
            ));
        }
    };
    let lexed = lexer::lex(text, origin.clone());
    // A forbidden character or an invalid string is no part of a
    // declaration; the first one, a NUL before others, is the failure.
    if let Some(diagnostic) = lexed.diagnostics.into_iter().next() {
        return Err(Diagnostic {
            code: DiagnosticCode::LibrarySyntax,
            phase: DiagnosticPhase::Parsing,
            ..diagnostic
        });
    }
    let tokens = lexed
        .tokens
        .into_iter()
        .filter(|token| !token.is_trivia())
        .collect();
    LibraryParser {
        text,
        origin,
        tokens,
        pos: 0,
        separated: 0,
        constant_error: None,
    }
    .declaration()
}

struct LibraryParser<'a> {
    text: &'a str,
    origin: Arc<str>,
    /// The significant tokens.
    tokens: Vec<Token>,
    pos: usize,
    /// The token before which a line break may stand: the first one, and one
    /// after a separator.
    separated: usize,
    /// The first constant that is reserved, repeated or not representable, which a
    /// syntax error after it precedes.
    constant_error: Option<Diagnostic>,
}
impl LibraryParser<'_> {
    fn declaration(mut self) -> Result<LibraryDeclaration, Diagnostic> {
        self.keyword("library")?;
        let (namespace, namespace_range) = self.name()?;
        self.separator()?;
        let mut constants: Vec<DeclaredConstant> = Vec::new();
        while self.pos < self.tokens.len() {
            self.keyword("let")?;
            let (name, name_range) = self.name()?;
            if lexer::is_reserved_name(&name) {
                self.constant_error(
                    "a library constant cannot have a reserved name",
                    range(name_range),
                );
            } else if constants.iter().any(|constant| constant.name == name) {
                self.constant_error(
                    "the library already declares this constant",
                    range(name_range),
                );
            }
            self.punctuation("=")?;
            let (value, value_range) = self.literal()?;
            constants.push(DeclaredConstant {
                name,
                name_range,
                value,
                value_range,
            });
            if self.pos < self.tokens.len() {
                self.separator()?;
            }
        }
        match self.constant_error {
            Some(error) => Err(error),
            None => Ok(LibraryDeclaration {
                namespace,
                namespace_range,
                constants,
            }),
        }
    }
    fn constant_error(&mut self, message: &str, range: Range<usize>) {
        if self.constant_error.is_none() {
            self.constant_error = Some(self.error(DiagnosticCode::LibraryConstant, message, range));
        }
    }
    fn keyword(&mut self, word: &str) -> Result<(), Diagnostic> {
        match self.token() {
            Some(token) if token.kind == K::Ident && self.spelling(token) == word => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(self.unexpected(&format!("expected '{word}'"))),
        }
    }
    fn punctuation(&mut self, punct: &str) -> Result<(), Diagnostic> {
        match self.token() {
            Some(token) if token.kind == K::Punct && self.spelling(token) == punct => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(self.unexpected(&format!("expected '{punct}'"))),
        }
    }
    fn name(&mut self) -> Result<(String, TextRange), Diagnostic> {
        match self.token() {
            Some(token) if token.kind == K::Ident && lexer::is_name(self.spelling(token)) => {
                let name = self.spelling(token).to_owned();
                let range = text_range(token.range.start, token.range.end);
                self.pos += 1;
                Ok((name, range))
            }
            _ => Err(self.unexpected("expected a name")),
        }
    }
    /// A newline, or a comma with an optional newline after it.
    fn separator(&mut self) -> Result<(), Diagnostic> {
        if self.forbidden_break().is_some() {
            self.separated = self.pos;
            return Ok(());
        }
        if let Some(token) = self.token()
            && token.kind == K::Punct
            && self.spelling(token) == ","
        {
            self.pos += 1;
            self.separated = self.pos;
            return Ok(());
        }
        Err(self.unexpected("expected a new line or a comma"))
    }
    /// A signed number, a string or a boolean, on one line.
    fn literal(&mut self) -> Result<(LiteralValue, TextRange), Diagnostic> {
        let Some(first) = self.token().cloned() else {
            return Err(self.unexpected("expected a literal"));
        };
        let spelling = self.spelling(&first).to_owned();
        let single = text_range(first.range.start, first.range.end);
        match first.kind {
            K::String => {
                self.pos += 1;
                return Ok((
                    LiteralValue::String(lexer::decode_string(&spelling).0),
                    single,
                ));
            }
            K::Ident if spelling == "true" || spelling == "false" => {
                self.pos += 1;
                return Ok((LiteralValue::Bool(spelling == "true"), single));
            }
            _ => {}
        }
        let signed = first.kind == K::Punct && (spelling == "+" || spelling == "-");
        if signed {
            self.pos += 1;
        }
        let number = match self.token() {
            Some(token) if matches!(token.kind, K::Integer | K::BigInteger | K::Float) => {
                token.clone()
            }
            _ => return Err(self.unexpected("expected a literal")),
        };
        let digits = self.spelling(&number);
        let negative = signed && spelling == "-";
        let whole = first.range.start..number.range.end;
        // A subnormal value, or underflow to zero, is representable.
        let value = match number.kind {
            K::Integer => format!("{}{digits}", if negative { "-" } else { "" })
                .parse()
                .ok()
                .map(LiteralValue::Int),
            K::BigInteger => {
                let digits = digits.trim_end_matches('n').trim_start_matches('0');
                Some(LiteralValue::BigInt(match digits {
                    "" => "0".into(),
                    _ if negative => format!("-{digits}"),
                    _ => digits.into(),
                }))
            }
            K::Float => {
                let value: f64 = digits.parse().expect("the lexer accepts float spellings");
                value
                    .is_finite()
                    .then_some(LiteralValue::Float(if negative { -value } else { value }))
            }
            _ => unreachable!("the token is a number"),
        };
        let value = value.unwrap_or_else(|| {
            self.constant_error("the literal is not representable", whole.clone());
            LiteralValue::Int(0)
        });
        self.pos += 1;
        Ok((value, text_range(whole.start, whole.end)))
    }
    /// The current token, unless a line break that cannot stand there
    /// precedes it.
    fn token(&self) -> Option<&Token> {
        if self.forbidden_break().is_some() {
            return None;
        }
        self.tokens.get(self.pos)
    }
    /// The end of the previous token's line, if the line ends before the
    /// current token and no separator allows it.
    fn forbidden_break(&self) -> Option<usize> {
        if self.pos == self.separated {
            return None;
        }
        let previous = self.tokens[self.pos - 1].range.end;
        let next = self
            .tokens
            .get(self.pos)
            .map_or(self.text.len(), |token| token.range.start);
        let passed = &self.text[previous..next];
        let line = &passed[..passed.find('\n')?];
        Some(previous + line.strip_suffix('\r').unwrap_or(line).len())
    }
    fn spelling(&self, token: &Token) -> &str {
        &self.text[token.range.clone()]
    }
    /// A syntax error at the current token, or at the zero-width end of the
    /// file or of a line that cannot end there.
    fn unexpected(&self, message: &str) -> Diagnostic {
        let at = match self.token() {
            Some(token) => token.range.clone(),
            None => {
                let end = self.forbidden_break().unwrap_or(self.text.len());
                end..end
            }
        };
        self.error(DiagnosticCode::LibrarySyntax, message, at)
    }
    fn error(&self, code: DiagnosticCode, message: &str, at: Range<usize>) -> Diagnostic {
        Self::located(&self.text[..at.start], &self.origin, code, message, at)
    }
    fn located(
        prefix: &str,
        origin: &Arc<str>,
        code: DiagnosticCode,
        message: &str,
        at: Range<usize>,
    ) -> Diagnostic {
        Diagnostic {
            code,
            message: message.into(),
            range: text_range(at.start, at.end),
            location: SourceLocation {
                origin: origin.clone(),
                line: prefix.bytes().filter(|&byte| byte == b'\n').count() + 1,
                column: Some(prefix.rsplit('\n').next().unwrap_or("").len() + 1),
            },
            phase: DiagnosticPhase::Parsing,
        }
    }
}
fn range(range: TextRange) -> Range<usize> {
    usize::from(range.start())..usize::from(range.end())
}
#[cfg(test)]
mod tests {
    use super::*;

    fn failure(source: &str) -> (DiagnosticCode, Range<usize>) {
        let error = parse_library(source.as_bytes(), "lib").unwrap_err();
        (error.code, range(error.range))
    }

    #[test]
    fn reads_every_literal_type_and_separator() {
        let library = parse_library(
            b"# limits\nlibrary Limits, let a = -7, let b = 018n\nlet c = -0.0 # note\n\nlet d = \"q\\n\"\nlet e = true,",
            "lib",
        )
        .unwrap();
        assert_eq!(library.namespace, "Limits");
        let values: Vec<_> = library.constants.iter().map(|c| c.value.clone()).collect();
        assert_eq!(
            values,
            [
                LiteralValue::Int(-7),
                LiteralValue::BigInt("18".into()),
                LiteralValue::Float(-0.0),
                LiteralValue::String("q\n".into()),
                LiteralValue::Bool(true),
            ]
        );
        assert!(
            matches!(library.constants[2].value, LiteralValue::Float(zero) if zero.is_sign_negative())
        );
        assert_eq!(range(library.constants[0].value_range), 33..35);
    }

    #[test]
    fn locates_syntax_and_constant_failures() {
        use DiagnosticCode::{LibraryConstant, LibrarySyntax};
        assert_eq!(failure("library A"), (LibrarySyntax, 9..9));
        assert_eq!(failure("library A let x = 1"), (LibrarySyntax, 10..13));
        assert_eq!(failure("library A\nlet x =\n1"), (LibrarySyntax, 17..17));
        assert_eq!(failure("library A\nlet x = -\n1"), (LibrarySyntax, 19..19));
        assert_eq!(
            failure("library # n\r\nA\nlet x = 1"),
            (LibrarySyntax, 11..11)
        );
        assert_eq!(failure("library A\nlet x =\n"), (LibrarySyntax, 17..17));
        assert_eq!(failure("library A\n, let x = 1"), (LibrarySyntax, 10..11));
        assert_eq!(
            failure("library A,\n\nlet line = 1"),
            (LibraryConstant, 16..20)
        );
        // `1e` is the int 1 and then the name e.
        assert_eq!(failure("library A\nlet x = 1e\n"), (LibrarySyntax, 19..20));
        assert_eq!(failure("library A\nlet x = 1.\n"), (LibrarySyntax, 19..20));
        assert_eq!(
            failure("library A\nlet x = -1e999\n"),
            (LibraryConstant, 18..24)
        );
        assert_eq!(
            failure("library A\nlet x = \"a\tb\"\n"),
            (LibrarySyntax, 18..21)
        );
        assert_eq!(
            failure("library A # \u{0}\nlet x = 1"),
            (LibrarySyntax, 12..13)
        );
        assert_eq!(
            failure("library A\nlet x = 1\u{c}"),
            (LibrarySyntax, 19..20)
        );
        assert_eq!(
            failure("library A\nlet x = -9223372036854775809\n"),
            (LibraryConstant, 18..38)
        );
        assert_eq!(
            failure("library A\nlet x = 1,, let y = 2"),
            (LibrarySyntax, 20..21)
        );
        assert_eq!(
            failure("library A\nlet x = 1\nlet x = 2"),
            (LibraryConstant, 24..25)
        );
        assert_eq!(failure("library A\n\u{0}"), (LibrarySyntax, 10..11));
        assert_eq!(
            parse_library(b"library A\n\xff", "lib").unwrap_err().code,
            DiagnosticCode::Utf8
        );
        // The first bad constant is reported, but a later syntax error wins.
        assert_eq!(
            failure("library A\nlet x = 1e999\nlet x = 1"),
            (LibraryConstant, 18..23)
        );
        assert_eq!(
            failure("library A\nlet x = 1e999\nlet y = 1 + 1"),
            (LibrarySyntax, 34..35)
        );
        assert_eq!(
            failure("library A # \u{b}\nlet x = 1"),
            (LibrarySyntax, 12..13)
        );
        // Subnormal values and underflow to signed zero are representable.
        let tiny = parse_library(b"library A\nlet x = 5e-324\nlet y = -1e-400", "lib").unwrap();
        assert_eq!(tiny.constants[0].value, LiteralValue::Float(5e-324));
        assert!(
            matches!(tiny.constants[1].value, LiteralValue::Float(zero) if zero == 0.0 && zero.is_sign_negative())
        );
        let minimum = parse_library(b"library A\nlet x = -9223372036854775808", "lib").unwrap();
        assert_eq!(minimum.constants[0].value, LiteralValue::Int(i64::MIN));
    }
}

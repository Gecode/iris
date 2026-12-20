//! Lossless syntax analysis and whitespace-only formatting for Iris 1.0.
//!
//! Syntax acceptance does not include name resolution or type checking.
//!
//! This is an implementation crate of the Iris tools, published for them;
//! callers use `gecode-iris`. The items that `gecode-iris` re-exports or
//! names in its signatures, such as `LanguageVersion`, `DiagnosticCode` and
//! `TextRange`, are stable through it. The rest is internal and can change
//! in any release.
mod checks;
mod diagnostic;
mod excerpt;
mod format;
mod lexer;
mod library;
mod parser;
mod suggestion;
mod syntax;
mod tree;

use std::{fmt, str::FromStr, sync::Arc};

pub use checks::{ParseCheck, ParseCheckKind};
pub use diagnostic::{Diagnostic, DiagnosticCode, DiagnosticPhase, SourceLocation};
pub use excerpt::{Excerpt, SHOWN_BYTES, shown_len, shown_text};
pub use format::{FormatEdit, FormatError, FormatOptions, RangeFormat, format, format_range};
pub use library::{DeclaredConstant, LibraryDeclaration, LiteralValue, parse_library};
pub use rowan::{TextRange, TextSize, WalkEvent};
pub use suggestion::{SUGGESTION_CANDIDATES, closest_name};
pub use syntax::{IrisLanguage, SyntaxKind};
pub use tree::{
    Ancestors, Children, ChildrenWithTokens, Descendants, DescendantsWithTokens, Preorder,
    PreorderWithTokens, SyntaxElement, SyntaxNode, SyntaxText, SyntaxToken, SyntaxTree,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageVersion {
    V1_0,
}

impl LanguageVersion {
    /// The one language version this package reads.
    pub const SUPPORTED: Self = Self::V1_0;

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V1_0 => "1.0",
        }
    }
}

/// A request for a language version this package does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedLanguageVersion(pub String);

impl fmt::Display for UnsupportedLanguageVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unsupported language version {}; supported: {}",
            self.0,
            LanguageVersion::SUPPORTED.as_str()
        )
    }
}
impl std::error::Error for UnsupportedLanguageVersion {}

impl FromStr for LanguageVersion {
    type Err = UnsupportedLanguageVersion;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == Self::SUPPORTED.as_str() {
            Ok(Self::SUPPORTED)
        } else {
            Err(UnsupportedLanguageVersion(value.into()))
        }
    }
}

/// A parsed reader spec: its concrete syntax tree, diagnostics and checks.
#[derive(Debug, Clone)]
pub struct Parse {
    tree: SyntaxTree,
    diagnostics: Vec<Diagnostic>,
    checks: Vec<ParseCheck>,
    version: LanguageVersion,
    origin: Arc<str>,
}

impl Parse {
    pub fn syntax(&self) -> SyntaxNode {
        self.tree.root()
    }
    pub fn tree(&self) -> &SyntaxTree {
        &self.tree
    }
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
    pub fn checks(&self) -> &[ParseCheck] {
        &self.checks
    }
    pub fn version(&self) -> LanguageVersion {
        self.version
    }
    /// The last declared format name, decoded from the reader spec.
    pub fn format_name(&self) -> Option<String> {
        use SyntaxKind as K;
        self.syntax()
            .children()
            .filter(|n| n.kind() == K::Format)
            .filter_map(|node| {
                let tokens: Vec<_> = node
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| !matches!(t.kind(), K::Whitespace | K::Comment))
                    .skip(1)
                    .collect();
                let first = tokens.first()?;
                if first.kind() == K::String {
                    Some(DecodedString::new(first.text()).text)
                } else {
                    Some(tokens.iter().map(|t| t.text()).collect())
                }
            })
            .last()
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }
}

/// Failures that prevent construction of a CST. SourceTooLarge is a host
/// resource limit imposed by rowan's u32 lengths, not a language diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    InvalidUtf8(Diagnostic),
    SourceTooLarge { len: usize },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8(diagnostic) => diagnostic.fmt(f),
            Self::SourceTooLarge { len } => {
                write!(f, "source has {len} bytes, exceeding rowan's u32 capacity")
            }
        }
    }
}
impl std::error::Error for ParseError {}

/// Validate bytes, lex the complete source, then parse statements and patterns.
///
/// Every valid UTF-8 source of at most u32::MAX bytes yields a CST whose text
/// equals the source, even when syntax diagnostics are present. Longer sources
/// return a host resource failure before UTF-8 validation. Invalid UTF-8 yields
/// one source diagnostic and no tree; bytes are never replaced or normalized.
pub fn parse(source: &[u8], origin: &str, version: LanguageVersion) -> Result<Parse, ParseError> {
    check_source_len(source.len())?;
    let origin: Arc<str> = origin.into();
    let source = std::str::from_utf8(source).map_err(|error| {
        let offset = error.valid_up_to();
        let prefix = &source[..offset];
        let line = prefix.iter().filter(|&&byte| byte == b'\n').count() + 1;
        let column = prefix
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(offset + 1, |lf| offset - lf);
        ParseError::InvalidUtf8(Diagnostic {
            code: DiagnosticCode::Utf8,
            message: "reader spec is not valid UTF-8".into(),
            range: diagnostic::text_range(
                offset,
                offset + error.error_len().unwrap_or(source.len() - offset),
            ),
            location: SourceLocation {
                origin: origin.clone(),
                line,
                column: Some(column),
            },
            phase: DiagnosticPhase::Source,
        })
    })?;
    let lexed = lexer::lex(source, origin.clone());
    let (tree, diagnostics, checks) = parser::parse(source, origin.clone(), lexed);
    Ok(Parse {
        tree: SyntaxTree::new(tree.root, tree.depth),
        diagnostics,
        checks,
        version,
        origin,
    })
}

fn check_source_len(len: usize) -> Result<(), ParseError> {
    if u32::try_from(len).is_err() {
        Err(ParseError::SourceTooLarge { len })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_string_inside_a_pattern_decodes_both_escapes() {
        // `\"a\\nb\"`, as a capture spells the word `a\nb` in a pattern.
        let decoded = super::DecodedString::new(r#"\"a\\nb\""#);
        assert_eq!(decoded.text, "a\nb");
        // Each boundary is an offset in the spelling: after `\"`, after `a`,
        // after `\\n` and after `b`.
        assert_eq!(decoded.raw_boundaries, vec![2, 3, 6, 7]);
        let plain = super::DecodedString::new(r#""a\nb""#);
        assert_eq!(plain.text, "a\nb");
        assert_eq!(plain.raw_boundaries, vec![1, 2, 4, 5]);
    }

    #[test]
    fn source_size_is_a_host_limit() {
        assert!(super::check_source_len(u32::MAX as usize).is_ok());
        if let Some(len) = (u32::MAX as usize).checked_add(1) {
            assert_eq!(
                super::check_source_len(len),
                Err(super::ParseError::SourceTooLarge { len })
            );
        }
    }
}

/// A valid source string decoded once, with raw byte boundaries for tooling.
#[derive(Debug, Clone)]
pub struct DecodedString {
    pub text: String,
    pub raw_boundaries: Vec<usize>,
}
impl DecodedString {
    /// `text` must be a complete, lexically valid quoted Iris string token,
    /// or one written inside a pattern string, such as a vocabulary word of
    /// a capture, whose quotes and escapes are themselves escaped there.
    pub fn new(text: &str) -> Self {
        if text.starts_with('"') {
            let (text, raw_boundaries) = lexer::decode_string(text);
            return Self {
                text,
                raw_boundaries,
            };
        }
        // Undo the pattern string's escapes, then decode the string they
        // spell. The boundaries compose, and the wrapping quote shifts the
        // outer ones by one.
        let (spelling, outer) = lexer::decode_string(&format!("\"{text}\""));
        let (text, inner) = lexer::decode_string(&spelling);
        let raw_boundaries = inner.iter().map(|&at| outer[at] - 1).collect();
        Self {
            text,
            raw_boundaries,
        }
    }
}

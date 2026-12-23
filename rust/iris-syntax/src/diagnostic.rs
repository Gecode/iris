use std::{fmt, sync::Arc};

use rowan::{TextRange, TextSize};

/// Codes owned by source validation and syntax analysis (Specification §11.4).
///
/// Codes are open to additions (ADR 0020), so a match outside this crate
/// needs a wildcard arm. Compare [`as_str`](Self::as_str), the registered
/// code or, for a [`Nesting`](Self::Nesting) stop, `resource-stop`, to tell
/// codes apart:
///
/// ```compile_fail
/// use gecode_iris_syntax::DiagnosticCode;
/// fn exhaustive(code: DiagnosticCode) -> u8 {
///     match code {
///         DiagnosticCode::Utf8 | DiagnosticCode::String | DiagnosticCode::Number
///         | DiagnosticCode::Character | DiagnosticCode::Pattern | DiagnosticCode::Syntax
///         | DiagnosticCode::Placement | DiagnosticCode::Name | DiagnosticCode::Nesting
///         | DiagnosticCode::Function | DiagnosticCode::Constant
///         | DiagnosticCode::LibrarySyntax | DiagnosticCode::LibraryConstant => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DiagnosticCode {
    Utf8,
    String,
    Number,
    Character,
    Pattern,
    Syntax,
    Placement,
    Name,
    /// No language error: the spec nests deeper than this implementation
    /// follows, a resource stop. It has no registered code, and
    /// [`as_str`](Self::as_str) names it `resource-stop`.
    Nesting,
    Function,
    Constant,
    /// A portable library declaration that is not `library NAME` followed
    /// by literal constant declarations.
    LibrarySyntax,
    /// A library constant whose name repeats or whose literal is not
    /// representable.
    LibraryConstant,
}

impl DiagnosticCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Utf8 => "E-SPEC-UTF8",
            Self::String => "E-SOURCE-STRING",
            Self::Number => "E-SOURCE-NUMBER",
            Self::Character => "E-SOURCE-CHARACTER",
            Self::Pattern => "E-SOURCE-PATTERN",
            Self::Syntax => "E-SOURCE-SYNTAX",
            Self::Placement => "E-SOURCE-CONTEXT",
            Self::Name => "E-SOURCE-NAME",
            Self::Nesting => "resource-stop",
            Self::Function => "E-SOURCE-NAME",
            Self::Constant => "E-SOURCE-LIBRARY",
            Self::LibrarySyntax => "E-LIBRARY-SYNTAX",
            Self::LibraryConstant => "E-LIBRARY-CONSTANT",
        }
    }
}

impl fmt::Display for DiagnosticCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticPhase {
    Source,
    Lexing,
    Parsing,
}

/// Reported coordinates differ from raw spans: ordinary errors have no column,
/// and capture types can report a virtual line introduced by a decoded escape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLocation {
    pub origin: Arc<str>,
    pub line: usize,
    pub column: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub message: String,
    pub range: TextRange,
    pub location: SourceLocation,
    pub phase: DiagnosticPhase,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:", self.location.origin, self.location.line)?;
        if let Some(column) = self.location.column {
            write!(f, "{column}:")?;
        }
        write!(f, " {}: {}", self.code, self.message)
    }
}

pub(crate) fn text_range(start: usize, end: usize) -> TextRange {
    // The public entry point checks the complete source length before parsing.
    TextRange::new(
        TextSize::new(u32::try_from(start).expect("validated source size")),
        TextSize::new(u32::try_from(end).expect("validated source size")),
    )
}

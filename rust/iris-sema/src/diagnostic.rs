use gecode_iris_syntax::{Diagnostic, DiagnosticCode, SourceLocation, TextRange, TextSize};
use std::fmt;

/// The code of a reader-spec or library failure.
///
/// Codes are open to additions (ADR 0020), so a match outside this crate
/// needs a wildcard arm. Compare [`as_str`](Self::as_str), the registered
/// code, to tell codes apart:
///
/// ```compile_fail
/// use gecode_iris_sema::ErrorCode;
/// fn exhaustive(code: ErrorCode) -> u8 {
///     match code {
///         ErrorCode::Syntax(_) | ErrorCode::NameConflict | ErrorCode::Name
///         | ErrorCode::Context | ErrorCode::Type | ErrorCode::Library => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorCode {
    Syntax(DiagnosticCode),
    NameConflict,
    Name,
    Context,
    Type,
    /// A library namespace or member that is missing, repeated or
    /// reserved.
    Library,
}
impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Syntax(code) => code.as_str(),
            Self::NameConflict => "E-SOURCE-DUPLICATE",
            Self::Name => "E-SOURCE-NAME",
            Self::Context => "E-SOURCE-CONTEXT",
            Self::Type => "E-SOURCE-TYPE",
            Self::Library => "E-SOURCE-LIBRARY",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub code: ErrorCode,
    pub message: String,
    pub location: SourceLocation,
    pub range: TextRange,
    /// Where the statement this error belongs to starts, when that is known.
    /// `range` can lie past it.
    pub owner: Option<TextSize>,
}
impl From<&Diagnostic> for Error {
    fn from(diagnostic: &Diagnostic) -> Self {
        Self {
            code: ErrorCode::Syntax(diagnostic.code),
            message: diagnostic.message.clone(),
            location: diagnostic.location.clone(),
            range: diagnostic.range,
            owner: None,
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:", self.location.origin, self.location.line)?;
        if let Some(column) = self.location.column {
            write!(f, "{column}:")?;
        }
        write!(f, " {}", self.message)
    }
}
impl std::error::Error for Error {}

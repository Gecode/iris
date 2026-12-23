//! The `iris` command line as a library, and the shared byte-oriented
//! parse/check boundary for the user CLI and test driver.
//!
//! This is an implementation crate of the Iris tools, published for them.
//! Its Rust items are outside the API contract of `gecode-iris`, which
//! callers use, and can change in any release. The `iris` command's names,
//! options, exit statuses and machine output are a contract of their own.
mod command;
pub mod protocol;
pub use command::run;
use gecode_iris_sema::Analysis;
pub use gecode_iris_sema::render_error;
use gecode_iris_syntax::{DiagnosticCode, LanguageVersion, Parse, ParseError};

#[derive(Debug)]
pub struct CheckedSpec {
    pub parsed: Parse,
    pub analysis: Analysis,
}
#[derive(Debug)]
pub enum CheckFailure {
    Language(gecode_iris_sema::Error),
    Host(ParseError),
    /// The spec nests deeper than this implementation follows: a resource
    /// stop, which `error` locates, and no language error.
    Stop(gecode_iris_sema::Error),
}
impl std::fmt::Display for CheckFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Language(error) => error.fmt(f),
            Self::Host(error) => error.fmt(f),
            Self::Stop(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for CheckFailure {}
pub fn check_spec(bytes: &[u8], origin: &str) -> Result<CheckedSpec, CheckFailure> {
    check_spec_with_libraries(bytes, origin, &[])
}

/// Check a reader spec whose qualified names may use the host `libraries`.
pub fn check_spec_with_libraries(
    bytes: &[u8],
    origin: &str,
    libraries: &[gecode_iris_sema::Library],
) -> Result<CheckedSpec, CheckFailure> {
    let parsed = gecode_iris_syntax::parse(bytes, origin, LanguageVersion::SUPPORTED).map_err(
        |e| match e {
            ParseError::InvalidUtf8(d) => CheckFailure::Language(gecode_iris_sema::Error::from(&d)),
            other => CheckFailure::Host(other),
        },
    )?;
    let analysis = gecode_iris_sema::analyze_with_libraries(&parsed, libraries);
    if let Some(error) = analysis.first_error() {
        return Err(
            if error.code == gecode_iris_sema::ErrorCode::Syntax(DiagnosticCode::Nesting) {
                CheckFailure::Stop(error.clone())
            } else {
                CheckFailure::Language(error.clone())
            },
        );
    }
    Ok(CheckedSpec { parsed, analysis })
}

pub fn format_name(parsed: &Parse) -> Option<String> {
    parsed.format_name()
}

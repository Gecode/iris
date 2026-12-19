//! What `build()` reports.
use gecode_iris_core::{CallSite, CallSites, Error, Failure};
use std::fmt;

/// Which check failed. The language's own errors are
/// [`BuildErrorKind::Language`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildErrorKind {
    /// A statement went to a block that was not the innermost open one, or a
    /// reader was left without its final part.
    Scope,
    /// A handle came from another builder, or from a text spec.
    Provenance,
    /// A name, string, number or pattern has no spelling in Iris text.
    Printable,
    /// A handle cannot be named where it is used: it is out of reach, its
    /// first name is shadowed, or a capture is unbound or bound twice.
    Reference,
    /// A handle typed as required whose field the success schema leaves
    /// optional.
    Presence,
    /// A handle whose value type or depth differs from its field in the
    /// success schema, such as a computed array given the depth of its
    /// block.
    Handle,
    /// The emitted text failed in `Spec::parse`.
    Language,
}

/// A builder check that failed, kept until `build()`.
#[derive(Debug, Clone)]
pub(crate) struct Issue {
    pub kind: BuildErrorKind,
    pub message: String,
    pub site: CallSite,
    /// Another call site the message names, such as a shadowing definition.
    pub other: Option<CallSite>,
}

impl Issue {
    pub fn new(kind: BuildErrorKind, message: impl Into<String>, site: CallSite) -> Self {
        Self {
            kind,
            message: message.into(),
            site,
            other: None,
        }
    }
}

/// The first failure of a builder, or of parsing the text it emitted.
#[derive(Debug)]
pub struct BuildError {
    kind: BuildErrorKind,
    message: String,
    failure: Option<Failure>,
    text: Option<String>,
    call_site: Option<CallSite>,
    other_site: Option<CallSite>,
}

impl BuildError {
    pub fn kind(&self) -> BuildErrorKind {
        self.kind
    }

    /// The language failure, when the emitted text was rejected.
    pub fn failure(&self) -> Option<&Failure> {
        self.failure.as_ref()
    }

    /// The language error, when the emitted text was rejected.
    pub fn error(&self) -> Option<&Error> {
        match self.failure()? {
            Failure::Language(error) => Some(error),
            _ => None,
        }
    }

    /// The emitted text, when it was rejected.
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The host code of the statement that failed. A statement records the
    /// line that called it, so a helper needs `#[track_caller]` to pass on its
    /// own caller.
    pub fn call_site(&self) -> Option<CallSite> {
        self.call_site
    }

    /// A second call site the error names: the definition that shadows a
    /// handle's name.
    pub fn other_call_site(&self) -> Option<CallSite> {
        self.other_site
    }

    /// The line of emitted text that the language error points at, and its
    /// number.
    pub fn emitted_line(&self) -> Option<(usize, &str)> {
        let text = self.text.as_deref()?;
        let offset = usize::from(self.error()?.spec_span()?.start()).min(text.len());
        let start = text[..offset].rfind('\n').map_or(0, |newline| newline + 1);
        let number = text[..start].matches('\n').count() + 1;
        Some((number, text[start..].lines().next().unwrap_or_default()))
    }

    pub(crate) fn from_failure(failure: Failure, text: String, sites: &CallSites) -> Self {
        let message = failure.to_string();
        let failure = sites.locate(failure);
        let call_site = match &failure {
            Failure::Language(error) => error.call_site(),
            _ => None,
        };
        Self {
            kind: BuildErrorKind::Language,
            message,
            failure: Some(failure),
            text: Some(text),
            call_site,
            other_site: None,
        }
    }

    pub(crate) fn with_text(mut self, text: String) -> Self {
        self.text = Some(text);
        self
    }
}

impl From<Issue> for BuildError {
    fn from(issue: Issue) -> Self {
        Self {
            kind: issue.kind,
            message: issue.message,
            failure: None,
            text: None,
            call_site: Some(issue.site),
            other_site: issue.other,
        }
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(error) = self.error() {
            write!(f, "{}: ", error.code.as_str())?;
        }
        f.write_str(&self.message)?;
        if let Some((number, line)) = self.emitted_line() {
            write!(f, "\n{number:>6} | {}", escape_controls(line))?;
        }
        if let Some(site) = self.call_site {
            write!(f, "\ncall site: {}", escape_controls(&site.to_string()))?;
        }
        if let Some(site) = self.other_site {
            write!(
                f,
                "\nother call site: {}",
                escape_controls(&site.to_string())
            )?;
        }
        Ok(())
    }
}

/// Emitted strings can hold control characters raw, and so can a file name.
/// A terminal must not act on them.
fn escape_controls(line: &str) -> String {
    let mut escaped = String::with_capacity(line.len());
    for character in line.chars() {
        if character.is_control() {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

impl std::error::Error for BuildError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.failure().map(|failure| failure as _)
    }
}

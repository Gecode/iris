use crate::call_site::CallSite;
use gecode_iris_syntax::{Excerpt, TextRange, TextSize, shown_text};
use serde::Serialize;
use std::fmt::{self, Write as _};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Spec(gecode_iris_sema::ErrorCode),
    Registered(&'static str),
    ParamUnknown,
}
impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Spec(code) => code.as_str(),
            Self::Registered(code) => code,
            Self::ParamUnknown => "E-CALL-PARAMETER",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(untagged)]
pub enum PathElement {
    Field(String),
    Index(usize),
}
#[derive(Debug, Clone, Serialize)]
pub struct Location {
    pub origin: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
}
#[derive(Debug, Clone)]
pub struct InputSpan {
    pub bytes: Range<usize>,
}
/// A value that encloses the witness of a failed check, such as the
/// element an enclosing binder held: its result path and its input.
#[derive(Debug, Clone)]
pub struct ContextWitness {
    pub path: Vec<PathElement>,
    pub input_span: Option<InputSpan>,
    pub input_location: Option<Location>,
}
#[derive(Debug, Clone)]
pub struct Error {
    pub code: ErrorCode,
    pub(crate) details: Box<Details>,
}
#[derive(Debug, Clone)]
pub(crate) struct Details {
    pub path: Option<Vec<PathElement>>,
    pub message: String,
    pub earlier_rejection: Option<String>,
    pub input_location: Option<Location>,
    pub spec_location: Option<Location>,
    pub context: Option<String>,
    /// The values around a failed check's witness, outermost first.
    pub witnesses: Vec<ContextWitness>,
    pub input_span: Option<InputSpan>,
    pub spec_span: Option<TextRange>,
    /// The reader-spec text a read-time error is about, when narrower than the
    /// statement in `spec_span`.
    pub spec_focus: Option<TextRange>,
    /// Where the statement this error belongs to starts, when `spec_span` does
    /// not show it: the span can lie past that statement.
    pub owner: Option<TextSize>,
    pub excerpt: Option<Excerpt>,
    pub call_site: Option<CallSite>,
    /// The zero-based index of the instance being read.
    pub instance: Option<u64>,
}
impl Error {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            details: Box::new(Details {
                path: None,
                message: message.into(),
                earlier_rejection: None,
                input_location: None,
                spec_location: None,
                context: None,
                witnesses: Vec::new(),
                input_span: None,
                spec_span: None,
                spec_focus: None,
                owner: None,
                excerpt: None,
                call_site: None,
                instance: None,
            }),
        }
    }
    /// A caller error with no spans, path or instance, such as a selector
    /// of the wrong type or a selection without one match.
    pub(crate) fn caller(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Registered(code), message)
    }
    pub fn from_spec(error: &gecode_iris_sema::Error) -> Self {
        let mut result = Self::new(ErrorCode::Spec(error.code), error.message.clone());
        result.details.spec_location = Some(Location {
            origin: Some(error.location.origin.to_string()),
            line: Some(error.location.line),
            column: error.location.column,
        });
        result.details.spec_span = Some(error.range);
        result.details.owner = error.owner;
        result
    }
    pub(crate) fn unknown_param(name: &str, origin: &str) -> Self {
        let mut result = Self::new(
            ErrorCode::ParamUnknown,
            format!("the spec has no parameter '{}'", shown_text(name)),
        );
        result.details.spec_location = Some(Location {
            origin: Some(origin.into()),
            line: None,
            column: None,
        });
        result
    }
    pub fn message(&self) -> &str {
        &self.details.message
    }
    pub fn input_location(&self) -> Option<&Location> {
        self.details.input_location.as_ref()
    }
    pub fn spec_location(&self) -> Option<&Location> {
        self.details.spec_location.as_ref()
    }
    pub fn input_span(&self) -> Option<&InputSpan> {
        self.details.input_span.as_ref()
    }
    /// The input line at the input location as the diagnostic shows it (see
    /// [`Excerpt`]).
    pub fn excerpt(&self) -> Option<&str> {
        self.details
            .excerpt
            .as_ref()
            .map(|excerpt| excerpt.text.as_str())
    }
    /// The cells before the caret under the [`excerpt`](Self::excerpt) (see
    /// [`Excerpt`]).
    pub fn caret(&self) -> Option<usize> {
        self.details.excerpt.as_ref().map(|excerpt| excerpt.caret)
    }
    pub fn context(&self) -> Option<&str> {
        self.details.context.as_deref()
    }
    /// The values around the witness of a failed check, outermost first:
    /// the elements of the enclosing expression binders.
    pub fn context_witnesses(&self) -> &[ContextWitness] {
        &self.details.witnesses
    }
    /// The zero-based index of the instance whose reading failed, or
    /// `None` outside `instances`.
    pub fn instance(&self) -> Option<u64> {
        self.details.instance
    }
    /// The fields and array indices locating this failure in the result.
    pub fn path(&self) -> Option<&[PathElement]> {
        self.details.path.as_deref()
    }
    pub fn spec_span(&self) -> Option<TextRange> {
        self.details.spec_span
    }
    /// The reader-spec text a read-time error is about, when that is narrower
    /// than its statement: the operator whose operands have the wrong type,
    /// for example.
    pub fn spec_focus(&self) -> Option<TextRange> {
        self.details.spec_focus
    }
    /// The error as its [`Display`](fmt::Display) form writes it, with an
    /// excerpt of the reader spec under its reader-spec location, as `iris
    /// check` shows a spec error. `spec` is the source the spec was parsed
    /// from. The caret goes under the start of [`spec_focus`](Self::spec_focus),
    /// or else of [`spec_span`](Self::spec_span); an error with neither shows
    /// no spec excerpt.
    pub fn with_spec<'a>(&'a self, spec: &'a [u8]) -> impl fmt::Display + 'a {
        Rendered {
            error: self,
            spec: Some(spec),
        }
    }
    /// Where the statement this error belongs to starts in the spec text, when
    /// `spec_span` does not show it: a failure at the end of a block, or one
    /// noticed while reading a later statement, points past its statement.
    ///
    /// A host that maps statements to call sites itself, as a language binding
    /// does, looks up `owner()`, or else the start of `spec_span()`, which is
    /// the rule [`CallSites::locate`](crate::CallSites::locate) follows.
    pub fn owner(&self) -> Option<TextSize> {
        self.details.owner
    }
    /// The host code that wrote the statement, for a spec from a builder.
    pub fn call_site(&self) -> Option<CallSite> {
        self.details.call_site
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Rendered {
            error: self,
            spec: None,
        }
        .fmt(f)
    }
}
/// An error as text for people, with an excerpt of `spec` when it is given.
struct Rendered<'a> {
    error: &'a Error,
    spec: Option<&'a [u8]>,
}
impl fmt::Display for Rendered<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let details = &self.error.details;
        let location = details
            .input_location
            .as_ref()
            .or(details.spec_location.as_ref());
        if let Some(location) = location {
            if let Some(origin) = &location.origin {
                write!(f, "{}:", SafeText(origin))?;
            }
            if let Some(line) = location.line {
                write!(f, "{line}:")?;
            }
            if let Some(column) = location.column {
                write!(f, "{column}:")?;
            }
            write!(f, " ")?;
        }
        write!(f, "{}", SafeText(&details.message))?;
        if details.input_location.is_none() {
            self.write_spec_excerpt(f)?;
        }
        if let (Some(location), Some(excerpt)) = (&details.input_location, &details.excerpt) {
            write!(
                f,
                "\n{:>6} | {}\n       | {:caret$}^",
                location.line.unwrap_or(1),
                excerpt.text,
                "",
                caret = excerpt.caret
            )?;
        }
        if let Some(context) = &details.context {
            write!(f, "\nwhile reading: {}", SafeText(context))?;
        }
        if details.input_location.is_some()
            && let Some(location) = &details.spec_location
        {
            write!(
                f,
                "\nspec: {}",
                SafeText(location.origin.as_deref().unwrap_or(""))
            )?;
            if let Some(line) = location.line {
                write!(f, ":{line}")?;
            }
            self.write_spec_excerpt(f)?;
        }
        if let Some(site) = details.call_site {
            write!(f, "\ncall site: {}", SafeText(&site.to_string()))?;
        }
        if let Some(summary) = &details.earlier_rejection {
            write!(
                f,
                "\n  after an earlier error in the instance: {}",
                SafeText(summary)
            )?;
        }
        Ok(())
    }
}
impl Rendered<'_> {
    /// Writes the excerpt of the spec at the text the error is about, on new
    /// lines, if the spec is given and the error has such text.
    fn write_spec_excerpt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let details = &self.error.details;
        let (Some(spec), Some(range)) = (self.spec, details.spec_focus.or(details.spec_span))
        else {
            return Ok(());
        };
        let excerpt = gecode_iris_sema::render_excerpt(spec, usize::from(range.start()));
        write!(f, "\n{excerpt}")
    }
}
impl std::error::Error for Error {}
/// Text with its control characters escaped, written without a copy.
struct SafeText<'a>(&'a str);
impl fmt::Display for SafeText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for character in self.0.chars() {
            if character.is_control() {
                write!(f, "{}", character.escape_default())?;
            } else {
                f.write_char(character)?;
            }
        }
        Ok(())
    }
}

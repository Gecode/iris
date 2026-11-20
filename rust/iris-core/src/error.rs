use crate::call_site::CallSite;
use crate::input::{Input, Position};
use gecode_iris_syntax::{Excerpt, TextRange, TextSize, shown_text};
use serde::Serialize;
use std::fmt::{self, Write as _};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Spec(gecode_iris_sema::ErrorCode),
    ParamUnknown,
    ParamMissing,
    ParamType,
    InstanceEmpty,
    InstanceNotFound,
    InstanceNumber,
    InstanceSelection,
    Utf8,
    ExpectedValue,
    RangeBounds,
    TypeUndefined,
    NameUndefined,
    CheckFailed,
    CheckRecords,
    FieldUndefined,
    IntegerType,
    ComparisonType,
    DivisionZero,
    Exponent,
    IntegerOverflow,
    FunctionType,
    FunctionEmpty,
    TrailingInput,
    Count,
    SizeLimit,
    Budget,
    Layout,
    ListTerminator,
    OffsetType,
    Symbol,
    ExpectedToken,
    IndexScalar,
    IndexType,
    IndexRange,
    ValueTypeMix,
    RepeatTerminator,
    NoProgress,
    RepeatMissing,
    RepeatDepth,
    IndexContext,
    IndexMismatch,
    LineMatch,
    FindMatch,
    SkipEof,
    PatternReference,
    SectionsRepeated,
    SectionsUnexpected,
}
impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Spec(code) => code.as_str(),
            Self::CheckFailed => "E-CHECK-FAILED",
            Self::CheckRecords => "E-CHECK-RECORDS",
            Self::FieldUndefined => "E-FIELD-UNDEFINED",
            Self::LineMatch => "E-LINE-MATCH",
            Self::FindMatch => "E-FIND-MATCH",
            Self::SkipEof => "E-SKIP-EOF",
            Self::PatternReference => "E-PATTERN-REFERENCE",
            Self::SectionsRepeated => "E-SECTIONS-REPEATED",
            Self::SectionsUnexpected => "E-SECTIONS-UNEXPECTED",
            Self::ParamMissing => "E-PARAM-MISSING",
            Self::ParamType => "E-PARAM-TYPE",
            Self::InstanceEmpty => "E-INSTANCE-EMPTY",
            Self::InstanceNotFound => "E-INSTANCE-NOT-FOUND",
            Self::InstanceNumber => "E-INSTANCE-NUMBER",
            Self::InstanceSelection => "E-INSTANCE-SELECTION",
            Self::ParamUnknown => "E-PARAM-UNKNOWN",
            Self::Utf8 => "E-UTF8",
            Self::ExpectedValue => "E-EXPECTED-VALUE",
            Self::RangeBounds => "E-RANGE-BOUNDS",
            Self::TypeUndefined => "E-TYPE-UNDEFINED",
            Self::NameUndefined => "E-NAME-UNDEFINED",
            Self::IntegerType => "E-INTEGER-TYPE",
            Self::ComparisonType => "E-COMPARISON-TYPE",
            Self::DivisionZero => "E-DIVISION-ZERO",
            Self::Exponent => "E-EXPONENT",
            Self::IntegerOverflow => "E-INTEGER-OVERFLOW",
            Self::FunctionType => "E-FUNCTION-TYPE",
            Self::FunctionEmpty => "E-FUNCTION-EMPTY",
            Self::Count => "E-COUNT",
            Self::SizeLimit => "E-SIZE-LIMIT",
            Self::Budget => "E-BUDGET",
            Self::Layout => "E-LAYOUT",
            Self::ListTerminator => "E-LIST-TERMINATOR",
            Self::OffsetType => "E-OFFSET-TYPE",
            Self::Symbol => "E-SYMBOL",
            Self::ExpectedToken => "E-EXPECTED-TOKEN",
            Self::IndexScalar => "E-INDEX-SCALAR",
            Self::IndexType => "E-INDEX-TYPE",
            Self::IndexRange => "E-INDEX-RANGE",
            Self::RepeatTerminator => "E-REPEAT-TERMINATOR",
            Self::NoProgress => "E-NO-PROGRESS",
            Self::RepeatMissing => "E-REPEAT-MISSING",
            Self::RepeatDepth => "E-REPEAT-DEPTH",
            Self::IndexContext => "E-INDEX-CONTEXT",
            Self::IndexMismatch => "E-INDEX-MISMATCH",
            Self::ValueTypeMix => "E-VALUE-TYPE-MIX",
            Self::TrailingInput => "E-TRAILING-INPUT",
        }
    }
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
#[derive(Debug, Clone)]
pub struct Error {
    pub code: ErrorCode,
    pub(crate) details: Box<Details>,
}
#[derive(Debug, Clone)]
pub(crate) struct Details {
    pub message: String,
    pub earlier_rejection: Option<String>,
    pub input_location: Option<Location>,
    pub spec_location: Option<Location>,
    pub context: Option<String>,
    pub record_path: Option<Vec<usize>>,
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
}
impl Error {
    fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            details: Box::new(Details {
                message: message.into(),
                earlier_rejection: None,
                input_location: None,
                spec_location: None,
                context: None,
                record_path: None,
                input_span: None,
                spec_span: None,
                spec_focus: None,
                owner: None,
                excerpt: None,
                call_site: None,
            }),
        }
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
    pub(crate) fn input(
        code: ErrorCode,
        message: impl Into<String>,
        input: &Input<'_>,
        position: Position,
        statement: Option<(&str, usize, TextRange)>,
        context: Option<&str>,
    ) -> Self {
        let mut result = Self::new(code, message);
        result.details.input_location = Some(Location {
            origin: Some(input.origin.into()),
            line: Some(position.line),
            column: Some(position.column),
        });
        result.details.input_span = Some(InputSpan {
            bytes: position.offset..position.offset,
        });
        let line_start = position.offset - (position.column - 1);
        result.details.excerpt = Some(Excerpt::new(
            &input.bytes[line_start..],
            position.column - 1,
        ));
        if let Some((origin, line, range)) = statement {
            result.details.spec_location = Some(Location {
                origin: Some(origin.into()),
                line: Some(line),
                column: None,
            });
            result.details.spec_span = Some(range);
        }
        result.details.context = context.map(str::to_owned);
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
    pub fn record_path(&self) -> Option<&[usize]> {
        self.details.record_path.as_deref()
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
    pub(crate) fn set_input_end(&mut self, end: usize) {
        if let Some(span) = &mut self.details.input_span {
            span.bytes.end = end;
        }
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

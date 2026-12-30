//! Generate builder programs and typed views from Iris reader specs.
//!
//! This is an implementation crate of the Iris tools, published for them.
//! It is outside the API contract of `gecode-iris`, which callers use:
//! its items can change in any release.
mod cpp;
mod java;
mod jvm;
mod lower;
pub mod program;
mod python;
mod rust;
mod typescript;
pub mod view;
use gecode_iris_sema::Analysis;
use gecode_iris_syntax::Parse;
pub use rust::view::{RustHandle, RustView};
use std::{fmt, str::FromStr};
/// An implementation language with a builder backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Language {
    Rust,
    Python,
    Cpp,
    Java,
    Kotlin,
    TypeScript,
}

impl Language {
    /// Every language with a backend.
    pub const ALL: &'static [Language] = &[
        Language::Rust,
        Language::Python,
        Language::Cpp,
        Language::Java,
        Language::Kotlin,
        Language::TypeScript,
    ];

    /// The language's name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Python => "python",
            Self::Cpp => "cpp",
            Self::Java => "java",
            Self::Kotlin => "kotlin",
            Self::TypeScript => "typescript",
        }
    }

    /// The task that ports the language's builder backend to Iris 1.0.
    fn builder_task(self) -> &'static str {
        match self {
            Self::Rust => "v1-044",
            Self::Python => "v1-052",
            Self::Cpp => "v1-045",
            Self::Java => "v1-046",
            Self::Kotlin => "v1-049",
            Self::TypeScript => "v1-055",
        }
    }

    /// Whether the live language has a view printer for this host.
    pub fn has_view(self) -> bool {
        matches!(
            self,
            Self::Rust | Self::Python | Self::TypeScript | Self::Cpp | Self::Java
        )
    }
}

/// A language name that no backend has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownLanguage(pub String);

impl fmt::Display for UnknownLanguage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown language '{}'", self.0)
    }
}

impl std::error::Error for UnknownLanguage {}

impl FromStr for Language {
    type Err = UnknownLanguage;

    fn from_str(name: &str) -> Result<Self, UnknownLanguage> {
        Self::ALL
            .iter()
            .copied()
            .find(|language| language.name() == name)
            .ok_or_else(|| UnknownLanguage(name.into()))
    }
}

/// Why [`view_code`] printed nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ViewError {
    /// The first error that `iris check` reports.
    Spec(gecode_iris_sema::Error),
    /// The language has no view printer; see [`Language::has_view`].
    NoPrinter(Language),
    /// The language has no builder backend for Iris 1.0 yet.
    NoBuilder(Language),
    /// Two result paths would give handles one identifier, or a path would
    /// give a handle a name that the generated code keeps for its own
    /// member, as `spec` and `root` of `iris!`.
    HandleName {
        /// The identifier both would have.
        identifier: String,
        /// The result path, joined with `.`, of the later handle in the
        /// order of [`view::handles`].
        path: String,
        /// The earlier handle's path, or `None` when the name is reserved.
        other: Option<String>,
    },
    /// Two fields of one record, two arms of one choice, or two records or
    /// choices would give the Rust record views one identifier.
    RecordViewName {
        /// The identifier both would have.
        identifier: String,
        /// The earlier one, a quoted field path joined with `.` or an arm
        /// of a choice.
        first: String,
        /// The later one, described as `first` is.
        second: String,
    },
}

impl fmt::Display for ViewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spec(error) => write!(formatter, "{error}"),
            Self::NoBuilder(language) => write!(
                formatter,
                "{} has no Iris 1.0 builder generator yet ({})",
                language.name(),
                language.builder_task()
            ),
            Self::NoPrinter(language) => {
                write!(formatter, "{} has no view generator yet", language.name())
            }
            Self::HandleName {
                identifier,
                path,
                other: Some(other),
            } => write!(
                formatter,
                "the handles of '{other}' and '{path}' would both be named `{identifier}`; \
                 rename one of the fields"
            ),
            Self::HandleName {
                identifier,
                path,
                other: None,
            } => write!(
                formatter,
                "the handle of '{path}' would be named `{identifier}`, which the generated \
                 code keeps for its own member; rename the field"
            ),
            Self::RecordViewName {
                identifier,
                first,
                second,
            } => write!(
                formatter,
                "the record views of {first} and {second} would both be named `{identifier}`; \
                 rename one of them"
            ),
        }
    }
}

impl std::error::Error for ViewError {}

impl From<gecode_iris_sema::Error> for ViewError {
    fn from(error: gecode_iris_sema::Error) -> Self {
        Self::Spec(error)
    }
}

/// A backend's identifiers for the handles of a view, or the error that
/// two of them would share one.
type HandleNames = fn(&[view::HandleSpec]) -> Result<Vec<String>, ViewError>;

/// A backend's builder program for a lowered spec and its handle names.
type BuilderProgram = fn(&program::Program, Vec<String>) -> String;

/// A builder program that prints the reader spec of `parse`, with a
/// handle for each field of a successful read.
pub fn builder_code(
    parse: &Parse,
    analysis: &Analysis,
    language: Language,
) -> Result<String, ViewError> {
    let view = view::view(analysis)?;
    let handles = view::handles(view.schema);
    let (handle_names, builder_program): (HandleNames, BuilderProgram) = match language {
        Language::Rust => (rust::handle_names, rust::builder_program),
        Language::Python => (python::handle_names, python::builder_program),
        Language::TypeScript => (typescript::handle_names, typescript::builder_program),
        Language::Cpp => (cpp::handle_names, cpp::builder_program),
        Language::Java => (java::handle_names, java::builder_program),
        _ => return Err(ViewError::NoBuilder(language)),
    };
    let names = handle_names(&handles)?;
    let program = lower::lower(&parse.syntax(), handles);
    Ok(builder_program(&program, names))
}

/// The typed views of `parse`: a handle for each field of a successful
/// read, and in Rust record views as well.
pub fn view_code(
    parse: &Parse,
    analysis: &Analysis,
    language: Language,
) -> Result<String, ViewError> {
    view_code_from(parse, analysis, language, "spec")
}

/// The typed views of `parse`, read from the file `origin`, which names
/// the namespace of a C++ header and the class of a Java view:
/// `jobshop.iris` gives `jobshop` and `Jobshop`, and `-`, standard input,
/// gives `spec` and `Spec`. The other languages ignore it.
pub fn view_code_from(
    _: &Parse,
    analysis: &Analysis,
    language: Language,
    origin: &str,
) -> Result<String, ViewError> {
    let view = view::view(analysis)?;
    match language {
        Language::Rust => Ok(rust_view_of(&view)?.render()),
        Language::Python => python::view::view_module(&view::handles(view.schema)),
        Language::TypeScript => {
            let handles = view::handles(view.schema);
            let names = typescript::handle_names(&handles)?;
            Ok(typescript::view_module(&handles, &names))
        }
        Language::Cpp => {
            let handles = view::handles(view.schema);
            let names = cpp::handle_names(&handles)?;
            Ok(cpp::view_header(&handles, &names, origin))
        }
        Language::Java => {
            let handles = view::handles(view.schema);
            let names = java::handle_names(&handles)?;
            Ok(java::view_class(&handles, &names, origin))
        }
        _ => Err(ViewError::NoPrinter(language)),
    }
}

/// The Rust views of a checked spec as data, for `iris!`.
pub fn rust_view(analysis: &Analysis) -> Result<RustView, ViewError> {
    rust_view_of(&view::view(analysis)?)
}

fn rust_view_of(view: &view::View<'_>) -> Result<RustView, ViewError> {
    RustView::new(view.schema, &view::handles(view.schema))
}

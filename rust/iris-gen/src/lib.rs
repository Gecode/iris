//! Generate borrowed Rust views from a prepared Iris reader schema.
mod rust;
pub mod view;
use gecode_iris_sema::Analysis;
use gecode_iris_syntax::Parse;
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

    /// Whether the live language has a view printer for this host.
    pub fn has_view(self) -> bool {
        self == Self::Rust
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
    Unsupported(&'static str),
}

impl fmt::Display for ViewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spec(error) => write!(formatter, "{error}"),
            Self::Unsupported(feature) => {
                write!(formatter, "{feature} is not implemented yet (v1-044)")
            }
            Self::NoPrinter(language) => {
                write!(formatter, "{} has no view generator yet", language.name())
            }
        }
    }
}

impl std::error::Error for ViewError {}

impl From<gecode_iris_sema::Error> for ViewError {
    fn from(error: gecode_iris_sema::Error) -> Self {
        Self::Spec(error)
    }
}

pub fn builder_code(_: &Parse, analysis: &Analysis, _: Language) -> Result<String, ViewError> {
    view::view(analysis)?;
    Err(ViewError::Unsupported("builder generation"))
}

pub fn view_code(_: &Parse, analysis: &Analysis, language: Language) -> Result<String, ViewError> {
    let view = view::view(analysis)?;
    if language != Language::Rust {
        return Err(ViewError::NoPrinter(language));
    }
    Ok(rust::view::record_views(view.schema))
}

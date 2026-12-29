//! Resolve supported Iris readers and their ordered result schemas before input.
//!
//! This is an implementation crate of the Iris tools, published for them;
//! callers use `gecode-iris`. The items that `gecode-iris` re-exports or
//! names in its signatures, such as `Library`, `LibraryError`,
//! `LibraryValue`, `BigInt` and the record schema, are stable through it. The
//! rest is internal and can change in any release.
mod bigint;
mod decimal;
mod diagnostic;
mod library;
pub mod names;
pub mod prepare;
mod render;
pub use render::{render_error, render_excerpt, render_format_error};

pub use bigint::{BigInt, ParseBigIntError, TryFromBigIntError};
pub use decimal::{DecimalError, decimal_units, is_decimal_spelling};
pub use diagnostic::{Error, ErrorCode};
use gecode_iris_syntax::Parse;
pub use library::{Library, LibraryError, LibraryValue};

#[derive(Debug)]
pub struct Analysis {
    pub prepared: Option<prepare::Prepared>,
    pub diagnostics: Vec<Error>,
}
impl Analysis {
    pub fn first_error(&self) -> Option<&Error> {
        self.diagnostics.first()
    }
    pub fn is_valid(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

/// Prepare the resolved reader and schema without executing expressions or reading input.
pub fn analyze(parsed: &Parse) -> Analysis {
    analyze_with_libraries(parsed, &[])
}

/// [`analyze`] with host `libraries`, registered in order before the reader
/// spec's names are resolved. Their namespaces form one scope outside the
/// spec's, which any spec binding shadows.
pub fn analyze_with_libraries(parsed: &Parse, libraries: &[Library]) -> Analysis {
    analysis(prepare::prepare(parsed, libraries))
}

/// [`analyze_with_libraries`] with an index of where names are defined and
/// used. The index of an invalid reader spec holds what was resolved before
/// the first error, and only the library names when the parse has
/// diagnostics.
pub fn analyze_with_names(parsed: &Parse, libraries: &[Library]) -> (Analysis, names::NameIndex) {
    let (prepared, names) = prepare::prepare_with_names(parsed, libraries);
    (analysis(prepared), names)
}

fn analysis(prepared: Result<prepare::Prepared, Error>) -> Analysis {
    match prepared {
        Ok(prepared) => Analysis {
            prepared: Some(prepared),
            diagnostics: Vec::new(),
        },
        Err(error) => Analysis {
            prepared: None,
            diagnostics: vec![error],
        },
    }
}

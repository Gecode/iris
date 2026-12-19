//! Resolve supported Iris readers and their ordered result schemas before input.
mod bigint;
mod diagnostic;
pub mod prepare;
mod render;
pub use render::{render_error, render_excerpt, render_format_error};

pub use bigint::{BigInt, ParseBigIntError, TryFromBigIntError};
pub use diagnostic::{Error, ErrorCode};
use gecode_iris_syntax::Parse;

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
    match prepare::prepare(parsed) {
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

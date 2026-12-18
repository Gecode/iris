//! Prepare an Iris 1.0 reader once and read owned records many times.
//!
//! ```
//! use gecode_iris::{Params, Spec};
//! let spec = Spec::parse(b"n: int\nrows: [n] int", "reader.iris")?;
//! let first = spec.read(b"2 4 7", "input", &Params::new())?;
//! let rows = first.record().unwrap().root().field("rows")?;
//! let second = spec.read(b"0", "other", &Params::new())?;
//! assert_eq!(rows.index(1)?.as_int()?, 7);
//! assert_eq!(second.record().unwrap().root().field("rows")?.len()?, 0);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Records, indexing and projection borrow the result's scalar columns and
//! shared array boundaries. Reading again leaves earlier results intact.
//! Language errors, host resource stops and unfinished implementation features
//! have separate variants in [`Failure`]. Library resource limits are opt-in.
pub use gecode_iris_core::*;

/// Build reader specs in Rust, with typed handles.
///
/// See the [`gecode_iris_build`] crate documentation.
pub mod build {
    pub use gecode_iris_build::*;
}

#[doc(hidden)]
pub mod __private {
    pub use gecode_iris_macros::iris;
}

/// Compile-time handles will be ported with the builders in v1-044.
/// Source checking uses the same preparation rules as [`Spec::parse`].
/// A valid source currently reports that macro handles are unavailable.
///
/// ```compile_fail
/// gecode_iris::iris!("x: int");
/// ```
#[macro_export]
macro_rules! iris {
    ($($input:tt)*) => {
        $crate::__private::iris!([$crate] $($input)*)
    };
}

pub use gecode_iris_core::record;

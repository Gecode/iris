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

/// Check a reader spec at compile time and return its [`Spec`], typed
/// handles and record views.
///
/// The value has a `spec` field, the [`Spec`], one field per field of a
/// successful read, and a `root(&data)` method. Each handle field is the
/// constant that `iris gen --lang rust` prints, with the same name and type,
/// and `root` returns the same borrowed record views. [`Data::get`] reads
/// through a handle without a path or type to get wrong. A raw literal keeps
/// Iris syntax that Rust's tokenizer would reject, such as `#` comments:
///
/// ```
/// use gecode_iris::{Params, iris};
///
/// let jobs = iris!(r#"
///     n: 1..          # the number of jobs
///     jobs: [n] line {
///       m: 0..
///       steps: [m] { machine: 0..<m, duration: 0.. }
///     }
/// "#);
/// let data = jobs.spec.read(b"2\n2 0 4 1 3\n0", "input.txt", &Params::new())?;
/// let n: i64 = data.get(jobs.n);
/// let durations = data.get(jobs.jobs_steps_duration);
/// assert_eq!(n, 2);
/// assert_eq!(durations.row(0).iter().collect::<Vec<i64>>(), [4, 3]);
/// assert_eq!(durations.row(1).len(), 0);
/// let first = jobs.root(&data).jobs().next().unwrap();
/// assert_eq!(first.m(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// `iris!(file = "specs/jobshop.iris")` reads the spec from a file instead.
/// The path is relative to the calling package's `CARGO_MANIFEST_DIR`; an
/// absolute path is used as written. The program embeds the file's bytes,
/// and Cargo rebuilds it when the file changes. The origin in diagnostics is
/// `iris!` for an inline spec and the path as written for a file. The `spec`
/// field behaves exactly like [`Spec::parse`] on the same bytes and origin.
///
/// The argument is a string literal without a suffix, or `file = ` followed
/// by such a literal. `iris!` sees macro calls such as `concat!` or
/// `include_str!` before they expand, so it rejects them; use the file form
/// instead.
///
/// # Handles
///
/// A handle's type is a [`build::Field`]. Its name is the field's result
/// path joined with `_`, as dzn names it, in snake case: `jobs_steps_duration`
/// for `duration` in `steps` in `jobs`. Its depth is the number of arrays the
/// path crosses, so `Field<Int, D2>` reads an array of arrays, and it is
/// [`build::Maybe`] when a successful read can leave a position absent. A
/// field whose type differs between variant arms, or that is deeper than
/// [`build::D8`], has a [`build::Dyn`] value or [`build::DynDepth`] depth. A
/// name that is a Rust keyword is raw, as `r#fn`, and `self`, `super` and
/// `crate` end in `_`. A name wider than 40 columns keeps its start and ends
/// in `_` and eight hex digits of a hash of the whole name. Two paths of one name, as a root field `a_b` and the
/// field `b` of a record `a`, fail to compile with an error that names both,
/// and so does a path named `spec` or `root`. Locals and parameters have no
/// handles.
///
/// The value's type is a struct that the expansion declares, so code outside
/// the expansion cannot name it. Bind the value with `let`, or generate the
/// module with `iris gen --lang rust` to name the parts yourself.
///
/// # Errors
///
/// An invalid spec fails to compile. The message is the error code followed
/// by the text `iris check` prints for the same spec. The compiler marks the
/// whole string literal, or the file path. On a nightly compiler with the
/// `proc_macro_span` feature it marks the exact bytes inside a literal
/// without escapes.
///
/// ```compile_fail
/// gecode_iris::iris!("x: 0..<missing");
/// ```
///
/// # Cost
///
/// Each evaluation parses the spec again at run time. To parse once, keep
/// the value and reuse it.
#[macro_export]
macro_rules! iris {
    ($($input:tt)*) => {
        $crate::__private::iris!([$crate] $($input)*)
    };
}

pub use gecode_iris_core::record;

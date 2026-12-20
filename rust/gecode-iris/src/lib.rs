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
//!
//! # The stable surface
//!
//! These are the reading, data, error and generated interfaces that this
//! crate promises callers ([ADR 0025]):
//!
//! - preparation: [`Spec`] with [`Spec::parse`] and
//!   [`Spec::parse_with_libraries`], [`Params`], and host libraries,
//!   [`Library`] and [`LibraryValue`];
//! - reading: [`Spec::read`], [`Spec::read_instance`], [`Spec::read_all`],
//!   [`Spec::catalog`], their `_with_options` and `_path` forms,
//!   [`Selector`] and [`InstanceKey`], [`Instances`], [`Catalog`] and
//!   [`CatalogEntry`], and opt-in limits through [`ReadOptions`] and
//!   [`CancellationToken`];
//! - data: [`Data`] with [`Data::record`], the borrowed views of
//!   [`record`] (records, variants, projections and matrices), canonical
//!   JSON and dzn, typed access through [`handle`] with [`Data::get`] and
//!   checked narrowing with [`Data::narrow`], and the views that `iris gen
//!   --lang rust` prints and [`iris!`] declares, which name only [`handle`]
//!   and this crate's root;
//! - errors: [`Failure`], [`Error`] with its code, locations, spans and
//!   [`PathElement`] path, [`ErrorCode`], [`HostError`], [`AccessError`] and
//!   [`NarrowingError`]. Error codes are open to additions ([ADR 0020]), so
//!   match [`ErrorCode::as_str`], or keep a wildcard arm.
//!
//! Not covered: [`build`], the spec builder, whose stability is decided
//! separately after its trial; items hidden from this documentation, which
//! are plumbing for the builder, the command line and the language bindings;
//! the implementation crates (`gecode-iris-syntax`, `-sema`, `-gen`, `-cli`,
//! `-lsp` and `-conformance`), which are published for those tools, except
//! for the items of syntax and sema that this crate re-exports or names in
//! its signatures, such as [`Library`], [`BigInt`], [`LanguageVersion`] and
//! the codes inside [`ErrorCode`]; and
//! [`Data::from_entries`], [`Data::value`], [`Data::int`], [`Data::ints`] and
//! the [`Value`], [`ValueRef`], [`Entry`], [`Leaves`] and [`ColumnError`]
//! types, the 0.1 flat data that a read result does not use. Human messages,
//! excerpts and `Debug` output can change.
//!
//! # Lifetimes and copies
//!
//! A [`Spec`] owns its prepared reader. A read borrows the input only while
//! it runs and returns a [`Data`] that owns its values: it borrows neither
//! the input nor the spec, and a later read leaves it intact. Records,
//! projections, matrices, columns and rows borrow a `&Data` and copy
//! nothing, so they cannot outlive it; a view's iterator borrows the data,
//! not the view. Copies happen where asked for: [`Data::narrow`],
//! JSON, dzn, [`Instances::into_vec`] (a move) and cloning.
//!
//! # Threads
//!
//! [`Spec`], [`Data`], [`Instances`], [`Catalog`], [`Error`], [`Failure`]
//! and [`Library`] are `Send` and `Sync`. One `Spec` serves reads on many
//! threads at once, each with its own input and result.
//!
//! [ADR 0020]: https://github.com/Gecode/iris/blob/main/docs/adr/0020-conformance-cases-and-error-codes-across-versions.md
//! [ADR 0025]: https://github.com/Gecode/iris/blob/main/docs/adr/0025-public-contracts.md
pub use gecode_iris_core::*;

/// Typed access to record data through result paths, and the handle type
/// [`Field`](handle::Field) that generated views and [`iris!`] declare.
///
/// The markers and views are those of [`gecode_iris_core::handle`]. `Field`
/// is the same type as [`build::Field`], so a builder's handles and a
/// view's are interchangeable.
pub mod handle {
    pub use gecode_iris_build::Field;
    pub use gecode_iris_core::handle::*;
}

/// Build reader specs in Rust, with typed handles.
///
/// See the [`gecode_iris_build`] crate documentation. The builder's
/// stability is decided separately from the rest of this crate.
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
/// let narrowed: Vec<Vec<i32>> = data.narrow(jobs.jobs_steps_duration)?;
/// assert_eq!(narrowed, [vec![4, 3], vec![]]);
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
/// A handle's type is a [`handle::Field`]. Its name is the field's result
/// path joined with `_`, as dzn names it, in snake case: `jobs_steps_duration`
/// for `duration` in `steps` in `jobs`. Its depth is the number of arrays the
/// path crosses, so `Field<Int, D2>` reads an array of arrays, and it is
/// [`handle::Maybe`] when a successful read can leave a position absent. A
/// field whose type differs between variant arms, or that is deeper than
/// [`handle::D8`], has a [`handle::Dyn`] value or [`handle::DynDepth`] depth. A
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

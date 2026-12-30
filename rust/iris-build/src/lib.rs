//! Build Iris 1.0 reader specs in Rust, with typed handles to their fields.
//!
//! A [`SpecBuilder`] records statements that read like the text they print:
//! `s.field("jobs").each(n).line().block(|job| ...)` is
//! `jobs: [n] line { ... }`. Each field statement returns a [`Field`]
//! handle whose type says how [`Data::get`](gecode_iris_core::Data::get)
//! returns it: its value type, the number of arrays its path crosses and
//! whether it can be absent. Expressions are typed by their value type, so
//! an int is never compared with a string. [`SpecBuilder::build`] prints
//! the text, checks it with [`Spec::parse`](gecode_iris_core::Spec::parse)
//! and maps any failure to the call site of the statement that caused it.
//!
//! Handles are `Copy` and outlive their builder, so the crate keeps each
//! distinct name and path it is given once, for the life of the process.
//! Building the same reader spec again retains nothing more, but a host that
//! generates names without limit grows without limit.
//!
//! Callers use the builder as `gecode_iris::build`. Its stability tier is
//! not decided yet; the data API, including the [`Field`] handle type that
//! `gecode_iris::handle` names, keeps its guarantees whatever the tier.
mod error;
mod expr;
mod field;
mod pattern;
mod print;
mod reader;
mod scope;
mod state;
mod text;

pub use error::{BuildError, BuildErrorKind};
pub use expr::{
    Additive, BigInt, Bool, Coerce, Dyn, Equatable, Expr, ExprExt, Fields, Float, Int, Integral,
    IntoExpr, Logical, Multiplicative, Operand, Ordered, Over, Record, Static, Str, Value, big,
    ceil, distinct, flatten, floor, library, lit, max, min, name, over, present, round, size, sum,
};
pub use field::{Binder, Field, Index, Local, Param, Valued};
pub use gecode_iris_core::handle::{
    Column, D0, D1, D2, D3, D4, D5, D6, D7, D8, Depth, DynDepth, Handle, Leaf, Matrix, Maybe,
    Presence, Required, Rows, Values,
};
pub use pattern::{CaptureRef, Part, Pattern, PatternPart, discard_capture};
pub use reader::{
    Chars, Decimal, Discard, Inline, IntoRange, MatrixReader, Named, NamedReader, NumericRange,
    Packing, Raise, Read, Reads, Scalar, Target, bigint, bigint_range, chars, chars_of, decimal,
    float, float_range, int, layouts, matrix, one_of, range, raw, rest, ty, word,
};
pub use scope::{
    Arm, Arms, Choice, DiscardArm, Instances, KeyedArm, KeyedDiscardArm, Scope, Sections,
    SpecBuilder, Until, eof, until,
};

#[doc(hidden)]
pub mod __private {
    pub use crate::pattern::Pattern;
    pub use gecode_iris_macros::pattern;
}

/// A line pattern, written like `format!`.
///
/// `pattern!("n = {n}")` interpolates the capture handle `n` from the
/// scope; `pattern!("{a}", a = expr)` takes a named argument. Anything that
/// implements [`PatternPart`] can be interpolated. `{{` and `}}` are
/// literal braces, as in Iris patterns, and `...` is ordinary text.
#[macro_export]
macro_rules! pattern {
    ($($input:tt)*) => {
        $crate::__private::pattern!([$crate] $($input)*)
    };
}

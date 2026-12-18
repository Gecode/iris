//! The spec builder is awaiting its Iris 1.0 port in v1-044.
//!
//! Its construction checks and source printer remain available for that work.
//! [`SpecBuilder::build`] reports an unsupported feature after those checks.
//! Use [`Spec::parse`](gecode_iris_core::Spec::parse) for live 1.0 readers.
mod check;
mod error;
mod expr;
mod field;
mod pattern;
mod print;
mod scope;
mod statement;
mod types;

pub use error::{BuildError, BuildErrorKind};
pub use expr::{
    Args, Bound, Definable, Domain, Equatable, Expr, ExprShape, Host, Integral, LetDepth, Literal,
    Numeric, Open, Operand, Over, ParamDepth, ParamShape, RecordExpr, RecordList, SameDepth,
    Scalar, ValueType, all, any, count, count_over, defined, distinct, gecode, lit, max, min, over,
    size, sum, sum_over,
};
pub use field::{DynField, Field, Forward};
pub use gecode_iris_core::handle::{
    Array, D0, D1, D2, D3, D4, D5, D6, D7, D8, Depth, Dyn, DynDepth, Float, Int, Leaf, Maybe, Num,
    Number, Numbers, Presence, Required, Str,
};
pub use pattern::{
    CaptureType, Part, Pattern, PatternPart, Untyped, bind, blank, discard_as, reference,
    rest_of_line, untyped, validate,
};
pub use scope::{Arm, Arms, Check, If, Nested, Repeat, RepeatUntil, Scope, Sections, SpecBuilder};
pub use statement::{Discard, Record, Strings, Target, discard};
pub use types::{
    Alphabet, BaseType, Eol, IntoDeclared, ListEnd, ListReading, NamedType, alphabet, eol, float,
    int, num, rest, ty, word,
};

#[doc(hidden)]
pub mod __private {
    pub use crate::pattern::Pattern;
    pub use gecode_iris_macros::pattern;
}

/// A line pattern, written like `format!`.
///
/// `pattern!("n = {n}")` interpolates the capture handle `n` from the scope;
/// `pattern!("{a}", a = expr)` takes a named argument. Anything that implements
/// [`PatternPart`] can be interpolated. Text is literal, except that `{{`, an
/// unclosed `{` and `...` are compile errors, since no pattern can spell them.
/// Use [`rest_of_line`] for the trailing `...`.
#[macro_export]
macro_rules! pattern {
    ($($input:tt)*) => {
        $crate::__private::pattern!([$crate] $($input)*)
    };
}

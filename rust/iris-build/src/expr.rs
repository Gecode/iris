//! Expressions: typed by their value type only, stored as postfix operations.
//!
//! An expression is a flat list of operations in postfix order, so building,
//! printing and dropping one never recurses. Its type parameter is the value
//! type; whether a value is a scalar or an array is the language's business,
//! which `build()` checks.
use crate::field::{Binder, Field, Index, Local, Origin, Param, Valued};
pub use gecode_iris_core::handle::{BigInt, Bool, Dyn, Float, Int, Record, Str};
use std::marker::PhantomData;
use std::ops;
use std::sync::atomic::{AtomicU32, Ordering};

mod sealed {
    pub trait Sealed {}
}

/// The value type of an expression.
pub trait Value: sealed::Sealed + 'static {}
/// A value type other than [`Dyn`].
pub trait Static: Value {}

macro_rules! values {
    ($($marker:ty),*) => {$(
        impl sealed::Sealed for $marker {}
        impl Value for $marker {}
        impl Static for $marker {}
    )*};
}
values!(Int, BigInt, Float, Bool, Str, Record);
impl sealed::Sealed for Dyn {}
impl Value for Dyn {}

/// Value types that convert into `T`: every type into itself, and a static
/// type into and out of [`Dyn`].
pub trait Coerce<T: Value>: Value {}
impl<T: Value> Coerce<T> for T {}
impl<T: Static> Coerce<Dyn> for T {}
impl<T: Static> Coerce<T> for Dyn {}

/// Value types with `+`, `-` and unary `-`.
pub trait Additive: Value {}
impl Additive for Int {}
impl Additive for BigInt {}
impl Additive for Float {}
impl Additive for Dyn {}
/// Value types with `*` and `/`.
pub trait Multiplicative: Value {}
impl Multiplicative for Int {}
impl Multiplicative for Float {}
impl Multiplicative for Dyn {}
/// Value types with `%`.
pub trait Integral: Value {}
impl Integral for Int {}
impl Integral for Dyn {}
/// Value types with `<`, `<=`, `>`, `>=`, `min` and `max`.
pub trait Ordered: Value {}
impl Ordered for Int {}
impl Ordered for BigInt {}
impl Ordered for Float {}
impl Ordered for Str {}
impl Ordered for Dyn {}
/// Value types with `==` and `!=`.
pub trait Equatable: Value {}
impl Equatable for Int {}
impl Equatable for BigInt {}
impl Equatable for Float {}
impl Equatable for Str {}
impl Equatable for Bool {}
impl Equatable for Dyn {}
/// Value types with `!`, `&&` and `||`.
pub trait Logical: Value {}
impl Logical for Bool {}
impl Logical for Dyn {}
/// Value types with fields and tags: records, variants and [`Dyn`].
pub trait Fields: Value {}
impl Fields for Record {}
impl Fields for Dyn {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl BinaryOp {
    pub(crate) fn spelling(self) -> &'static str {
        match self {
            Self::Or => "||",
            Self::And => "&&",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Rem => "%",
        }
    }

    /// The binding strength of the operator's level in the grammar.
    pub(crate) fn precedence(self) -> u8 {
        match self {
            Self::Or => 1,
            Self::And => 2,
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge => 3,
            Self::Add | Self::Sub => 4,
            Self::Mul | Self::Div | Self::Rem => 5,
        }
    }
}

/// A built-in function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Function {
    Size,
    Distinct,
    Sum,
    Min,
    Max,
    Flatten,
    Present,
    Floor,
    Ceil,
    Round,
}

impl Function {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Size => "size",
            Self::Distinct => "distinct",
            Self::Sum => "sum",
            Self::Min => "min",
            Self::Max => "max",
            Self::Flatten => "flatten",
            Self::Present => "present",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
            Self::Round => "round",
        }
    }
}

/// The aggregate of a comprehension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quantifier {
    All,
    Any,
    Sum,
}

/// One postfix operation.
#[derive(Debug, Clone)]
pub(crate) enum Op {
    Int(i64),
    /// Decimal digits with an optional leading `-`, checked when used.
    BigInt(String),
    Float(f64),
    Str(String),
    Bool(bool),
    /// A field, local, parameter or index of a builder, named where it is
    /// used.
    Ref(Origin),
    /// A comprehension's binder, and the field whose elements it ranges
    /// over, when that is one field.
    Binder(u32, Option<Origin>),
    /// A name written as given.
    Name(&'static str),
    Library(&'static str, &'static str),
    Unary(UnaryOp),
    Binary(BinaryOp),
    Is(&'static str),
    /// `.name` on the operand.
    Member(&'static str),
    /// `.path` on the operand, from its record to a field's definition.
    MemberOf(Origin),
    /// `[index]` on the operand: pops the index, then the operand.
    At,
    Call(Function),
    /// Pops the body, the filter when there is one, then the domain.
    Comprehension {
        quantifier: Quantifier,
        binder: u32,
        name: Option<&'static str>,
        filter: bool,
    },
    /// A reference resolved where the statement that holds it was recorded.
    Path(String),
    /// An iteration index, named when printed.
    Index(u32),
}

/// An expression whose values have type `T`.
#[derive(Debug)]
pub struct Expr<T> {
    pub(crate) ops: Vec<Op>,
    marker: PhantomData<fn() -> T>,
}

impl<T> Clone for Expr<T> {
    fn clone(&self) -> Self {
        Self {
            ops: self.ops.clone(),
            marker: PhantomData,
        }
    }
}

impl<T: Value> Expr<T> {
    /// The same expression, with its value type left to the reader spec.
    pub fn dynamic(self) -> Expr<Dyn> {
        self.retype()
    }

    pub(crate) fn from_ops(ops: Vec<Op>) -> Self {
        Self {
            ops,
            marker: PhantomData,
        }
    }

    pub(crate) fn op(op: Op) -> Self {
        Self::from_ops(vec![op])
    }

    fn retype<U: Value>(self) -> Expr<U> {
        Expr::from_ops(self.ops)
    }

    fn then(mut self, mut other: Vec<Op>, op: Op) -> Self {
        self.ops.append(&mut other);
        self.ops.push(op);
        self
    }

    fn push(mut self, op: Op) -> Self {
        self.ops.push(op);
        self
    }
}

/// Anything that is an expression: an [`Expr`], a handle, a local, a
/// parameter, a binder, an index or a literal.
pub trait IntoExpr {
    type Value: Value;
    fn into_expr(self) -> Expr<Self::Value>;
}

/// An expression usable where a `T` is expected.
pub trait Operand<T: Value> {
    fn operand(self) -> Expr<T>;
}

impl<X: IntoExpr, T: Value> Operand<T> for X
where
    X::Value: Coerce<T>,
{
    fn operand(self) -> Expr<T> {
        self.into_expr().retype()
    }
}

impl<T: Value> IntoExpr for Expr<T> {
    type Value = T;
    fn into_expr(self) -> Expr<T> {
        self
    }
}

impl<T: Value> IntoExpr for &Expr<T> {
    type Value = T;
    fn into_expr(self) -> Expr<T> {
        self.clone()
    }
}

impl<V: Valued, D, O> IntoExpr for Field<V, D, O> {
    type Value = V::Expr;
    fn into_expr(self) -> Expr<V::Expr> {
        Expr::op(Op::Ref(self.origin))
    }
}

impl<T: Value> IntoExpr for Local<T> {
    type Value = T;
    fn into_expr(self) -> Expr<T> {
        Expr::op(Op::Ref(self.origin))
    }
}

impl<T: Value> IntoExpr for Param<T> {
    type Value = T;
    fn into_expr(self) -> Expr<T> {
        Expr::op(Op::Ref(self.origin))
    }
}

impl<T: Value> IntoExpr for Binder<T> {
    type Value = T;
    fn into_expr(self) -> Expr<T> {
        Expr::op(Op::Binder(self.id, self.domain))
    }
}

impl IntoExpr for Index {
    type Value = Int;
    fn into_expr(self) -> Expr<Int> {
        Expr::op(Op::Ref(self.origin))
    }
}

macro_rules! literals {
    ($($host:ty => $marker:ty, |$value:ident| $op:expr;)*) => {$(
        impl IntoExpr for $host {
            type Value = $marker;
            fn into_expr(self) -> Expr<$marker> {
                let $value = self;
                Expr::op($op)
            }
        }
    )*};
}

literals! {
    i64 => Int, |value| Op::Int(value);
    i32 => Int, |value| Op::Int(value.into());
    f64 => Float, |value| Op::Float(value);
    bool => Bool, |value| Op::Bool(value);
    &str => Str, |value| Op::Str(value.into());
    String => Str, |value| Op::Str(value);
}

/// A literal: `lit(3)`, `lit(1.5)`, `lit("x")` or `lit(true)`.
pub fn lit<L: IntoExpr>(value: L) -> Expr<L::Value> {
    value.into_expr()
}

/// A bigint literal from its decimal digits, with an optional leading `-`.
/// It prints with the `n` suffix.
pub fn big(digits: impl ToString) -> Expr<BigInt> {
    Expr::op(Op::BigInt(digits.to_string()))
}

/// The constant `name` of the host library `namespace`, as
/// `namespace.name`. Its type is the constant's, which `build()` checks.
pub fn library<T: Value>(namespace: &str, name: &str) -> Expr<T> {
    Expr::op(Op::Library(
        crate::field::intern(namespace),
        crate::field::intern(name),
    ))
}

/// A name written as given, for a binding that has no handle here, such as
/// a section arm that a condition names before its declaration.
pub fn name(name: &str) -> Expr<Dyn> {
    Expr::op(Op::Name(crate::field::intern(name)))
}

fn call<T: Value>(function: Function, argument: Vec<Op>) -> Expr<T> {
    Expr::from_ops(argument).push(Op::Call(function))
}

/// `size(x)`: the number of elements, matrix rows or characters.
pub fn size(x: impl IntoExpr) -> Expr<Int> {
    call(Function::Size, x.into_expr().ops)
}

/// `distinct(x)`.
pub fn distinct(x: impl IntoExpr) -> Expr<Bool> {
    call(Function::Distinct, x.into_expr().ops)
}

/// `present(x)`.
pub fn present(x: impl IntoExpr) -> Expr<Bool> {
    call(Function::Present, x.into_expr().ops)
}

/// `sum(x)`.
pub fn sum<X: IntoExpr>(x: X) -> Expr<X::Value>
where
    X::Value: Additive,
{
    call(Function::Sum, x.into_expr().ops)
}

/// `min(x)`.
pub fn min<X: IntoExpr>(x: X) -> Expr<X::Value>
where
    X::Value: Ordered,
{
    call(Function::Min, x.into_expr().ops)
}

/// `max(x)`.
pub fn max<X: IntoExpr>(x: X) -> Expr<X::Value>
where
    X::Value: Ordered,
{
    call(Function::Max, x.into_expr().ops)
}

/// `flatten(x)`.
pub fn flatten<X: IntoExpr>(x: X) -> Expr<X::Value> {
    call(Function::Flatten, x.into_expr().ops)
}

/// `floor(x)`.
pub fn floor(x: impl Operand<Float>) -> Expr<Int> {
    call(Function::Floor, x.operand().ops)
}

/// `ceil(x)`.
pub fn ceil(x: impl Operand<Float>) -> Expr<Int> {
    call(Function::Ceil, x.operand().ops)
}

/// `round(x)`.
pub fn round(x: impl Operand<Float>) -> Expr<Int> {
    call(Function::Round, x.operand().ops)
}

/// A comprehension over the elements of `domain`, finished by
/// [`Over::all`], [`Over::any`] or [`Over::sum`].
pub fn over<X: IntoExpr>(domain: X) -> Over<X::Value> {
    let domain = domain.into_expr();
    // A binder's elements are the records of the field that its domain
    // ends with, which its paths start from.
    let field = match domain.ops[..] {
        [Op::Ref(origin)] | [.., Op::MemberOf(origin)] => Some(origin),
        _ => None,
    };
    static NEXT: AtomicU32 = AtomicU32::new(0);
    Over {
        domain: domain.ops,
        binder: Binder::new(NEXT.fetch_add(1, Ordering::Relaxed), field),
        name: None,
        filter: None,
    }
}

/// A comprehension being written: `f(x in domain where filter: body)`.
#[derive(Debug, Clone)]
pub struct Over<T> {
    domain: Vec<Op>,
    binder: Binder<T>,
    name: Option<&'static str>,
    filter: Option<Vec<Op>>,
}

impl<T: Value> Over<T> {
    /// Name the binder in the text. By default it gets a fresh name.
    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(crate::field::intern(name));
        self
    }

    /// Keep only the elements for which `predicate` holds: `where p`.
    pub fn filter<P: Operand<Bool>>(mut self, predicate: impl FnOnce(Binder<T>) -> P) -> Self {
        self.filter = Some(predicate(self.binder).operand().ops);
        self
    }

    /// `all(x in xs: p)`.
    pub fn all<P: Operand<Bool>>(self, predicate: impl FnOnce(Binder<T>) -> P) -> Expr<Bool> {
        let body = predicate(self.binder).operand().ops;
        self.finish(Quantifier::All, body)
    }

    /// `any(x in xs: p)`.
    pub fn any<P: Operand<Bool>>(self, predicate: impl FnOnce(Binder<T>) -> P) -> Expr<Bool> {
        let body = predicate(self.binder).operand().ops;
        self.finish(Quantifier::Any, body)
    }

    /// `sum(x in xs: e)`.
    pub fn sum<B: IntoExpr>(self, body: impl FnOnce(Binder<T>) -> B) -> Expr<B::Value>
    where
        B::Value: Additive,
    {
        let body = body(self.binder).into_expr().ops;
        self.finish(Quantifier::Sum, body)
    }

    fn finish<U: Value>(self, quantifier: Quantifier, mut body: Vec<Op>) -> Expr<U> {
        let mut ops = self.domain;
        let filter = self.filter.is_some();
        if let Some(mut predicate) = self.filter {
            ops.append(&mut predicate);
        }
        ops.append(&mut body);
        ops.push(Op::Comprehension {
            quantifier,
            binder: self.binder.id,
            name: self.name,
            filter,
        });
        Expr::from_ops(ops)
    }
}

/// Methods of every expression. Comparisons take an operand of the same
/// value type, so an int never meets a float or a string.
pub trait ExprExt: IntoExpr + Sized {
    /// `self < other`.
    fn lt(self, other: impl Operand<Self::Value>) -> Expr<Bool>
    where
        Self::Value: Ordered,
    {
        binary(self, other, BinaryOp::Lt)
    }

    /// `self <= other`.
    fn le(self, other: impl Operand<Self::Value>) -> Expr<Bool>
    where
        Self::Value: Ordered,
    {
        binary(self, other, BinaryOp::Le)
    }

    /// `self > other`.
    fn gt(self, other: impl Operand<Self::Value>) -> Expr<Bool>
    where
        Self::Value: Ordered,
    {
        binary(self, other, BinaryOp::Gt)
    }

    /// `self >= other`.
    fn ge(self, other: impl Operand<Self::Value>) -> Expr<Bool>
    where
        Self::Value: Ordered,
    {
        binary(self, other, BinaryOp::Ge)
    }

    /// `self == other`.
    fn eq(self, other: impl Operand<Self::Value>) -> Expr<Bool>
    where
        Self::Value: Equatable,
    {
        binary(self, other, BinaryOp::Eq)
    }

    /// `self != other`.
    fn ne(self, other: impl Operand<Self::Value>) -> Expr<Bool>
    where
        Self::Value: Equatable,
    {
        binary(self, other, BinaryOp::Ne)
    }

    /// `self is tag`: whether a variant has the arm `tag`.
    fn is(self, tag: &str) -> Expr<Bool>
    where
        Self::Value: Fields,
    {
        self.into_expr()
            .retype()
            .push(Op::Is(crate::field::intern(tag)))
    }

    /// `self.path`: the path from this record to `field`.
    fn get<V: Valued, D, O>(self, field: Field<V, D, O>) -> Expr<V::Expr>
    where
        Self::Value: Fields,
    {
        self.into_expr().retype().push(Op::MemberOf(field.origin))
    }

    /// `self.name`, for a field that has no handle here.
    fn member(self, name: &str) -> Expr<Dyn>
    where
        Self::Value: Fields,
    {
        self.into_expr()
            .retype()
            .push(Op::Member(crate::field::intern(name)))
    }

    /// `self[index]`.
    fn at(self, index: impl Operand<Int>) -> Expr<Self::Value> {
        self.into_expr().then(index.operand().ops, Op::At)
    }

    /// This expression with its value type left to the language.
    fn dynamic(self) -> Expr<Dyn> {
        self.into_expr().retype()
    }
}

impl<X: IntoExpr> ExprExt for X {}

fn binary<L: IntoExpr, U: Value>(left: L, right: impl Operand<L::Value>, op: BinaryOp) -> Expr<U> {
    left.into_expr()
        .then(right.operand().ops, Op::Binary(op))
        .retype()
}

macro_rules! operators {
    ($($host:ty, [$($generics:tt)*] ($value:ty);)*) => {$(
        impl<$($generics)* R: Operand<$value>> ops::Add<R> for $host
        where
            $value: Additive,
        {
            type Output = Expr<$value>;
            fn add(self, other: R) -> Expr<$value> {
                binary(self, other, BinaryOp::Add)
            }
        }
        impl<$($generics)* R: Operand<$value>> ops::Sub<R> for $host
        where
            $value: Additive,
        {
            type Output = Expr<$value>;
            fn sub(self, other: R) -> Expr<$value> {
                binary(self, other, BinaryOp::Sub)
            }
        }
        impl<$($generics)* R: Operand<$value>> ops::Mul<R> for $host
        where
            $value: Multiplicative,
        {
            type Output = Expr<$value>;
            fn mul(self, other: R) -> Expr<$value> {
                binary(self, other, BinaryOp::Mul)
            }
        }
        impl<$($generics)* R: Operand<$value>> ops::Div<R> for $host
        where
            $value: Multiplicative,
        {
            type Output = Expr<$value>;
            fn div(self, other: R) -> Expr<$value> {
                binary(self, other, BinaryOp::Div)
            }
        }
        impl<$($generics)* R: Operand<$value>> ops::Rem<R> for $host
        where
            $value: Integral,
        {
            type Output = Expr<$value>;
            fn rem(self, other: R) -> Expr<$value> {
                binary(self, other, BinaryOp::Rem)
            }
        }
        impl<$($generics)* R: Operand<$value>> ops::BitAnd<R> for $host
        where
            $value: Logical,
        {
            type Output = Expr<$value>;
            fn bitand(self, other: R) -> Expr<$value> {
                binary(self, other, BinaryOp::And)
            }
        }
        impl<$($generics)* R: Operand<$value>> ops::BitOr<R> for $host
        where
            $value: Logical,
        {
            type Output = Expr<$value>;
            fn bitor(self, other: R) -> Expr<$value> {
                binary(self, other, BinaryOp::Or)
            }
        }
        impl<$($generics)*> ops::Neg for $host
        where
            $value: Additive,
        {
            type Output = Expr<$value>;
            fn neg(self) -> Expr<$value> {
                self.into_expr().push(Op::Unary(UnaryOp::Neg))
            }
        }
        impl<$($generics)*> ops::Not for $host
        where
            $value: Logical,
        {
            type Output = Expr<$value>;
            fn not(self) -> Expr<$value> {
                self.into_expr().push(Op::Unary(UnaryOp::Not))
            }
        }
    )*};
}

operators! {
    Expr<T>, [T: Value,] (T);
    Field<V, D, O>, [V: Valued, D, O,] (V::Expr);
    Local<T>, [T: Value,] (T);
    Param<T>, [T: Value,] (T);
    Binder<T>, [T: Value,] (T);
}

// An index is an int; `Index` has no type parameter to carry it.
impl<R: Operand<Int>> ops::Add<R> for Index {
    type Output = Expr<Int>;
    fn add(self, other: R) -> Expr<Int> {
        binary(self, other, BinaryOp::Add)
    }
}
impl<R: Operand<Int>> ops::Sub<R> for Index {
    type Output = Expr<Int>;
    fn sub(self, other: R) -> Expr<Int> {
        binary(self, other, BinaryOp::Sub)
    }
}
impl<R: Operand<Int>> ops::Mul<R> for Index {
    type Output = Expr<Int>;
    fn mul(self, other: R) -> Expr<Int> {
        binary(self, other, BinaryOp::Mul)
    }
}

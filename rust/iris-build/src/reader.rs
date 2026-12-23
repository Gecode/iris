//! Readers: scalars, matrices and the fluent field statement.
use crate::expr::{BigInt, Bool, Float, Int, IntoExpr, Op, Operand, Str, Value};
use crate::field::{Field, Index, Origin, Valued};
use crate::scope::{Context, Scope};
use crate::state::{Kind, Level, Opaque, Shared, Token};
use crate::text::quoted;
use gecode_iris_core::CallSite;
use gecode_iris_core::handle::{
    D0, D1, D2, D3, D4, D5, D6, D7, D8, Depth, DynDepth, Leaf, Matrix, Presence,
};
use std::marker::PhantomData;
use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};

/// How many arrays a reader adds to the depth of its field.
pub trait Raise {
    type Apply<D: Depth>: Depth;
}

impl Raise for D0 {
    type Apply<D: Depth> = D;
}
impl Raise for DynDepth {
    type Apply<D: Depth> = DynDepth;
}
macro_rules! raise {
    ($($depth:ty => $less:ty),*) => {$(
        impl Raise for $depth {
            type Apply<D: Depth> = <<$less as Raise>::Apply<D> as Depth>::Next;
        }
    )*};
}
raise!(D1 => D0, D2 => D1, D3 => D2, D4 => D3, D5 => D4, D6 => D5, D7 => D6, D8 => D7);

/// A reader written without a closure: a scalar, a matrix, `raw`, `chars`
/// or a named reader.
pub trait Reads {
    /// The value type of the field it reads.
    type Value: Valued;
    /// The arrays it adds to the field's depth.
    type Arrays: Raise;
    #[doc(hidden)]
    fn tokens(self) -> Opaque;
}

/// A scalar reader, such as `int`, `0..<n` or `one of "a" | "b"`.
#[derive(Debug, Clone)]
pub struct Scalar<V> {
    pub(crate) tokens: Vec<Token>,
    marker: PhantomData<fn() -> V>,
}

impl<V> Scalar<V> {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            marker: PhantomData,
        }
    }

    fn text(text: impl Into<String>) -> Self {
        Self::new(vec![Token::Text(text.into())])
    }

    fn then(mut self, text: &str, expr: Vec<Op>, level: Level) -> Self {
        self.tokens.push(Token::Text(text.into()));
        self.tokens.push(Token::Expr(expr, level));
        self
    }
}

impl<V: Valued> Reads for Scalar<V> {
    type Value = V;
    type Arrays = D0;
    fn tokens(self) -> Opaque {
        Opaque(self.tokens)
    }
}

/// `int`.
pub fn int() -> Scalar<Int> {
    Scalar::text("int")
}

/// `float`.
pub fn float() -> Scalar<Float> {
    Scalar::text("float")
}

/// `bigint`.
pub fn bigint() -> Scalar<BigInt> {
    Scalar::text("bigint")
}

/// `word`.
pub fn word() -> Scalar<Str> {
    Scalar::text("word")
}

/// `rest`: the rest of the line.
pub fn rest() -> Scalar<Str> {
    Scalar::text("rest")
}

/// `decimal places p`: an exact decimal, stored as an int in units of
/// `10^-p`.
pub fn decimal(places: u32) -> Decimal {
    Decimal(Scalar::text(format!("decimal places {places}")))
}

/// A decimal reader, with an optional bound.
#[derive(Debug, Clone)]
pub struct Decimal(Scalar<Int>);

impl Decimal {
    fn bound(self, operator: &str, limit: impl Operand<Int>) -> Scalar<Int> {
        self.0
            .then(&format!(" {operator} "), limit.operand().ops, Level::Sum)
    }

    /// `decimal places p < x`.
    pub fn lt(self, limit: impl Operand<Int>) -> Scalar<Int> {
        self.bound("<", limit)
    }

    /// `decimal places p <= x`.
    pub fn le(self, limit: impl Operand<Int>) -> Scalar<Int> {
        self.bound("<=", limit)
    }

    /// `decimal places p > x`.
    pub fn gt(self, limit: impl Operand<Int>) -> Scalar<Int> {
        self.bound(">", limit)
    }

    /// `decimal places p >= x`.
    pub fn ge(self, limit: impl Operand<Int>) -> Scalar<Int> {
        self.bound(">=", limit)
    }

    /// `decimal places p in a..b`, or `in a..<b` for a half-open range.
    pub fn within(self, range: impl IntoRange) -> Scalar<Int> {
        let range = range.into_range();
        let (Some(low), Some(high)) = (range.low, range.high) else {
            panic!("`within` takes a range with both bounds");
        };
        let mut scalar = self.0.then(" in ", low, Level::Sum);
        scalar.tokens.push(Token::Text(range.operator.into()));
        scalar.tokens.push(Token::Expr(high, Level::Sum));
        scalar
    }

    /// The decimal reader without a bound.
    pub fn unbounded(self) -> Scalar<Int> {
        self.0
    }
}

impl Reads for Decimal {
    type Value = Int;
    type Arrays = D0;
    fn tokens(self) -> Opaque {
        Opaque(self.0.tokens)
    }
}

/// A numeric range, written as a Rust range over int expressions.
pub struct NumericRange {
    low: Option<Vec<Op>>,
    high: Option<Vec<Op>>,
    operator: &'static str,
}

/// Rust ranges over `T` expressions as Iris ranges: `a..b` is `a..<b`,
/// `a..=b` is `a..b`, `a..` is `a..`, `..b` is `..<b` and `..=b` is `..b`.
pub trait IntoRange<T: Value = Int> {
    fn into_range(self) -> NumericRange;
}

impl<T: Value, A: Operand<T>> IntoRange<T> for Range<A> {
    fn into_range(self) -> NumericRange {
        NumericRange {
            low: Some(self.start.operand().ops),
            high: Some(self.end.operand().ops),
            operator: "..<",
        }
    }
}

impl<T: Value, A: Operand<T>> IntoRange<T> for RangeInclusive<A> {
    fn into_range(self) -> NumericRange {
        let (start, end) = self.into_inner();
        NumericRange {
            low: Some(start.operand().ops),
            high: Some(end.operand().ops),
            operator: "..",
        }
    }
}

impl<T: Value, A: Operand<T>> IntoRange<T> for RangeFrom<A> {
    fn into_range(self) -> NumericRange {
        NumericRange {
            low: Some(self.start.operand().ops),
            high: None,
            operator: "..",
        }
    }
}

impl<T: Value, A: Operand<T>> IntoRange<T> for RangeTo<A> {
    fn into_range(self) -> NumericRange {
        NumericRange {
            low: None,
            high: Some(self.end.operand().ops),
            operator: "..<",
        }
    }
}

impl<T: Value, A: Operand<T>> IntoRange<T> for RangeToInclusive<A> {
    fn into_range(self) -> NumericRange {
        NumericRange {
            low: None,
            high: Some(self.end.operand().ops),
            operator: "..",
        }
    }
}

impl NumericRange {
    fn tokens(self) -> Vec<Token> {
        let mut tokens = Vec::new();
        if let Some(low) = self.low {
            tokens.push(Token::Expr(low, Level::Sum));
        }
        tokens.push(Token::Text(self.operator.into()));
        if let Some(high) = self.high {
            tokens.push(Token::Expr(high, Level::Sum));
        }
        tokens
    }
}

/// An int reader restricted to a range: `range(0..n)` prints `0..<n`.
pub fn range(range: impl IntoRange) -> Scalar<Int> {
    Scalar::new(range.into_range().tokens())
}

/// A float reader restricted to a range: `float_range(lit(-1.5)..=lit(1.5))`
/// prints `-1.5..1.5`.
pub fn float_range(range: impl IntoRange<Float>) -> Scalar<Float> {
    Scalar::new(range.into_range().tokens())
}

/// A bigint reader restricted to a range: `bigint_range(big(1)..)` prints
/// `1n..`.
pub fn bigint_range(range: impl IntoRange<BigInt>) -> Scalar<BigInt> {
    Scalar::new(range.into_range().tokens())
}

impl Scalar<Int> {
    /// `subtract k`: the value read less `k`.
    pub fn subtract(self, k: impl Operand<Int>) -> Self {
        self.then(" subtract ", k.operand().ops, Level::Atom)
    }
}

fn labels(labels: &[&str]) -> String {
    labels
        .iter()
        .map(|label| quoted(label))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// `one of "a" | "b"`: one of the labels, as a string.
pub fn one_of(choices: &[&str]) -> Scalar<Str> {
    Scalar::text(format!("one of {}", labels(choices)))
}

impl Scalar<Str> {
    /// `... as indices from b`: the position of the label, counting from
    /// `b`. Applies to `one of`.
    pub fn as_indices_from(mut self, base: i64) -> Scalar<Int> {
        self.tokens
            .push(Token::Text(format!(" as indices from {base}")));
        Scalar::new(self.tokens)
    }
}

/// A packing of a matrix layout, named as Iris writes it: `LowerDiagonalByRows`
/// is `lower diagonal by rows`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packing {
    Full,
    LowerByRows,
    LowerByColumns,
    LowerDiagonalByRows,
    LowerDiagonalByColumns,
    UpperByRows,
    UpperByColumns,
    UpperDiagonalByRows,
    UpperDiagonalByColumns,
}

impl Packing {
    fn text(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::LowerByRows => "lower by rows",
            Self::LowerByColumns => "lower by columns",
            Self::LowerDiagonalByRows => "lower diagonal by rows",
            Self::LowerDiagonalByColumns => "lower diagonal by columns",
            Self::UpperByRows => "upper by rows",
            Self::UpperByColumns => "upper by columns",
            Self::UpperDiagonalByRows => "upper diagonal by rows",
            Self::UpperDiagonalByColumns => "upper diagonal by columns",
        }
    }
}

/// `layouts { "LABEL" => packing, ... }`: a label naming a matrix layout.
#[track_caller]
pub fn layouts(packings: &[(&str, Packing)]) -> Scalar<Str> {
    let site = std::panic::Location::caller();
    let mut tokens = vec![Token::Text("layouts".into()), Token::Open];
    for (label, packing) in packings {
        tokens.push(Token::Statement(site));
        tokens.push(Token::Text(format!(
            "{} => {}",
            quoted(label),
            packing.text()
        )));
    }
    tokens.push(Token::Close);
    Scalar::new(tokens)
}

/// `matrix[rows, columns] scalar`.
pub fn matrix<V>(
    rows: impl Operand<Int>,
    columns: impl Operand<Int>,
    cell: Scalar<V>,
) -> MatrixReader<V> {
    let mut tokens = vec![
        Token::Text("matrix[".into()),
        Token::Expr(rows.operand().ops, Level::Expr),
        Token::Text(", ".into()),
        Token::Expr(columns.operand().ops, Level::Expr),
        Token::Text("] ".into()),
    ];
    tokens.extend(cell.tokens);
    MatrixReader {
        tokens,
        marker: PhantomData,
    }
}

/// A matrix reader, with its layout.
#[derive(Debug, Clone)]
pub struct MatrixReader<V> {
    tokens: Vec<Token>,
    marker: PhantomData<fn() -> V>,
}

impl<V> MatrixReader<V> {
    /// `strict`: each row on its own line.
    pub fn strict(mut self) -> Self {
        self.tokens.push(Token::Text(" strict".into()));
        self
    }

    /// `wrapped`: rows across lines.
    pub fn wrapped(mut self) -> Self {
        self.tokens.push(Token::Text(" wrapped".into()));
        self
    }

    /// `layout path`: the packing that a `layouts` field names.
    pub fn layout(mut self, path: impl IntoExpr) -> Self {
        self.tokens.push(Token::Text(" layout ".into()));
        self.tokens
            .push(Token::Expr(path.into_expr().ops, Level::Atom));
        self
    }
}

impl<V> Reads for MatrixReader<V>
where
    Matrix<V>: Valued,
{
    type Value = Matrix<V>;
    type Arrays = D0;
    fn tokens(self) -> Opaque {
        Opaque(self.tokens)
    }
}

/// `raw`: the line as it is.
pub fn raw() -> Scalar<Str> {
    Scalar::text("raw")
}

/// `chars`: the characters of a line.
pub fn chars() -> Chars<Str> {
    Chars(Scalar::text("chars"))
}

/// `chars "abc"`: the characters of a line, each one of `alphabet`.
pub fn chars_of(alphabet: &str) -> Chars<Str> {
    Chars(Scalar::text(format!("chars {}", quoted(alphabet))))
}

/// A `chars` reader: one element per character.
#[derive(Debug, Clone)]
pub struct Chars<V>(Scalar<V>);

impl Chars<Str> {
    /// `... as indices from b`: each character's position in the alphabet.
    pub fn as_indices_from(self, base: i64) -> Chars<Int> {
        Chars(self.0.as_indices_from(base))
    }
}

impl<V: Valued> Reads for Chars<V> {
    type Value = V;
    type Arrays = D1;
    fn tokens(self) -> Opaque {
        Opaque(self.0.tokens)
    }
}

/// A reader defined with `type NAME = reader`, used by its name.
pub struct NamedReader<V, A = D0> {
    name: &'static str,
    marker: PhantomData<fn() -> (V, A)>,
}

impl<V, A> Clone for NamedReader<V, A> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<V, A> Copy for NamedReader<V, A> {}

impl<V, A> NamedReader<V, A> {
    pub(crate) fn new(name: &'static str) -> Self {
        Self {
            name,
            marker: PhantomData,
        }
    }
}

impl<V> NamedReader<V, D0> {
    /// The named reader where a scalar is expected, as in a capture.
    pub fn scalar(self) -> Scalar<V> {
        Scalar::text(self.name)
    }
}

impl<V: Valued, A: Raise> Reads for NamedReader<V, A> {
    type Value = V;
    type Arrays = A;
    fn tokens(self) -> Opaque {
        Opaque(vec![Token::Text(self.name.into())])
    }
}

/// `ty(&named)`: a named reader, read in place.
pub fn ty<V, A>(named: &NamedReader<V, A>) -> NamedReader<V, A> {
    *named
}

/// What a finished reader produces: a field, nothing for `_`, or the
/// field being written for an inline reader.
pub trait Target {
    type Out<V, D, O>;
    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn finish<V: Leaf, D: Depth, O: Presence>(
        self,
        state: &mut crate::state::State,
        home: usize,
        opens: bool,
        site: CallSite,
    ) -> (Self::Out<V, D, O>, Option<usize>);
    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn inline(self, state: &mut crate::state::State, home: usize, site: CallSite) -> Inline;
}

/// A named field, `name: reader`.
pub struct Named(pub(crate) &'static str);

/// A discarded read, `_: reader`.
pub struct Discard;

/// A reader inside another one: an `if` arm, an `after` arm or a type.
#[derive(Clone)]
pub struct Inline {
    pub(crate) path: &'static [&'static str],
    pub(crate) origin: Origin,
    pub(crate) record: usize,
}

impl Target for Named {
    type Out<V, D, O> = Field<V, D, O>;
    #[allow(private_interfaces)]
    fn finish<V: Leaf, D: Depth, O: Presence>(
        self,
        state: &mut crate::state::State,
        home: usize,
        opens: bool,
        site: CallSite,
    ) -> (Field<V, D, O>, Option<usize>) {
        let (inline, own) = self.define(state, home, opens, site);
        let parent = state.scopes[home].record;
        let field = state.returned(parent, inline.path, inline.origin, site);
        (field, own)
    }
    #[allow(private_interfaces)]
    fn inline(self, state: &mut crate::state::State, home: usize, site: CallSite) -> Inline {
        self.define(state, home, true, site).0
    }
}

impl Named {
    /// Define the field in the record of `home`, and the record it opens:
    /// an inline target that a reader finishes later.
    fn define(
        self,
        state: &mut crate::state::State,
        home: usize,
        opens: bool,
        site: CallSite,
    ) -> (Inline, Option<usize>) {
        let definition = state.define(home, Some(self.0), Kind::Field, site);
        let parent = state.scopes[home].record;
        let own = opens.then(|| state.record(parent, self.0));
        state.definitions[definition].own = own;
        let inline = Inline {
            path: state.path(parent, self.0),
            origin: state.origin(definition),
            record: own.unwrap_or(parent),
        };
        (inline, own)
    }
}

impl Target for Discard {
    type Out<V, D, O> = ();
    #[allow(private_interfaces)]
    fn finish<V: Leaf, D: Depth, O: Presence>(
        self,
        state: &mut crate::state::State,
        home: usize,
        opens: bool,
        _: CallSite,
    ) -> ((), Option<usize>) {
        let parent = state.scopes[home].record;
        ((), opens.then(|| state.record(parent, "_")))
    }
    #[allow(private_interfaces)]
    fn inline(self, state: &mut crate::state::State, home: usize, _: CallSite) -> Inline {
        let parent = state.scopes[home].record;
        Inline {
            path: &[],
            origin: Origin::Declared(&[]),
            record: state.record(parent, "_"),
        }
    }
}

impl Target for Inline {
    type Out<V, D, O> = Field<V, D, O>;
    #[allow(private_interfaces)]
    fn finish<V: Leaf, D: Depth, O: Presence>(
        self,
        state: &mut crate::state::State,
        _: usize,
        opens: bool,
        site: CallSite,
    ) -> (Field<V, D, O>, Option<usize>) {
        let field = state.returned(self.record, self.path, self.origin, site);
        (field, opens.then_some(self.record))
    }
    #[allow(private_interfaces)]
    fn inline(self, _: &mut crate::state::State, _: usize, _: CallSite) -> Inline {
        self
    }
}

/// A field statement being written, left to right: `name:`, then prefixes
/// such as `[n]` and `line`, then the reader that finishes it. `D` and `O`
/// are the depth and presence of the field so far.
#[must_use = "a reader needs its final part, such as `.read(int())`"]
pub struct Read<D, O, T: Target> {
    pub(crate) state: Shared,
    /// The scope that names handles in this statement.
    pub(crate) scope: usize,
    /// The scope that receives the field.
    pub(crate) home: usize,
    pub(crate) reader: u32,
    pub(crate) site: CallSite,
    pub(crate) target: Option<T>,
    pub(crate) marker: PhantomData<fn() -> (D, O)>,
}

/// A finished reader: its output, the record it opens, and where the body
/// of that record continues.
struct Finished<X> {
    out: X,
    record: Option<usize>,
    state: Shared,
    scope: usize,
    site: CallSite,
}

impl<D, O, T: Target> Drop for Read<D, O, T> {
    fn drop(&mut self) {
        if self.target.is_some() {
            let mut state = self.state.borrow_mut();
            state.finish_reader(self.reader);
            state.issue(
                crate::BuildErrorKind::Scope,
                "this reader was left without its final part",
                self.site,
            );
        }
    }
}

impl<D: Depth, O: Presence, T: Target> Read<D, O, T> {
    fn push(&self, tokens: impl IntoIterator<Item = Token>) {
        let mut state = self.state.borrow_mut();
        let scope = self.scope;
        let site = self.site;
        for token in tokens {
            let token = match token {
                Token::Expr(ops, level) => Token::Expr(state.resolve(scope, ops, site), level),
                other => other,
            };
            state.tokens.push(token);
        }
    }

    fn raise<E>(mut self) -> Read<E, O, T> {
        Read {
            state: self.state.clone(),
            scope: self.scope,
            home: self.home,
            reader: self.reader,
            site: self.site,
            target: self.target.take(),
            marker: PhantomData,
        }
    }

    fn prefix<E>(self, tokens: Vec<Token>) -> Read<E, O, T> {
        self.push(tokens);
        self.raise()
    }

    /// `[n] reader`: exactly `n` elements.
    pub fn each(self, count: impl Operand<Int>) -> Read<D::Next, O, T> {
        self.prefix(vec![
            Token::Text("[".into()),
            Token::Expr(count.operand().ops, Level::Expr),
            Token::Text("] ".into()),
        ])
    }

    /// `[n as i] reader`: exactly `n` elements, with the index `i` in
    /// reach of the element reader.
    pub fn each_as(self, count: impl Operand<Int>) -> (Read<D::Next, O, T>, Index) {
        self.push(vec![
            Token::Text("[".into()),
            Token::Expr(count.operand().ops, Level::Expr),
            Token::Text(" as ".into()),
        ]);
        let index = {
            let mut state = self.state.borrow_mut();
            let record = state.scopes[self.scope].record;
            let scope = state.scope(self.scope, record);
            let definition = state.define(scope, None, Kind::Index, self.site);
            (scope, state.origin(definition))
        };
        let mut read = self.raise::<D::Next>();
        read.scope = index.0;
        read.push(vec![
            Token::Expr(vec![Op::Ref(index.1)], Level::Atom),
            Token::Text("] ".into()),
        ]);
        (read, Index { origin: index.1 })
    }

    /// `[range] reader`: as many elements as the range allows.
    pub fn count(self, range: impl IntoRange) -> Read<D::Next, O, T> {
        let mut tokens = vec![Token::Text("[".into())];
        tokens.extend(range.into_range().tokens());
        tokens.push(Token::Text("] ".into()));
        self.prefix(tokens)
    }

    /// `[] reader`: elements until the reader no longer applies.
    pub fn open(self) -> Read<D::Next, O, T> {
        self.prefix(vec![Token::Text("[] ".into())])
    }

    /// `[until blank] reader`.
    pub fn until_blank(self) -> Read<D::Next, O, T> {
        self.prefix(vec![Token::Text("[until blank] ".into())])
    }

    /// `[until blank or eof] reader`.
    pub fn until_blank_or_eof(self) -> Read<D::Next, O, T> {
        self.prefix(vec![Token::Text("[until blank or eof] ".into())])
    }

    /// `[until "END"] scalar`: scalars up to a sentinel token.
    pub fn until(self, sentinel: &str) -> Read<D::Next, O, T> {
        self.prefix(vec![Token::Text(format!("[until {}] ", quoted(sentinel)))])
    }

    /// `[until -1] scalar`: scalars up to a sentinel number.
    pub fn until_number(self, sentinel: i64) -> Read<D::Next, O, T> {
        self.prefix(vec![Token::Text(format!("[until {sentinel}] "))])
    }

    /// `[until 0n] scalar`, with a bigint sentinel given by its digits.
    pub fn until_bigint(self, sentinel: &str) -> Read<D::Next, O, T> {
        self.prefix(vec![
            Token::Text("[until ".into()),
            Token::Expr(crate::expr::big(sentinel).ops, Level::Expr),
            Token::Text("] ".into()),
        ])
    }

    /// `line reader`: the reader reads one whole line.
    pub fn line(self) -> Self {
        self.push([Token::Text("line ".into())]);
        self
    }

    fn finish<V: Leaf>(mut self, opens: bool) -> Finished<T::Out<V, D, O>> {
        let target = self.target.take().expect("a reader finishes once");
        let state = self.state.clone();
        let mut borrowed = state.borrow_mut();
        borrowed.finish_reader(self.reader);
        let (out, record) = target.finish::<V, D, O>(&mut borrowed, self.home, opens, self.site);
        drop(borrowed);
        Finished {
            out,
            record,
            state,
            scope: self.scope,
            site: self.site,
        }
    }

    /// Finish with a reader written without a closure: a scalar, a matrix,
    /// `raw`, `chars` or a named reader.
    pub fn read<R: Reads>(self, reader: R) -> T::Out<R::Value, <R::Arrays as Raise>::Apply<D>, O> {
        self.push(reader.tokens().0);
        self.raise::<<R::Arrays as Raise>::Apply<D>>()
            .finish(false)
            .out
    }

    fn scoped<R, E: Depth, P: Presence>(
        self,
        open: Vec<Token>,
        slot: bool,
        body: impl FnOnce(&Scope<E, P>) -> R,
    ) -> (T::Out<crate::expr::Record, D, O>, R) {
        self.push(open);
        let pattern = slot.then(|| {
            let mut state = self.state.borrow_mut();
            let slot = state.slot();
            state.tokens.push(Token::Slot(slot));
            slot
        });
        let Finished {
            out,
            record,
            state,
            scope,
            site,
        } = self.finish(true);
        let record = record.expect("a block opens a record");
        let result = Scope::<E, P>::enter(&state, scope, record, Context { pattern, site }, body);
        (out, result)
    }

    /// `{ ... }`: a block of statements, one record.
    pub fn block<R>(
        self,
        body: impl FnOnce(&Scope<D, O>) -> R,
    ) -> (T::Out<crate::expr::Record, D, O>, R) {
        let (out, result) = self.scoped(Vec::new(), false, |scope: &Scope<D, O>| {
            scope.open_block();
            let result = body(scope);
            scope.close_block();
            result
        });
        (out, result)
    }

    /// `line "pattern"`: one line matched against a pattern, whose captures
    /// are the fields of the record. Give the pattern with
    /// [`Scope::pattern`] in `body`.
    pub fn pattern<R>(
        self,
        body: impl FnOnce(&Scope<D, O>) -> R,
    ) -> (T::Out<crate::expr::Record, D, O>, R) {
        self.scoped(vec![Token::Text("line ".into())], true, body)
    }

    /// `keyed n by NAME from b line { ... }`: `n` rows, placed by the key
    /// field `by` counting from `base`.
    pub fn keyed<R>(
        self,
        count: impl Operand<Int>,
        by: &str,
        base: i64,
        body: impl FnOnce(&Scope<D::Next, O>) -> R,
    ) -> (T::Out<crate::expr::Record, D::Next, O>, R) {
        let by = crate::scope::checked_name(&mut self.state.borrow_mut(), by, self.site);
        let open = vec![
            Token::Text("keyed ".into()),
            Token::Expr(count.operand().ops, Level::Atom),
            Token::Text(format!(" by {by} from {base} line")),
        ];
        self.raise::<D::Next>()
            .scoped(open, false, |scope: &Scope<D::Next, O>| {
                scope.open_block();
                let result = body(scope);
                scope.close_block();
                result
            })
    }

    /// `choice { ... }`: the first branch that matches. Its fields belong
    /// to the branch, so they are [`Maybe`](gecode_iris_core::handle::Maybe).
    pub fn choice<R>(
        self,
        body: impl FnOnce(&crate::scope::Choice<D>) -> R,
    ) -> (T::Out<crate::expr::Record, D, O>, R) {
        self.push([Token::Text("choice".into())]);
        let Finished {
            out,
            record,
            state,
            scope,
            site,
        } = self.finish(true);
        let record = record.expect("a choice opens a record");
        let result = crate::scope::Choice::<D>::enter(&state, scope, record, site, body);
        (out, result)
    }

    /// `if cond then A else B`. Each arm finishes the same field, and
    /// returns its handle as that arm reads it.
    pub fn if_<A, B>(
        mut self,
        condition: impl Operand<Bool>,
        then: impl FnOnce(Read<D, O, Inline>) -> A,
        otherwise: impl FnOnce(Read<D, O, Inline>) -> B,
    ) -> (A, B) {
        self.push(vec![
            Token::Text("if ".into()),
            Token::Expr(condition.operand().ops, Level::Expr),
            Token::Text(" then ".into()),
        ]);
        let target = self.target.take().expect("a reader finishes once");
        let (state, scope, site) = (self.state.clone(), self.scope, self.site);
        let inline = {
            let mut borrowed = state.borrow_mut();
            borrowed.finish_reader(self.reader);
            target.inline(&mut borrowed, self.home, site)
        };
        let branch = |inline: Inline| {
            let reader = state.borrow_mut().begin_reader(site, scope);
            Read {
                state: state.clone(),
                scope,
                home: scope,
                reader,
                site,
                target: Some(inline),
                marker: PhantomData,
            }
        };
        let a = then(branch(inline.clone()));
        state.borrow_mut().tokens.push(Token::Text(" else ".into()));
        let b = otherwise(branch(inline));
        (a, b)
    }
}

impl<D, O, T: Target> Read<D, O, T> {
    pub(crate) fn begin(
        state: &Shared,
        scope: usize,
        target: T,
        site: CallSite,
        text: String,
    ) -> Self {
        let reader = {
            let mut borrowed = state.borrow_mut();
            borrowed.check_open(scope, site);
            let reader = borrowed.begin_reader(site, scope);
            borrowed.tokens.push(Token::Statement(site));
            borrowed.tokens.push(Token::Text(text));
            reader
        };
        Self {
            state: state.clone(),
            scope,
            home: scope,
            reader,
            site,
            target: Some(target),
            marker: PhantomData,
        }
    }
}

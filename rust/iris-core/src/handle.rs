//! Typed access to record data through result paths.
//!
//! A [`Handle`] names one field of the result by its path from the root
//! record, such as `jobs.steps.duration`, and fixes its host type. Arrays on
//! the path are crossed implicitly, as a projection crosses them. The marker
//! types here say which host type: a value type ([`Int`], [`BigInt`],
//! [`Float`], [`Bool`], [`Str`], [`Matrix`], [`Record`] or [`Dyn`]), a depth
//! ([`D0`] to [`D8`], or [`DynDepth`]) that counts the arrays crossed, and a
//! presence ([`Required`] or [`Maybe`]).
//!
//! | Depth | View |
//! |---|---|
//! | [`D0`] | The value type's view: `i64`, `&BigInt`, `f64`, `bool`, `&str`, a [`record::Matrix`](crate::record::Matrix) or a [`RecordRef`] |
//! | [`D1`] | A [`Column`] of those views |
//! | [`D2`] to [`D8`] | [`Rows`] whose rows have one depth less |
//! | [`DynDepth`] | [`Values`], one level at a time |
//!
//! [`Maybe`] wraps the view of every position that can be absent, the whole
//! value included, in an `Option`. Nothing is copied: every view borrows the
//! columns of the data. A handle is checked against the data's schema before
//! any view is made, so a handle of another reader spec is an error rather
//! than a wrong value. Through a variant, a handle fits when its value type
//! and depth agree with every arm that has the field; where the selected arm
//! lacks it, the field is absent, so only a [`Maybe`] handle reads it. Arms
//! that give the field different value types or depths take a dynamic
//! handle, of value type [`Dyn`] or depth [`DynDepth`].
use crate::record::{Column as Storage, RecordRef, Schema};
use crate::value::{AccessError, Data};
use gecode_iris_sema::BigInt as BigIntValue;
use std::{fmt, marker::PhantomData};

mod narrow;
pub use narrow::{FixedDepth, Integer, Narrow, NarrowHandle, NarrowingError, narrow};

/// Integer leaves, and exact decimals in their stored units.
#[derive(Debug, Clone, Copy)]
pub enum Int {}
/// Exact integer leaves of any size.
#[derive(Debug, Clone, Copy)]
pub enum BigInt {}
/// Floating point leaves.
#[derive(Debug, Clone, Copy)]
pub enum Float {}
/// Boolean leaves.
#[derive(Debug, Clone, Copy)]
pub enum Bool {}
/// String leaves.
#[derive(Debug, Clone, Copy)]
pub enum Str {}
/// Records and variants, read as a [`RecordRef`].
#[derive(Debug, Clone, Copy)]
pub enum Record {}
/// Values of any type, read as a [`RecordRef`].
#[derive(Debug, Clone, Copy)]
pub enum Dyn {}
/// Matrices of `C` cells, where `C` is [`Int`], [`Float`] or [`BigInt`].
#[derive(Debug, Clone, Copy)]
pub struct Matrix<C>(PhantomData<fn() -> C>);

/// A field that always has a value after a successful read.
#[derive(Debug, Clone, Copy)]
pub enum Required {}
/// A field that can be absent.
#[derive(Debug, Clone, Copy)]
pub enum Maybe {}

/// A value type and its view of one value.
pub trait Leaf: 'static {
    type View<'a>;
    /// Whether values of `schema` have this value type.
    fn accepts(schema: &Schema) -> bool;
    fn view(value: RecordRef<'_>) -> Result<Self::View<'_>, AccessError>;
}

macro_rules! leaves {
    ($($marker:ty => $view:ty, $accessor:ident, [$($schema:tt)*];)*) => {$(
        impl Leaf for $marker {
            type View<'a> = $view;
            fn accepts(schema: &Schema) -> bool {
                matches!(schema, $($schema)*)
            }
            fn view<'a>(value: RecordRef<'a>) -> Result<$view, AccessError> {
                value.$accessor()
            }
        }
    )*};
}

leaves! {
    Int => i64, as_int, [Schema::Int | Schema::Decimal { .. }];
    BigInt => &'a BigIntValue, as_bigint, [Schema::BigInt];
    Float => f64, as_float, [Schema::Float];
    Bool => bool, as_bool, [Schema::Bool];
    Str => &'a str, as_str, [Schema::String];
}

impl Leaf for Record {
    type View<'a> = RecordRef<'a>;
    fn accepts(schema: &Schema) -> bool {
        matches!(schema, Schema::Record(_) | Schema::Variant(_))
    }
    fn view(value: RecordRef<'_>) -> Result<RecordRef<'_>, AccessError> {
        Ok(value)
    }
}

impl Leaf for Dyn {
    type View<'a> = RecordRef<'a>;
    fn accepts(_: &Schema) -> bool {
        true
    }
    fn view(value: RecordRef<'_>) -> Result<RecordRef<'_>, AccessError> {
        Ok(value)
    }
}

macro_rules! matrices {
    ($($cell:ty => $view:ty, $accessor:ident, [$($schema:tt)*];)*) => {$(
        impl Leaf for Matrix<$cell> {
            type View<'a> = $view;
            fn accepts(schema: &Schema) -> bool {
                matches!(schema, Schema::Matrix(cell) if matches!(**cell, $($schema)*))
            }
            fn view<'a>(value: RecordRef<'a>) -> Result<$view, AccessError> {
                value.$accessor()
            }
        }
    )*};
}

matrices! {
    Int => crate::record::IntMatrix<'a>, as_int_matrix, [Schema::Int | Schema::Decimal { .. }];
    Float => crate::record::FloatMatrix<'a>, as_float_matrix, [Schema::Float];
    BigInt => crate::record::BigIntMatrix<'a>, as_bigint_matrix, [Schema::BigInt];
}

/// A value type whose arrays store their leaves contiguously, so that a
/// [`Column`] of them can be one slice.
pub trait Contiguous: Leaf {
    type Element;
    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn slice(storage: &Storage, range: std::ops::Range<usize>) -> Option<&[Self::Element]>;
}

macro_rules! contiguous {
    ($($marker:ty => $element:ty, $variant:ident;)*) => {$(
        impl Contiguous for $marker {
            type Element = $element;
            #[allow(private_interfaces)]
            fn slice(storage: &Storage, range: std::ops::Range<usize>) -> Option<&[$element]> {
                match storage {
                    Storage::$variant(values) => Some(&values[range]),
                    _ => None,
                }
            }
        }
    )*};
}

contiguous! {
    Int => i64, Int;
    BigInt => BigIntValue, BigInt;
    Float => f64, Float;
    Bool => bool, Bool;
    Str => String, String;
}

/// Where a path leads from one value: to nothing, to the next array to
/// cross, or to its value.
#[derive(Debug, Clone, Copy)]
enum Step<'a> {
    Absent,
    /// An array, and the rest of the path below each of its elements.
    Array(Positions<'a>),
    Value(RecordRef<'a>),
}

/// Follow `path` from `value` up to the next array, through records,
/// selected variant arms and optional values. A field that the selected arm
/// lacks, or an absent optional value, makes the position absent.
///
/// `in_arm` says whether `value` is already below an arm of a variant, as
/// the elements of an array inside an arm are.
fn walk<'a>(
    mut value: RecordRef<'a>,
    mut path: &'a [&'a str],
    mut in_arm: bool,
) -> Result<Step<'a>, AccessError> {
    // Below an arm of a variant, a field that the arm's records lack is
    // absent, as the schema check allows, and so is one below a value that
    // is a record only in another arm.
    loop {
        match value.schema() {
            Schema::Optional(_) => match value.optional()? {
                Some(present) => value = present,
                None => return Ok(Step::Absent),
            },
            Schema::Array(_) => {
                return Ok(Step::Array(Positions {
                    array: value,
                    path,
                    in_arm,
                }));
            }
            _ => {
                let Some((name, rest)) = path.split_first() else {
                    return Ok(Step::Value(value));
                };
                in_arm |= matches!(value.schema(), Schema::Variant(_));
                value = match value.field(name) {
                    Ok(field) => field,
                    Err(AccessError::UnselectedArm(_)) => return Ok(Step::Absent),
                    Err(AccessError::UnknownEntry(_) | AccessError::ExpectedRecord) if in_arm => {
                        return Ok(Step::Absent);
                    }
                    Err(error) => return Err(error),
                };
                path = rest;
            }
        }
    }
}

/// Push the schemas at the end of `path` below `schema`, each with the
/// number of arrays the path crosses to it: one for each arm of a variant
/// that has the next field. Below an arm, a field that the arm lacks, as
/// when a check leaves only other arms, or one below a value that is not a
/// record, reaches nothing and is absent. The variants on the path enter
/// only the arms with the tags `own`, outermost first, and every arm once
/// `own` is used up.
fn reach<'a>(
    schema: &'a Schema,
    path: &[&str],
    own: &[&str],
    (arrays, in_arm): (usize, bool),
    leaves: &mut Vec<(&'a Schema, usize)>,
) -> Result<(), AccessError> {
    match schema {
        Schema::Optional(inner) => reach(inner, path, own, (arrays, in_arm), leaves),
        Schema::Array(element) => reach(element, path, own, (arrays + 1, in_arm), leaves),
        _ => {
            let Some((name, rest)) = path.split_first() else {
                leaves.push((schema, arrays));
                return Ok(());
            };
            match schema {
                Schema::Record(fields) => match fields.iter().find(|field| field.name == *name) {
                    Some(field) => reach(&field.schema, rest, own, (arrays, in_arm), leaves),
                    None if in_arm => Ok(()),
                    None => Err(AccessError::UnknownEntry((*name).into())),
                },
                Schema::Variant(arms) => {
                    let (tag, own) = match own.split_first() {
                        Some((tag, inner)) => (Some(*tag), inner),
                        None => (None, own),
                    };
                    let fields = arms
                        .iter()
                        .filter(|arm| tag.is_none_or(|tag| arm.tag == tag))
                        .filter_map(|arm| arm.fields.iter().find(|field| field.name == *name));
                    for field in fields {
                        reach(&field.schema, rest, own, (arrays, true), leaves)?;
                    }
                    Ok(())
                }
                _ if in_arm => Ok(()),
                _ => Err(AccessError::ExpectedRecord),
            }
        }
    }
}

/// Whether a position can be absent, and the host type that says so.
pub trait Presence: 'static {
    type Wrap<T>;
    /// `true` for [`Required`].
    const REQUIRED: bool;
    fn present<T>(view: T) -> Self::Wrap<T>;
    fn absent<T>() -> Result<Self::Wrap<T>, AccessError>;
}

impl Presence for Required {
    type Wrap<T> = T;
    const REQUIRED: bool = true;
    fn present<T>(view: T) -> T {
        view
    }
    fn absent<T>() -> Result<T, AccessError> {
        Err(AccessError::Absent)
    }
}

impl Presence for Maybe {
    type Wrap<T> = Option<T>;
    const REQUIRED: bool = false;
    fn present<T>(view: T) -> Option<T> {
        Some(view)
    }
    fn absent<T>() -> Result<Option<T>, AccessError> {
        Ok(None)
    }
}

/// The number of arrays a handle's path crosses, as a type.
///
/// Depths form a closed set: [`D8`]`::Next` is [`DynDepth`], which is its own
/// successor, so no type grows with the depth of a reader spec.
pub trait Depth: 'static {
    type Next: Depth;
    /// The number of levels, or `None` for [`DynDepth`].
    const LEVELS: Option<usize>;
    /// The view of the positions a path reaches at this depth.
    type View<'a, V: Leaf, O: Presence>;
    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn view<V: Leaf, O: Presence>(step: Step<'_>) -> Result<Self::View<'_, V, O>, AccessError>;
}

/// No array.
#[derive(Debug, Clone, Copy)]
pub enum D0 {}
/// One array.
#[derive(Debug, Clone, Copy)]
pub enum D1 {}
/// Two nested arrays.
#[derive(Debug, Clone, Copy)]
pub enum D2 {}
#[derive(Debug, Clone, Copy)]
pub enum D3 {}
#[derive(Debug, Clone, Copy)]
pub enum D4 {}
#[derive(Debug, Clone, Copy)]
pub enum D5 {}
#[derive(Debug, Clone, Copy)]
pub enum D6 {}
#[derive(Debug, Clone, Copy)]
pub enum D7 {}
#[derive(Debug, Clone, Copy)]
pub enum D8 {}
/// More than eight arrays, or a number known only at run time.
#[derive(Debug, Clone, Copy)]
pub enum DynDepth {}

impl Depth for D0 {
    type Next = D1;
    const LEVELS: Option<usize> = Some(0);
    type View<'a, V: Leaf, O: Presence> = O::Wrap<V::View<'a>>;
    #[allow(private_interfaces)]
    fn view<V: Leaf, O: Presence>(step: Step<'_>) -> Result<Self::View<'_, V, O>, AccessError> {
        match step {
            Step::Absent => O::absent(),
            Step::Array(..) => Err(AccessError::ExpectedScalar),
            Step::Value(value) => V::view(value).map(O::present),
        }
    }
}

impl Depth for D1 {
    type Next = D2;
    const LEVELS: Option<usize> = Some(1);
    type View<'a, V: Leaf, O: Presence> = O::Wrap<Column<'a, V, O>>;
    #[allow(private_interfaces)]
    fn view<V: Leaf, O: Presence>(step: Step<'_>) -> Result<Self::View<'_, V, O>, AccessError> {
        match step {
            Step::Absent => O::absent(),
            Step::Array(positions) => Ok(O::present(Column::new(positions))),
            Step::Value(_) => Err(AccessError::ExpectedArray),
        }
    }
}

macro_rules! array_depths {
    ($($depth:ident $row:ident $next:ident $levels:literal;)*) => {$(
        impl Depth for $depth {
            type Next = $next;
            const LEVELS: Option<usize> = Some($levels);
            type View<'a, V: Leaf, O: Presence> = O::Wrap<Rows<'a, V, $row, O>>;
            #[allow(private_interfaces)]
            fn view<V: Leaf, O: Presence>(
                step: Step<'_>,
            ) -> Result<Self::View<'_, V, O>, AccessError> {
                match step {
                    Step::Absent => O::absent(),
                    Step::Array(positions) => Ok(O::present(Rows::new(positions))),
                    Step::Value(_) => Err(AccessError::ExpectedArray),
                }
            }
        }
    )*};
}

array_depths! {
    D2 D1 D3 2;
    D3 D2 D4 3;
    D4 D3 D5 4;
    D5 D4 D6 5;
    D6 D5 D7 6;
    D7 D6 D8 7;
    D8 D7 DynDepth 8;
}

impl Depth for DynDepth {
    type Next = DynDepth;
    const LEVELS: Option<usize> = None;
    type View<'a, V: Leaf, O: Presence> = Values<'a, V>;
    #[allow(private_interfaces)]
    fn view<V: Leaf, O: Presence>(step: Step<'_>) -> Result<Values<'_, V>, AccessError> {
        Ok(Values {
            step,
            marker: PhantomData,
        })
    }
}

/// The positions below one array: its elements, each followed along the rest
/// of a path.
#[derive(Debug, Clone, Copy)]
struct Positions<'a> {
    array: RecordRef<'a>,
    path: &'a [&'a str],
    /// Whether the array is below an arm of a variant, so that a field its
    /// elements lack is absent.
    in_arm: bool,
}

impl<'a> Positions<'a> {
    fn len(self) -> usize {
        self.array.len().expect("a walk stops at an array")
    }

    fn step(self, index: usize) -> Option<Step<'a>> {
        let element = self.array.index(index).ok()?;
        let step = walk(element, self.path, self.in_arm);
        Some(step.expect("the handle's path was checked against the schema"))
    }
}

/// One array of a handle's values, of value type `V`.
pub struct Column<'a, V, O> {
    positions: Positions<'a>,
    marker: Marker<(V, O)>,
}

impl<V, O> Clone for Column<'_, V, O> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<V, O> Copy for Column<'_, V, O> {}

impl<'a, V: Leaf, O: Presence> Column<'a, V, O> {
    fn new(positions: Positions<'a>) -> Self {
        Self {
            positions,
            marker: PhantomData,
        }
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The value at `index`, or `None` when it is out of bounds.
    pub fn get(&self, index: usize) -> Option<O::Wrap<V::View<'a>>> {
        let step = self.positions.step(index)?;
        Some(D0::view::<V, O>(step).expect("the handle's type was checked against the schema"))
    }

    /// The values in order. The iterator borrows the data, not this column,
    /// so it can outlive the column.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = O::Wrap<V::View<'a>>> + use<'a, V, O> {
        let column = *self;
        (0..self.len()).map(move |index| column.get(index).expect("the index is below the length"))
    }

    /// The values as one slice, when the array holds required scalars
    /// directly.
    pub fn as_slice(&self) -> Option<&'a [V::Element]>
    where
        V: Contiguous,
    {
        if !self.positions.path.is_empty() || !O::REQUIRED {
            return None;
        }
        let (storage, range) = self.positions.array.elements()?;
        V::slice(storage, range)
    }
}

/// The path below the array and the values.
impl<'a, V: Leaf, O: Presence> fmt::Debug for Column<'a, V, O>
where
    O::Wrap<V::View<'a>>: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Column")
            .field("path", &self.positions.path)
            .field("values", &Entries(|| self.iter()))
            .finish()
    }
}

/// The items of the iterator that a function makes, as a list.
struct Entries<F>(F);

impl<I: Iterator<Item: fmt::Debug>, F: Fn() -> I> fmt::Debug for Entries<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries((self.0)()).finish()
    }
}

/// The types of a view, which it neither owns nor borrows.
type Marker<T> = PhantomData<fn() -> T>;

/// An array of rows, each of depth `R`.
pub struct Rows<'a, V, R, O> {
    positions: Positions<'a>,
    marker: Marker<(V, R, O)>,
}

impl<V, R, O> Clone for Rows<'_, V, R, O> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<V, R, O> Copy for Rows<'_, V, R, O> {}

impl<'a, V: Leaf, R: Depth, O: Presence> Rows<'a, V, R, O> {
    fn new(positions: Positions<'a>) -> Self {
        Self {
            positions,
            marker: PhantomData,
        }
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The row at `index`, or `None` when it is out of bounds.
    pub fn get(&self, index: usize) -> Option<R::View<'a, V, O>> {
        let step = self.positions.step(index)?;
        Some(R::view::<V, O>(step).expect("the handle's depth was checked against the schema"))
    }

    /// The row at `index`, panicking like slice indexing when it is out of
    /// bounds.
    pub fn row(&self, index: usize) -> R::View<'a, V, O> {
        let len = self.len();
        self.get(index).unwrap_or_else(|| {
            panic!("row index {index} is out of bounds for an array of {len} rows")
        })
    }

    /// The rows in order. The iterator borrows the data, not these rows, so
    /// it can outlive them.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = R::View<'a, V, O>> + use<'a, V, R, O> {
        let rows = *self;
        (0..self.len()).map(move |index| rows.row(index))
    }
}

/// The path below the array and the rows.
impl<'a, V: Leaf, R: Depth, O: Presence> fmt::Debug for Rows<'a, V, R, O>
where
    R::View<'a, V, O>: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rows")
            .field("path", &self.positions.path)
            .field("rows", &Entries(|| self.iter()))
            .finish()
    }
}

/// The positions of a handle whose depth is open, one level at a time.
pub struct Values<'a, V> {
    step: Step<'a>,
    marker: PhantomData<fn() -> V>,
}

impl<V> Clone for Values<'_, V> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<V> Copy for Values<'_, V> {}

impl<'a, V: Leaf> Values<'a, V> {
    /// Whether nothing is at this position.
    pub fn is_absent(&self) -> bool {
        matches!(self.step, Step::Absent)
    }

    /// The number of elements, when this position is an array.
    pub fn len(&self) -> Option<usize> {
        match self.step {
            Step::Array(positions) => positions.array.len().ok(),
            _ => None,
        }
    }

    /// Whether this position is an array without elements, when it is an
    /// array.
    pub fn is_empty(&self) -> Option<bool> {
        self.len().map(|len| len == 0)
    }

    /// Element `index` of this array, followed along the handle's path.
    pub fn get(&self, index: usize) -> Option<Self> {
        let Step::Array(positions) = self.step else {
            return None;
        };
        let step = positions.step(index)?;
        Some(Self {
            step,
            marker: PhantomData,
        })
    }

    /// The value at this position, when it is one.
    pub fn value(&self) -> Option<V::View<'a>> {
        match self.step {
            Step::Value(value) => Some(
                V::view(value).expect("the handle's value type was checked against the schema"),
            ),
            _ => None,
        }
    }
}

impl<V> fmt::Debug for Values<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Values").field(&self.step).finish()
    }
}

/// A key into [`Data`] that fixes the host type of the field it names.
pub trait Handle: Copy {
    type View<'a>;
    /// The field names from the root record to the field.
    fn path(self) -> &'static [&'static str];
    fn view(self, data: &Data) -> Result<Self::View<'_>, AccessError>;
}

/// The view of the field at `path` as value type `V`, depth `D` and
/// presence `O`, after checking that the data's schema has that field with
/// that value type and depth.
pub fn view<'a, V: Leaf, D: Depth, O: Presence>(
    data: &'a Data,
    path: &'a [&'a str],
) -> Result<D::View<'a, V, O>, AccessError> {
    let record = data.record().ok_or(AccessError::ExpectedRecord)?;
    fits::<V, D>(record.schema(), path, &[])?;
    D::view::<V, O>(walk(record.root(), path, false)?)
}

/// Check a handle of value type `V`, depth `D` and presence `O` against
/// the field at `path` of `schema`, before any data: what [`view`] checks,
/// and for [`Required`] that every successful read gives the field a value
/// at each of its positions ([`AccessError::Absent`] otherwise).
///
/// `own` has the tags of the choice arms that define the field, outermost
/// first, when the handle comes from a statement in them: its value type and
/// depth are then those of its own arm, whatever other arms give the field.
/// [`view`] reads such a handle only when every arm agrees. With no tags, the
/// handle must fit every arm.
pub fn check<V: Leaf, D: Depth, O: Presence>(
    schema: &Schema,
    path: &[&str],
    own: &[&str],
) -> Result<(), AccessError> {
    fits::<V, D>(schema, path, own)?;
    if O::REQUIRED && !always_present(schema, path) {
        return Err(AccessError::Absent);
    }
    Ok(())
}

/// Whether the field at `path` of `schema` has value type `V` and depth `D`,
/// in every arm of a variant that has it, or in the arms with the tags `own`.
fn fits<V: Leaf, D: Depth>(
    schema: &Schema,
    path: &[&str],
    own: &[&str],
) -> Result<(), AccessError> {
    let mut leaves = Vec::new();
    reach(schema, path, own, (0, false), &mut leaves)?;
    for (leaf, arrays) in leaves {
        if !V::accepts(leaf) {
            return Err(AccessError::ValueType);
        }
        if D::LEVELS.is_some_and(|levels| levels != arrays) {
            return Err(AccessError::Depth);
        }
    }
    Ok(())
}

/// Whether every successful read of a spec with `schema` gives the field at
/// `path` a value at each of its positions.
fn always_present(schema: &Schema, path: &[&str]) -> bool {
    let mut current = schema;
    let mut rest = path;
    loop {
        match current {
            Schema::Optional(_) => return false,
            Schema::Array(element) | Schema::Matrix(element) => current = element,
            Schema::Record(fields) => {
                let Some((first, tail)) = rest.split_first() else {
                    return true;
                };
                match fields.iter().find(|field| field.name == *first) {
                    Some(field) => {
                        current = &field.schema;
                        rest = tail;
                    }
                    None => return false,
                }
            }
            Schema::Variant(arms) => {
                let Some((first, tail)) = rest.split_first() else {
                    return true;
                };
                // Each arm must have the field and give the rest of the path.
                return !arms.is_empty()
                    && arms.iter().all(|arm| {
                        arm.fields
                            .iter()
                            .find(|field| field.name == *first)
                            .is_some_and(|field| always_present(&field.schema, tail))
                    });
            }
            _ => return rest.is_empty(),
        }
    }
}

impl Data {
    /// The field that `handle` names, with its host type.
    ///
    /// # Panics
    ///
    /// Panics when the data does not match the handle, which means the handle
    /// belongs to another reader spec. Use [`Data::try_get`] for a handle whose
    /// spec is not known.
    pub fn get<H: Handle>(&self, handle: H) -> H::View<'_> {
        self.try_get(handle).unwrap_or_else(|error| {
            panic!(
                "field '{}' does not match its handle: {error}; try_get reports this as an error",
                handle.path().join(".")
            )
        })
    }

    /// The field that `handle` names, or why the data does not match it.
    pub fn try_get<H: Handle>(&self, handle: H) -> Result<H::View<'_>, AccessError> {
        handle.view(self)
    }
}

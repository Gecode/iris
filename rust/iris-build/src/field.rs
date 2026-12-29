//! Handles: fields, locals, parameters, comprehension binders and indices.
use crate::expr::{Bool, Dyn, Float, Int, Record, Str, Value};
use gecode_iris_core::AccessError;
use gecode_iris_core::Data;
use gecode_iris_core::NarrowingError;
use gecode_iris_core::handle::{
    self, BigInt, Depth, DynDepth, FixedDepth, Integer, Leaf, Matrix, Maybe, Narrow, Presence,
    Required,
};
use std::collections::HashSet;
use std::fmt;
use std::marker::PhantomData;
use std::sync::Mutex;

/// A string that lives as long as the program, interned so that each
/// distinct name leaks once.
pub(crate) fn intern(text: &str) -> &'static str {
    static NAMES: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut names = NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let names = names.get_or_insert_with(HashSet::new);
    if let Some(name) = names.get(text) {
        return name;
    }
    let name: &'static str = Box::leak(text.into());
    names.insert(name);
    name
}

/// A path that lives as long as the program, interned like [`intern`].
pub(crate) fn intern_path(path: &[&str]) -> &'static [&'static str] {
    static PATHS: Mutex<Option<HashSet<&'static [&'static str]>>> = Mutex::new(None);
    let path: Vec<&'static str> = path.iter().map(|name| intern(name)).collect();
    let mut paths = PATHS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let paths = paths.get_or_insert_with(HashSet::new);
    if let Some(existing) = paths.get(path.as_slice()) {
        return existing;
    }
    let path: &'static [&'static str] = Box::leak(path.into_boxed_slice());
    paths.insert(path);
    path
}

/// Where a handle comes from: a definition of a builder, or a path written
/// out, as by a view or `iris!`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Origin {
    Definition { builder: u32, definition: u32 },
    Declared(&'static [&'static str]),
}

/// The value markers a field can have, with the value type of the field in
/// an expression: a matrix is indexed like an array of its cells.
pub trait Valued: Leaf {
    type Expr: Value;
}

macro_rules! valued {
    ($($marker:ty => $expr:ty),*) => {$(
        impl Valued for $marker {
            type Expr = $expr;
        }
    )*};
}
valued!(
    Int => Int, BigInt => BigInt, Float => Float, Bool => Bool, Str => Str,
    Record => Record, Dyn => Dyn, Matrix<Int> => Int, Matrix<Float> => Float,
    Matrix<BigInt> => BigInt
);

/// A field of the result, with the host type it is read as: value type `V`,
/// depth `D` (the arrays its path crosses) and presence `O`.
///
/// A builder returns fields for the statements it records; a view or
/// `iris!` writes them out with [`Field::declared`]. Either kind reads
/// [`Data`] through [`Data::get`], and an integer field narrows through
/// [`Data::narrow`].
///
/// This is the handle type of the data API. `gecode_iris` names it
/// `gecode_iris::handle::Field`, where generated views and `iris!` import
/// it, and `gecode_iris::build::Field`, the same type.
pub struct Field<V, D = handle::D0, O = Required> {
    pub(crate) path: &'static [&'static str],
    pub(crate) origin: Origin,
    marker: Marker<(V, D, O)>,
}

/// The types of a handle, which it neither owns nor borrows.
type Marker<T> = PhantomData<fn() -> T>;

impl<V, D, O> Clone for Field<V, D, O> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<V, D, O> Copy for Field<V, D, O> {}

impl<V, D, O> fmt::Debug for Field<V, D, O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Field({})", self.path.join("."))
    }
}

impl<V, D, O> PartialEq for Field<V, D, O> {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.origin == other.origin
    }
}
impl<V, D, O> Eq for Field<V, D, O> {}

impl<V, D, O> Field<V, D, O> {
    /// The field at `path`, written out. Generated views and `iris!` use
    /// this; a builder's fields come from its statements instead.
    pub const fn declared(path: &'static [&'static str]) -> Self {
        Self {
            path,
            origin: Origin::Declared(path),
            marker: PhantomData,
        }
    }

    pub(crate) fn new(path: &'static [&'static str], origin: Origin) -> Self {
        Self {
            path,
            origin,
            marker: PhantomData,
        }
    }

    pub(crate) fn retype<W, E, P>(self) -> Field<W, E, P> {
        Field::new(self.path, self.origin)
    }

    /// The field names from the root record to this field.
    pub fn path(&self) -> &'static [&'static str] {
        self.path
    }

    /// The same field, with its value type left to the data. Its view is a
    /// [`RecordRef`](gecode_iris_core::record::RecordRef), which reads a
    /// field whose choice arms give it different value types.
    pub fn dynamic(self) -> Field<Dyn, D, O> {
        self.retype()
    }

    /// The same field, with its depth left to the data. Its view is a
    /// [`Values`](handle::Values), which reads a field whose choice arms
    /// give it different depths.
    pub fn any_depth(self) -> Field<V, DynDepth, O> {
        self.retype()
    }
}

impl<V, D, O> Field<V, D, O> {
    /// The same field as possibly absent.
    pub fn maybe(self) -> Field<V, D, Maybe> {
        self.retype()
    }
}

impl<V: Leaf, D: Depth, O: Presence> handle::Handle for Field<V, D, O> {
    type View<'a> = D::View<'a, V, O>;

    fn path(self) -> &'static [&'static str] {
        self.path
    }

    fn view(self, data: &Data) -> Result<Self::View<'_>, AccessError> {
        handle::view::<V, D, O>(data, self.path)
    }
}

impl<V: Integer, D: FixedDepth, O: Presence> handle::NarrowHandle for Field<V, D, O> {
    type Owned<T> = D::Owned<T, O>;

    fn narrow<T: Narrow>(
        self,
        data: &Data,
    ) -> Result<Result<Self::Owned<T>, NarrowingError>, AccessError> {
        handle::narrow::<V, D, O, T>(data, self.path)
    }
}

/// A `let` binding: a value used in expressions and absent from the result.
pub struct Local<T> {
    pub(crate) origin: Origin,
    marker: PhantomData<fn() -> T>,
}

/// A parameter declared with `param`.
pub struct Param<T> {
    pub(crate) origin: Origin,
    marker: PhantomData<fn() -> T>,
}

/// The index of a counted array, as in `[n as i]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Index {
    pub(crate) origin: Origin,
}

/// The binder of a comprehension, such as `x` in `all(x in xs: x > 0)`.
pub struct Binder<T> {
    pub(crate) id: u32,
    /// The field the binder ranges over, when the domain is one field.
    pub(crate) domain: Option<Origin>,
    marker: PhantomData<fn() -> T>,
}

macro_rules! copy_handle {
    ($($name:ident),*) => {$(
        impl<T> Clone for $name<T> {
            fn clone(&self) -> Self {
                *self
            }
        }
        impl<T> Copy for $name<T> {}
        impl<T> fmt::Debug for $name<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($name))
            }
        }
    )*};
}
copy_handle!(Local, Param, Binder);

impl<T> Local<T> {
    pub(crate) fn new(origin: Origin) -> Self {
        Self {
            origin,
            marker: PhantomData,
        }
    }

    /// The local with its value type left to the reader spec.
    pub fn dynamic(self) -> Local<Dyn> {
        Local::new(self.origin)
    }
}

impl<T> Param<T> {
    pub(crate) fn new(origin: Origin) -> Self {
        Self {
            origin,
            marker: PhantomData,
        }
    }

    /// The parameter with its value type left to the reader spec.
    pub fn dynamic(self) -> Param<Dyn> {
        Param::new(self.origin)
    }
}

impl<T> Binder<T> {
    pub(crate) fn new(id: u32, domain: Option<Origin>) -> Self {
        Self {
            id,
            domain,
            marker: PhantomData,
        }
    }

    /// The binder with its value type left to the reader spec.
    pub fn dynamic(self) -> Binder<Dyn> {
        Binder::new(self.id, self.domain)
    }
}

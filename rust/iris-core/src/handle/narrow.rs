//! Checked narrowing: the integers a handle reaches, copied into an owned
//! nest of a fixed-width integer type, or the first one that does not fit.
use super::{
    BigInt, D0, D1, D2, D3, D4, D5, D6, D7, D8, Depth, Handle, Int, Leaf, Presence, Step, fits,
    walk,
};
use crate::error::{PathElement, display_path};
use crate::value::{AccessError, Data};
use gecode_iris_sema::BigInt as BigIntValue;
use std::fmt;

mod sealed {
    pub trait Sealed {}
}

/// A fixed-width integer type that integer values narrow to: `i8` to `i64`,
/// `u8` to `u64`, `isize` or `usize`.
pub trait Narrow: sealed::Sealed + Sized + 'static {
    /// The type's name, such as `"i32"`.
    const NAME: &'static str;
    /// The least value of the type.
    const MIN: i128;
    /// The greatest value of the type.
    const MAX: i128;
    #[doc(hidden)]
    fn from_wide(value: i128) -> Option<Self>;
}

macro_rules! targets {
    ($($target:ident),*) => {$(
        impl sealed::Sealed for $target {}
        impl Narrow for $target {
            const NAME: &'static str = stringify!($target);
            // Every target has at most 64 bits, so `i128` holds its range.
            const MIN: i128 = $target::MIN as i128;
            const MAX: i128 = $target::MAX as i128;
            fn from_wide(value: i128) -> Option<Self> {
                $target::try_from(value).ok()
            }
        }
    )*};
}
targets!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

/// An integer value type: [`Int`], which includes decimals in their stored
/// units, or [`BigInt`].
pub trait Integer: Leaf + sealed::Sealed {
    /// The value in `T`, or the exact value when it does not fit.
    #[doc(hidden)]
    fn narrow<T: Narrow>(view: Self::View<'_>) -> Result<T, BigIntValue>;
}

impl sealed::Sealed for Int {}
impl Integer for Int {
    fn narrow<T: Narrow>(value: i64) -> Result<T, BigIntValue> {
        T::from_wide(value.into()).ok_or_else(|| value.into())
    }
}

impl sealed::Sealed for BigInt {}
impl Integer for BigInt {
    fn narrow<T: Narrow>(value: &BigIntValue) -> Result<T, BigIntValue> {
        // A value beyond `i128` fits no target.
        value
            .as_str()
            .parse::<i128>()
            .ok()
            .and_then(T::from_wide)
            .ok_or_else(|| value.clone())
    }
}

/// A depth with a fixed number of arrays, [`D0`] to [`D8`], whose values
/// narrow to nested vectors.
pub trait FixedDepth: Depth + sealed::Sealed {
    /// The owned counterpart of [`Depth::View`] with leaves of type `T`:
    /// `T` at [`D0`], `Vec<T>` at [`D1`], `Vec<Vec<T>>` at [`D2`] and so on,
    /// with an `Option` wherever the view has one.
    type Owned<T, O: Presence>;
    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn narrow<V: Integer, T: Narrow, O: Presence>(
        step: Step<'_>,
        trail: &mut Trail<'_>,
    ) -> Result<Self::Owned<T, O>, Stop>;
}

impl sealed::Sealed for D0 {}
impl FixedDepth for D0 {
    type Owned<T, O: Presence> = O::Wrap<T>;
    #[allow(private_interfaces)]
    fn narrow<V: Integer, T: Narrow, O: Presence>(
        step: Step<'_>,
        trail: &mut Trail<'_>,
    ) -> Result<O::Wrap<T>, Stop> {
        match step {
            Step::Absent => O::absent().map_err(Stop::Access),
            Step::Array(..) => Err(Stop::Access(AccessError::ExpectedScalar)),
            Step::Value(value) => {
                let view = V::view(value).map_err(Stop::Access)?;
                V::narrow::<T>(view)
                    .map(O::present)
                    .map_err(|value| Stop::Misfit(trail.misfit::<T>(value)))
            }
        }
    }
}

macro_rules! fixed_depths {
    ($($depth:ident $row:ident;)*) => {$(
        impl sealed::Sealed for $depth {}
        impl FixedDepth for $depth {
            type Owned<T, O: Presence> = O::Wrap<Vec<<$row as FixedDepth>::Owned<T, O>>>;
            #[allow(private_interfaces)]
            fn narrow<V: Integer, T: Narrow, O: Presence>(
                step: Step<'_>,
                trail: &mut Trail<'_>,
            ) -> Result<Self::Owned<T, O>, Stop> {
                match step {
                    Step::Absent => O::absent().map_err(Stop::Access),
                    Step::Array(positions) => {
                        let consumed = trail.names.len() - positions.path.len();
                        let len = positions.len();
                        let mut rows = Vec::with_capacity(len);
                        for index in 0..len {
                            let step = positions.step(index).expect("the index is below the length");
                            trail.indices.push((consumed, index));
                            rows.push($row::narrow::<V, T, O>(step, trail)?);
                            trail.indices.pop();
                        }
                        Ok(O::present(rows))
                    }
                    Step::Value(_) => Err(Stop::Access(AccessError::ExpectedArray)),
                }
            }
        }
    )*};
}

fixed_depths! {
    D1 D0;
    D2 D1;
    D3 D2;
    D4 D3;
    D5 D4;
    D6 D5;
    D7 D6;
    D8 D7;
}

/// Where narrowing is: the handle's field names, and the array indices
/// crossed so far, each with the number of names before its array.
pub(crate) struct Trail<'a> {
    names: &'a [&'a str],
    indices: Vec<(usize, usize)>,
}

impl Trail<'_> {
    /// The path from the root to the current position.
    fn path(&self) -> Vec<PathElement> {
        let mut path = Vec::with_capacity(self.names.len() + self.indices.len());
        let mut names = self.names.iter();
        let mut pushed = 0;
        for &(consumed, index) in &self.indices {
            for name in names.by_ref().take(consumed - pushed) {
                path.push(PathElement::Field((*name).into()));
            }
            pushed = consumed;
            path.push(PathElement::Index(index));
        }
        path.extend(names.map(|name| PathElement::Field((*name).into())));
        path
    }

    fn misfit<T: Narrow>(&self, value: BigIntValue) -> NarrowingError {
        NarrowingError {
            path: self.path(),
            value,
            target: T::NAME,
            min: T::MIN,
            max: T::MAX,
        }
    }
}

/// Why narrowing stopped: a handle that does not match the data, or a value
/// that does not fit.
pub(crate) enum Stop {
    Access(AccessError),
    Misfit(NarrowingError),
}

/// A handle whose integer values narrow: a field of [`Int`] or [`BigInt`]
/// values at depth [`D0`] to [`D8`].
pub trait NarrowHandle: Handle {
    /// The owned values with leaves of type `T`, nested as the handle's view
    /// nests them.
    type Owned<T>;
    /// The values in `T`, the first value that does not fit, or why the
    /// data does not match the handle.
    #[doc(hidden)]
    fn narrow<T: Narrow>(
        self,
        data: &Data,
    ) -> Result<Result<Self::Owned<T>, NarrowingError>, AccessError>;
}

/// Narrow the integers of value type `V`, depth `D` and presence `O` at
/// `path` to `T`, after checking the handle against the data's schema as
/// [`view`](super::view) does: the owned values, or the first value in
/// document order that does not fit.
pub fn narrow<V: Integer, D: FixedDepth, O: Presence, T: Narrow>(
    data: &Data,
    path: &[&str],
) -> Result<Result<D::Owned<T, O>, NarrowingError>, AccessError> {
    let record = data.record();
    fits::<V, D>(record.schema(), path, &[])?;
    let mut trail = Trail {
        names: path,
        indices: Vec::new(),
    };
    match D::narrow::<V, T, O>(walk(record.root(), path, false)?, &mut trail) {
        Ok(owned) => Ok(Ok(owned)),
        Err(Stop::Misfit(error)) => Ok(Err(error)),
        Err(Stop::Access(error)) => Err(error),
    }
}

/// A checked conversion found an integer outside its target's range.
///
/// It names the first value in document order that does not fit, by its
/// path from the root of the read, with the exact value and the target's
/// range. The read itself stays valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NarrowingError {
    path: Vec<PathElement>,
    value: BigIntValue,
    target: &'static str,
    min: i128,
    max: i128,
}

impl NarrowingError {
    /// The path of the value, from the root of the read, as
    /// [`Error::path`](crate::Error::path) gives a failure's, which
    /// [`display_path`] writes as text.
    pub fn path(&self) -> &[PathElement] {
        &self.path
    }
    /// The value that does not fit, exactly.
    pub fn value(&self) -> &BigIntValue {
        &self.value
    }
    /// The target type, such as `"i32"`.
    pub fn target(&self) -> &'static str {
        self.target
    }
    /// The least value of the target.
    pub fn min(&self) -> i128 {
        self.min
    }
    /// The greatest value of the target.
    pub fn max(&self) -> i128 {
        self.max
    }
}

/// Digits a message shows at each end of a long integer.
const SHOWN_DIGITS: usize = 20;

/// `jobs[1].steps[0].duration: 3000000000 does not fit i32 (-2147483648 to
/// 2147483647)`. A value of more than 80 digits shows its first and last 20.
impl fmt::Display for NarrowingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = self.value.as_str();
        let digits = self.value.magnitude();
        write!(f, "{}: ", display_path(&self.path))?;
        if digits.len() <= 4 * SHOWN_DIGITS {
            f.write_str(text)?;
        } else {
            let sign = &text[..text.len() - digits.len()];
            write!(
                f,
                "{sign}{}…{} ({} digits)",
                &digits[..SHOWN_DIGITS],
                &digits[digits.len() - SHOWN_DIGITS..],
                digits.len()
            )?;
        }
        write!(
            f,
            " does not fit {} ({} to {})",
            self.target, self.min, self.max
        )
    }
}

impl std::error::Error for NarrowingError {}

impl Data {
    /// The integers that `handle` names, copied into `T`, nested and
    /// optional as [`Data::get`] returns them: `T` for a scalar, `Vec<T>`
    /// for an array, `Vec<Vec<T>>` for an array of arrays, with an `Option`
    /// for each position that can be absent. The target usually follows from
    /// the binding, as in `let durations: Vec<Vec<i32>> =
    /// data.narrow(view::jobs_steps_duration)?`; `data.narrow::<i32, _>(h)`
    /// names it otherwise. Only this copies: [`Data::get`] borrows.
    ///
    /// # Errors
    ///
    /// The first value in document order that does not fit `T`. The data
    /// stays valid.
    ///
    /// # Panics
    ///
    /// Panics when the data does not match the handle, as [`Data::get`] does.
    pub fn narrow<T: Narrow, H: NarrowHandle>(
        &self,
        handle: H,
    ) -> Result<H::Owned<T>, NarrowingError> {
        handle.narrow::<T>(self).unwrap_or_else(|error| {
            panic!(
                "field '{}' does not match its handle: {error}",
                handle.path().join(".")
            )
        })
    }
}

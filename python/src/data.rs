//! The root record of a result, and the copies of values into plain Python
//! objects.
use crate::{
    bulk::{self, PyColumn},
    error,
    limits::{self, PyCancellationToken},
    schema,
    view::{Cursor, Held, PyRecord, internal_error},
};
use gecode_iris::{
    AccessError, BigInt,
    record::{RecordRef, Schema},
};
use pyo3::{
    IntoPyObjectExt,
    exceptions::{PyKeyError, PyRuntimeError, PyTypeError},
    prelude::*,
    types::{PyDict, PyList},
};
use std::sync::Arc;

/// The data from one read: the root record of the reader spec's fields.
///
/// It is a `Record`, whose fields are attributes and mapping keys, with a
/// few methods of its own. A field with the name of one of them is reached
/// as `data["name"]`.
#[pyclass(name = "Data", module = "gecode_iris", frozen, extends = PyRecord)]
pub struct PyData;

#[pymethods]
impl PyData {
    /// The values that a path of field names reaches from the root, with one
    /// list for each array on the way: `data.project("jobs", "steps",
    /// "duration")` gives each job's durations.
    #[pyo3(signature = (*names))]
    fn project<'py>(slf: &Bound<'py, Self>, names: Vec<String>) -> PyResult<Bound<'py, PyAny>> {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let root = cursor(slf).value();
        // The core checks the whole path against the schema, even beneath
        // empty arrays, before anything is copied.
        root.project(&names)
            .map_err(|error| projection_error(&names, error))?;
        copy(slf.py(), root, &names)
    }

    /// The leaves that `names` reach from the root, gathered at once.
    #[pyo3(signature = (*names))]
    fn column(slf: &Bound<'_, Self>, names: Vec<String>) -> PyResult<PyColumn> {
        bulk::column(slf.py(), cursor(slf), names)
    }

    /// The root record as a `dict` from field name to value, in field order.
    fn to_dict<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        copy(slf.py(), cursor(slf).value(), &[])
    }

    /// The canonical JSON document, ending in a newline.
    fn to_json(slf: &Bound<'_, Self>) -> PyResult<String> {
        let data = cursor(slf).owner().data();
        let document = slf
            .py()
            .detach(|| data.to_json())
            .map_err(rendering_error)?;
        String::from_utf8(document).map_err(rendering_error)
    }

    /// The MiniZinc data text of the Specification's dzn section, within
    /// the work budget that continues from the read's and the cancellation
    /// token.
    #[pyo3(signature = (*, max_work = None, cancellation = None))]
    fn to_dzn(
        slf: &Bound<'_, Self>,
        max_work: Option<&Bound<'_, PyAny>>,
        cancellation: Option<PyRef<'_, PyCancellationToken>>,
    ) -> PyResult<String> {
        let options = limits::read_options(max_work, cancellation.as_deref())?;
        let data = cursor(slf).owner().data();
        let py = slf.py();
        py.detach(|| data.to_dzn_with_options(&options))
            .map_err(|failure| error::failure_to_err(py, failure, None, None))
    }

    /// The schema of the root record.
    #[getter]
    fn schema<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        schema::schema_object(slf.py(), cursor(slf).value().schema())
    }
}

impl PyData {
    /// The `Data` of a result, which always has a root record.
    pub fn new(py: Python<'_>, held: Held) -> PyResult<Bound<'_, Self>> {
        if held.data().record().is_none() {
            return Err(PyRuntimeError::new_err("a read result has no root record"));
        }
        let root = PyRecord {
            cursor: Cursor::root(Arc::new(held)),
        };
        Bound::new(py, PyClassInitializer::from(root).add_subclass(Self))
    }
}

fn cursor<'a>(data: &'a Bound<'_, PyData>) -> &'a Cursor {
    &data.as_super().get().cursor
}

/// A scalar as an `int`, `float`, `bool` or `str`, with a decimal as an
/// `int` in its stored units and a bigint as an exact `int`.
pub fn scalar<'py>(py: Python<'py>, value: RecordRef<'_>) -> PyResult<Bound<'py, PyAny>> {
    match value.schema() {
        Schema::Int | Schema::Decimal { .. } => value
            .as_int()
            .map_err(internal_error)?
            .into_bound_py_any(py),
        Schema::Float => value
            .as_float()
            .map_err(internal_error)?
            .into_bound_py_any(py),
        Schema::Bool => value
            .as_bool()
            .map_err(internal_error)?
            .into_bound_py_any(py),
        Schema::String => value
            .as_str()
            .map_err(internal_error)?
            .into_bound_py_any(py),
        Schema::BigInt => bigint(py, value.as_bigint().map_err(internal_error)?),
        _ => Err(internal_error(AccessError::ExpectedScalar)),
    }
}

/// The decimal digits that an `i64` always holds.
const CHUNK_DIGITS: usize = 18;

/// A bigint as an exact `int`.
///
/// Python limits the digits that `int` converts from text, by default to
/// 4300, so the digits are converted by halves instead, down to chunks that
/// an `i64` holds. Python multiplies long `int`s in subquadratic time, so
/// joining the halves keeps a long value fast too.
pub fn bigint<'py>(py: Python<'py>, value: &BigInt) -> PyResult<Bound<'py, PyAny>> {
    if let Ok(small) = i64::try_from(value) {
        return small.into_bound_py_any(py);
    }
    let magnitude = digits_int(py, value.magnitude(), &mut Vec::new())?;
    if value.is_negative() {
        magnitude.neg()
    } else {
        Ok(magnitude)
    }
}

/// The `int` of the decimal `digits`, as the high part times a power of ten
/// plus the low part, whose length is the largest `18 * 2**k` below that of
/// `digits`. `powers[k]` caches `10**(18 * 2**k)`.
fn digits_int<'py>(
    py: Python<'py>,
    digits: &str,
    powers: &mut Vec<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    if digits.len() <= CHUNK_DIGITS {
        let value: i64 = digits.parse().expect("at most 18 ASCII digits");
        return value.into_bound_py_any(py);
    }
    let mut k = 0;
    while CHUNK_DIGITS << (k + 1) < digits.len() {
        k += 1;
    }
    let (high, low) = digits.split_at(digits.len() - (CHUNK_DIGITS << k));
    let high = digits_int(py, high, powers)?;
    let low = digits_int(py, low, powers)?;
    while powers.len() <= k {
        let next = match powers.last() {
            Some(last) => last.mul(last)?,
            None => 10_i64.pow(18).into_bound_py_any(py)?,
        };
        powers.push(next);
    }
    high.mul(&powers[k])?.add(low)
}

/// Bigints as a list of exact `int`s.
fn bigint_list<'py>(py: Python<'py>, values: &[BigInt]) -> PyResult<Bound<'py, PyAny>> {
    let list = PyList::empty(py);
    for value in values {
        list.append(bigint(py, value)?)?;
    }
    Ok(list.into_any())
}

/// Copies what `names` reaches from `value`, with one list for each array
/// passed on the way, as the core's projection renders it. With no names this
/// copies `value` itself: a record or variant into a `dict`, an array into a
/// list and a scalar into an `int`, `bool` or `str`.
///
/// The containers still being filled live in a vector rather than in native
/// stack frames, so a value of any depth converts on any thread.
pub fn copy<'py, 'a>(
    py: Python<'py>,
    value: RecordRef<'a>,
    names: &'a [&'a str],
) -> PyResult<Bound<'py, PyAny>> {
    let mut open = match visit(py, None, value, names)? {
        Visit::Copied(object) => return Ok(object),
        Visit::Opened(container) => vec![container],
    };
    loop {
        let innermost = open
            .last_mut()
            .expect("the outermost container returns when filled");
        if let Some((key, child)) = innermost.children.next() {
            match visit(py, key, child, innermost.names)? {
                Visit::Copied(object) => innermost.insert(key, object)?,
                Visit::Opened(container) => open.push(container),
            }
            continue;
        }
        let filled = open.pop().expect("the loop just read it");
        match open.last() {
            Some(outer) => outer.insert(filled.key, filled.object)?,
            None => return Ok(filled.object),
        }
    }
}

/// A copied scalar, or an empty container for the copies of its children.
enum Visit<'py, 'a> {
    Copied(Bound<'py, PyAny>),
    Opened(Container<'py, 'a>),
}

/// A list or `dict` that receives copies of its children in order.
struct Container<'py, 'a> {
    object: Bound<'py, PyAny>,
    /// The field name under which the filled container enters its parent
    /// `dict`, or `None` for a list element.
    key: Option<&'a str>,
    children: Box<dyn Iterator<Item = (Option<&'a str>, RecordRef<'a>)> + 'a>,
    /// The projection path still to follow from each child.
    names: &'a [&'a str],
}

impl Container<'_, '_> {
    fn insert(&self, key: Option<&str>, object: Bound<'_, PyAny>) -> PyResult<()> {
        match key {
            Some(name) => self.object.set_item(name, object),
            None => self.object.cast::<PyList>()?.append(object),
        }
    }
}

/// Follows the projection path through records, then copies a scalar or a
/// matrix or opens the container for an array or a record.
fn visit<'py, 'a>(
    py: Python<'py>,
    key: Option<&'a str>,
    mut value: RecordRef<'a>,
    mut names: &'a [&'a str],
) -> PyResult<Visit<'py, 'a>> {
    loop {
        let schema = value.schema();
        if let Schema::Optional(_) = schema {
            match value.optional().map_err(internal_error)? {
                Some(present) => {
                    value = present;
                    continue;
                }
                None => return Ok(Visit::Copied(py.None().into_bound(py))),
            }
        }
        if let Schema::Array(_) = schema {
            let elements = value.iter().map_err(internal_error)?;
            return Ok(Visit::Opened(Container {
                object: PyList::empty(py).into_any(),
                key,
                children: Box::new(elements.map(|element| (None, element))),
                names,
            }));
        }
        if let Some((name, rest)) = names.split_first() {
            value = value.field(name).map_err(internal_error)?;
            names = rest;
            continue;
        }
        let copied = match schema {
            Schema::Record(_) | Schema::Variant(_) => {
                let object = PyDict::new(py);
                // A variant's tag precedes the fields of its selected arm.
                if let Schema::Variant(_) = schema {
                    object.set_item(TAG, &value.arm().map_err(internal_error)?.tag)?;
                }
                let fields = value.fields().map_err(internal_error)?;
                return Ok(Visit::Opened(Container {
                    object: object.into_any(),
                    key,
                    // An absent field has no key.
                    children: Box::new(
                        fields
                            .filter(|(_, value)| !absent(*value))
                            .map(|(field, value)| (Some(field.name.as_str()), value)),
                    ),
                    names: &[],
                }));
            }
            Schema::Matrix(element) => match **element {
                Schema::Float => {
                    let matrix = value.as_float_matrix().map_err(internal_error)?;
                    PyList::new(py, matrix.rows()).map(Bound::into_any)
                }
                Schema::BigInt => {
                    let matrix = value.as_bigint_matrix().map_err(internal_error)?;
                    let rows = PyList::empty(py);
                    for row in matrix.rows() {
                        rows.append(bigint_list(py, row)?)?;
                    }
                    Ok(rows.into_any())
                }
                _ => {
                    let matrix = value.as_int_matrix().map_err(internal_error)?;
                    PyList::new(py, matrix.rows()).map(Bound::into_any)
                }
            },
            Schema::Array(_) | Schema::Optional(_) => {
                unreachable!("arrays and optional values are handled above")
            }
            _ => scalar(py, value),
        };
        return copied.map(Visit::Copied);
    }
}

/// Whether `value` is an absent optional value.
fn absent(value: RecordRef<'_>) -> bool {
    matches!(value.optional(), Ok(None))
}

fn projection_error(names: &[&str], error: AccessError) -> PyErr {
    let message = format!("projection {}: {error}", names.join("."));
    match error {
        AccessError::UnknownEntry(name) => PyKeyError::new_err(name),
        // Only a variant of one arm has the same fields in every value.
        AccessError::VariantProjection(_) => PyKeyError::new_err(message),
        _ => PyTypeError::new_err(message),
    }
}

/// The key of a variant's tag in its `dict`.
const TAG: &str = "$tag";

fn rendering_error(error: impl std::fmt::Display) -> PyErr {
    PyRuntimeError::new_err(format!("cannot render data: {error}"))
}

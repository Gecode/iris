//! Bulk transfer: a column of leaves gathered from a result at once, its
//! copy into lists or numpy arrays, and checked narrowing of ints to
//! fixed-width integer types.
use crate::{
    data::bigint,
    view::{Cursor, path_text, path_tuple, present},
};
use gecode_iris::{
    BigInt, PathElement,
    record::{RecordRef, Schema},
};
use pyo3::{
    IntoPyObjectExt,
    exceptions::{PyKeyError, PyTypeError, PyValueError},
    prelude::*,
    sync::PyOnceLock,
    types::{PyByteArray, PyDict, PyList, PyString, PyTuple, PyType},
};

/// The leaves that a path of field names reaches, gathered in one pass.
///
/// The leaves are ints, decimals in their stored units, bigints, floats,
/// bools or strings, in the order of `project`. `offsets` splits them into
/// the arrays of each level below the outermost, as ranges, and `mask`
/// marks the present ones of an optional leaf. The column owns copies of
/// the leaves, not the result.
#[pyclass(name = "Column", module = "gecode_iris", frozen)]
pub struct PyColumn {
    names: Vec<String>,
    leaves: Leaves,
    places: Option<u8>,
    /// For each array level below the outermost, where the items of each
    /// array of that level start, followed by the number of items. The
    /// items of the last level are the leaves.
    offsets: Vec<Vec<usize>>,
    /// Whether each leaf is present, or `None` when all are.
    mask: Option<Vec<bool>>,
    /// The path from the root record to where the column starts.
    prefix: Vec<PathElement>,
    /// The steps from where the column starts to each leaf.
    segments: Vec<Segment>,
}

#[pymethods]
impl PyColumn {
    /// The field names given.
    #[getter]
    fn names<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, &self.names)
    }

    /// The leaves' type: `"int"`, `"bigint"`, `"float"`, `"bool"` or
    /// `"string"`.
    #[getter]
    fn kind(&self) -> &'static str {
        self.leaves.as_slice().kind()
    }

    /// The decimal places of exact decimal leaves, or `None`.
    #[getter]
    fn places(&self) -> Option<u8> {
        self.places
    }

    /// The number of array levels.
    #[getter]
    fn rank(&self) -> usize {
        self.offsets.len() + 1
    }

    /// For each array level below the outermost, the start of each array's
    /// items followed by their number, as in the dzn `_offsets` arrays.
    #[getter]
    fn offsets<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, &self.offsets)
    }

    /// The length of each level when the arrays of every level have one
    /// length, or `None` when some rows are ragged.
    #[getter]
    fn shape<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.rectangular_shape()
            .map(|shape| PyTuple::new(py, shape))
            .transpose()
    }

    /// The steps between consecutive items of each level, in leaves, for a
    /// rectangular column, or `None`.
    #[getter]
    fn strides<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        let Some(shape) = self.rectangular_shape() else {
            return Ok(None);
        };
        let mut strides = vec![1; shape.len()];
        for level in (0..shape.len() - 1).rev() {
            strides[level] = strides[level + 1] * shape[level + 1];
        }
        PyTuple::new(py, strides).map(Some)
    }

    /// Whether each leaf is present, or `None` when all are.
    #[getter]
    fn mask(&self) -> Option<Vec<bool>> {
        self.mask.clone()
    }

    /// The leaves in order, `None` for an absent one.
    #[getter]
    fn values<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        PyList::new(py, self.leaf_objects(py)?)
    }

    /// The number of items of the outermost array.
    fn __len__(&self) -> usize {
        self.offsets
            .first()
            .map_or(self.leaves.as_slice().len(), |bounds| bounds.len() - 1)
    }

    /// The leaves nested in one list for each array, as `project` gives them.
    fn to_list<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let mut items = self.leaf_objects(py)?;
        for bounds in self.offsets.iter().rev() {
            items = bounds
                .windows(2)
                .map(|range| Ok(PyList::new(py, &items[range[0]..range[1]])?.into_any()))
                .collect::<PyResult<_>>()?;
        }
        PyList::new(py, items)
    }

    /// The leaves as a numpy array of `shape`, or flat for a ragged column.
    ///
    /// `int64` holds ints and decimals, `float64` floats, `bool` bools,
    /// numpy's Unicode type strings and `object` bigints, unless `dtype`
    /// names an integer type to narrow ints or bigints to. `fill` replaces
    /// absent leaves, which raise `ValueError` without it.
    #[pyo3(signature = (dtype = None, *, fill = None))]
    pub fn to_numpy<'py>(
        &self,
        py: Python<'py>,
        dtype: Option<&Bound<'py, PyAny>>,
        fill: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let transfer = Transfer {
            leaves: self.leaves.as_slice(),
            mask: self.mask.as_deref(),
            shape: self.rectangular_shape(),
            paths: &Paths::Column(self),
        };
        transfer.to_numpy(py, dtype, fill)
    }

    fn __repr__(&self) -> String {
        format!(
            "<gecode_iris.Column {}: {} {} leaves>",
            self.names.join("."),
            self.leaves.as_slice().len(),
            self.kind()
        )
    }
}

impl PyColumn {
    fn rectangular_shape(&self) -> Option<Vec<usize>> {
        let mut shape = vec![self.__len__()];
        for bounds in &self.offsets {
            let mut lengths = bounds.windows(2).map(|range| range[1] - range[0]);
            let first = lengths.next().unwrap_or(0);
            if !lengths.all(|length| length == first) {
                return None;
            }
            shape.push(first);
        }
        Some(shape)
    }

    fn leaf_objects<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        let leaves = self.leaves.as_slice();
        (0..leaves.len())
            .map(|leaf| match &self.mask {
                Some(mask) if !mask[leaf] => Ok(py.None().into_bound(py)),
                _ => leaves.object(py, leaf),
            })
            .collect()
    }

    /// The path of `leaf` from the root record.
    fn leaf_path(&self, mut leaf: usize) -> Vec<PathElement> {
        let mut indices = Vec::with_capacity(self.offsets.len() + 1);
        for bounds in self.offsets.iter().rev() {
            let array = bounds.partition_point(|&start| start <= leaf) - 1;
            indices.push(leaf - bounds[array]);
            leaf = array;
        }
        indices.push(leaf);
        let mut path = self.prefix.clone();
        for segment in &self.segments {
            path.push(match segment {
                Segment::Field { name, .. } => PathElement::Field(name.clone()),
                Segment::Array => PathElement::Index(indices.pop().expect("one index per level")),
            });
        }
        path
    }
}

/// One step from where a column starts to its leaves: a field of a record
/// or of a variant's only arm, or every element of an array.
enum Segment {
    Field { position: usize, name: String },
    Array,
}

/// Gathers the column that `names` reach from the value at `cursor`.
pub fn column(py: Python<'_>, cursor: &Cursor, names: Vec<String>) -> PyResult<PyColumn> {
    let start = cursor.value();
    let (segments, leaf) = route(start.schema(), &names)?;
    let places = match leaf.required() {
        Schema::Decimal { places } => Some(*places),
        _ => None,
    };
    let (leaves, offsets, mask) = py.detach(|| gather(start, &segments, leaf.required()));
    Ok(PyColumn {
        names,
        leaves,
        places,
        offsets,
        mask,
        prefix: cursor.path(),
        segments,
    })
}

/// The segments from a value of `schema` to the leaves that `names` reach,
/// and the leaves' schema: the path's arrays and fields, and then any arrays
/// below the last name. Like a projection, the path passes through arrays,
/// records and variants of one arm; it ends at scalars, which may be
/// optional, beneath at least one array.
fn route<'a>(mut schema: &'a Schema, names: &[String]) -> PyResult<(Vec<Segment>, &'a Schema)> {
    let shown = names
        .iter()
        .map(|name| format!("{name:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut segments = Vec::new();
    let mut names = names.iter();
    loop {
        schema = match schema {
            Schema::Array(element) => {
                segments.push(Segment::Array);
                element
            }
            Schema::Record(_) | Schema::Variant(_) => {
                let Some(name) = names.next() else {
                    return Err(PyTypeError::new_err(format!(
                        "column({shown}): the path ends at a record; name a scalar field"
                    )));
                };
                let fields = match schema {
                    Schema::Record(fields) => fields,
                    Schema::Variant(arms) if arms.len() == 1 => &arms[0].fields,
                    _ => {
                        return Err(PyKeyError::new_err(format!(
                            "column({shown}): '{name}' cannot pass through a variant of several arms"
                        )));
                    }
                };
                let position = fields
                    .iter()
                    .position(|field| field.name == *name)
                    .ok_or_else(|| PyKeyError::new_err(name.clone()))?;
                segments.push(Segment::Field {
                    position,
                    name: name.clone(),
                });
                &fields[position].schema
            }
            Schema::Optional(_) | Schema::Matrix(_) if names.len() > 0 || !is_scalar(schema) => {
                return Err(PyTypeError::new_err(format!(
                    "column({shown}): an optional value or a matrix on the path has no column; \
                     use project"
                )));
            }
            leaf => {
                if let Some(name) = names.next() {
                    return Err(PyKeyError::new_err(name.clone()));
                }
                if !segments
                    .iter()
                    .any(|segment| matches!(segment, Segment::Array))
                {
                    return Err(PyTypeError::new_err(format!(
                        "column({shown}): the path passes no array; read the value instead"
                    )));
                }
                return Ok((segments, leaf));
            }
        };
    }
}

/// Whether `schema` is a scalar or an optional scalar.
fn is_scalar(schema: &Schema) -> bool {
    !matches!(
        schema.required(),
        Schema::Array(_) | Schema::Matrix(_) | Schema::Record(_) | Schema::Variant(_)
    )
}

/// The leaves, the offsets of each level below the outermost and the
/// presence mask of the values that `segments` reach from `start`.
fn gather(
    start: RecordRef<'_>,
    segments: &[Segment],
    leaf: &Schema,
) -> (Leaves, Vec<Vec<usize>>, Option<Vec<bool>>) {
    let mut values = vec![start];
    let mut offsets = Vec::new();
    let mut outermost = true;
    for segment in segments {
        match segment {
            Segment::Field { position, .. } => {
                for value in &mut values {
                    *value = value
                        .fields()
                        .ok()
                        .and_then(|mut fields| fields.nth(*position))
                        .expect("the route checked the field")
                        .1;
                }
            }
            Segment::Array => {
                let mut elements = Vec::new();
                let mut bounds = vec![0];
                for value in &values {
                    elements.extend(value.iter().expect("the route checked the array"));
                    bounds.push(elements.len());
                }
                if !outermost {
                    offsets.push(bounds);
                }
                outermost = false;
                values = elements;
            }
        }
    }
    let present: Vec<Option<RecordRef<'_>>> = values.into_iter().map(present).collect();
    let mask = present
        .iter()
        .any(Option::is_none)
        .then(|| present.iter().map(Option::is_some).collect());
    (Leaves::gather(leaf, &present), offsets, mask)
}

/// Owned leaves of one type.
enum Leaves {
    Int(Vec<i64>),
    BigInt(Vec<BigInt>),
    Float(Vec<f64>),
    Bool(Vec<bool>),
    String(Vec<String>),
}

impl Leaves {
    /// The leaves of scalar type `leaf`, with a placeholder for each absent
    /// one.
    fn gather(leaf: &Schema, values: &[Option<RecordRef<'_>>]) -> Self {
        fn each<T>(
            values: &[Option<RecordRef<'_>>],
            placeholder: impl Fn() -> T,
            read: impl Fn(RecordRef<'_>) -> T,
        ) -> Vec<T> {
            values
                .iter()
                .map(|value| value.map_or_else(&placeholder, &read))
                .collect()
        }
        let typed = "leaves have the leaf schema";
        match leaf {
            Schema::Int | Schema::Decimal { .. } => {
                Self::Int(each(values, i64::default, |value| {
                    value.as_int().expect(typed)
                }))
            }
            Schema::BigInt => Self::BigInt(each(values, BigInt::zero, |value| {
                value.as_bigint().expect(typed).clone()
            })),
            Schema::Float => Self::Float(each(values, f64::default, |value| {
                value.as_float().expect(typed)
            })),
            Schema::Bool => Self::Bool(each(values, bool::default, |value| {
                value.as_bool().expect(typed)
            })),
            Schema::String => Self::String(each(values, String::new, |value| {
                value.as_str().expect(typed).to_owned()
            })),
            _ => unreachable!("the route ends at a scalar"),
        }
    }

    fn as_slice(&self) -> LeafSlice<'_> {
        match self {
            Self::Int(values) => LeafSlice::Int(values),
            Self::BigInt(values) => LeafSlice::BigInt(values),
            Self::Float(values) => LeafSlice::Float(values),
            Self::Bool(values) => LeafSlice::Bool(values),
            Self::String(values) => LeafSlice::String(values),
        }
    }
}

/// Borrowed leaves of one type: those of a column or the cells of a matrix.
#[derive(Clone, Copy)]
pub enum LeafSlice<'a> {
    Int(&'a [i64]),
    BigInt(&'a [BigInt]),
    Float(&'a [f64]),
    Bool(&'a [bool]),
    String(&'a [String]),
}

impl LeafSlice<'_> {
    fn len(self) -> usize {
        match self {
            Self::Int(values) => values.len(),
            Self::BigInt(values) => values.len(),
            Self::Float(values) => values.len(),
            Self::Bool(values) => values.len(),
            Self::String(values) => values.len(),
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Self::Int(_) => "int",
            Self::BigInt(_) => "bigint",
            Self::Float(_) => "float",
            Self::Bool(_) => "bool",
            Self::String(_) => "string",
        }
    }

    fn object(self, py: Python<'_>, leaf: usize) -> PyResult<Bound<'_, PyAny>> {
        match self {
            Self::Int(values) => values[leaf].into_bound_py_any(py),
            Self::BigInt(values) => bigint(py, &values[leaf]),
            Self::Float(values) => values[leaf].into_bound_py_any(py),
            Self::Bool(values) => values[leaf].into_bound_py_any(py),
            Self::String(values) => values[leaf].as_str().into_bound_py_any(py),
        }
    }

    /// The decimal text of integer leaf `leaf`, taken from the stored value
    /// rather than from Python's `str`, which refuses long ints.
    fn integer_text(self, leaf: usize) -> String {
        match self {
            Self::Int(values) => values[leaf].to_string(),
            Self::BigInt(values) => values[leaf].as_str().to_owned(),
            _ => unreachable!("only integer leaves narrow"),
        }
    }

    /// Integer leaf `leaf` as an `i128`, or `None` for a bigint beyond it or
    /// a leaf of another type.
    fn integer(self, leaf: usize) -> Option<i128> {
        match self {
            Self::Int(values) => Some(i128::from(values[leaf])),
            Self::BigInt(values) => values[leaf].as_str().parse().ok(),
            _ => None,
        }
    }
}

/// Where leaves come from, which names the path of each.
pub enum Paths<'a> {
    Column(&'a PyColumn),
    /// The cells of a matrix with this many columns, at `prefix`.
    Matrix {
        prefix: Vec<PathElement>,
        columns: usize,
    },
}

impl Paths<'_> {
    fn path(&self, leaf: usize) -> Vec<PathElement> {
        match self {
            Self::Column(column) => column.leaf_path(leaf),
            Self::Matrix { prefix, columns } => {
                let mut path = prefix.clone();
                path.push(PathElement::Index(leaf / columns));
                path.push(PathElement::Index(leaf % columns));
                path
            }
        }
    }
}

/// Leaves on their way into a numpy array.
pub struct Transfer<'a> {
    pub leaves: LeafSlice<'a>,
    /// Whether each leaf is present, or `None` when all are.
    pub mask: Option<&'a [bool]>,
    /// The shape of the array, or `None` for a flat one.
    pub shape: Option<Vec<usize>>,
    pub paths: &'a Paths<'a>,
}

/// How leaves become the elements of a numpy array.
enum Conversion {
    Integers(Target),
    Floats,
    Bools,
    /// Python objects: exact ints for bigints.
    Objects,
    Strings,
}

impl Transfer<'_> {
    /// The numpy array. Fixed-width elements are copied once into a
    /// `bytearray` that the array then uses; objects and strings go through
    /// a list.
    pub fn to_numpy<'py>(
        &self,
        py: Python<'py>,
        dtype: Option<&Bound<'py, PyAny>>,
        fill: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let numpy = py.import("numpy")?;
        let conversion = self.conversion(py, dtype)?;
        if let (Some(leaf), None) = (self.first_absent(), fill) {
            return Err(PyValueError::new_err(format!(
                "{}: the value is absent; pass fill to replace absent values",
                path_text(&self.paths.path(leaf))
            )));
        }
        let array = match conversion {
            Conversion::Integers(target) => {
                let fill = fill.map(|fill| fill_integer(fill, target)).transpose()?;
                let bytes = py
                    .detach(|| self.integer_bytes(target, fill))
                    .map_err(|leaf| match self.leaves.object(py, leaf) {
                        Ok(value) => narrowing_error(
                            py,
                            &self.paths.path(leaf),
                            (value, &self.leaves.integer_text(leaf)),
                            target,
                        ),
                        Err(error) => error,
                    })?;
                from_buffer(&numpy, &bytes, target.name())?
            }
            Conversion::Floats => {
                let fill: Option<f64> = fill.map(PyAnyMethods::extract).transpose()?;
                let LeafSlice::Float(values) = self.leaves else {
                    unreachable!("floats convert to floats")
                };
                let bytes = self.bytes(values, fill, |value, out| {
                    out.extend(value.to_ne_bytes());
                });
                from_buffer(&numpy, &bytes, "float64")?
            }
            Conversion::Bools => {
                let fill: Option<bool> = fill.map(PyAnyMethods::extract).transpose()?;
                let LeafSlice::Bool(values) = self.leaves else {
                    unreachable!("bools convert to bools")
                };
                let bytes = self.bytes(values, fill, |value, out| out.push(u8::from(value)));
                from_buffer(&numpy, &bytes, "bool")?
            }
            Conversion::Objects | Conversion::Strings => {
                let items = (0..self.leaves.len())
                    .map(|leaf| match fill {
                        Some(fill) if !self.is_present(leaf) => Ok(fill.clone()),
                        _ => self.leaves.object(py, leaf),
                    })
                    .collect::<PyResult<Vec<_>>>()?;
                let element = match conversion {
                    Conversion::Objects => numpy.getattr("object_")?,
                    _ => numpy.getattr("str_")?,
                };
                let arguments = PyDict::new(py);
                arguments.set_item("dtype", element)?;
                numpy.call_method("array", (PyList::new(py, items)?,), Some(&arguments))?
            }
        };
        match &self.shape {
            Some(shape) => array.call_method1("reshape", (PyTuple::new(py, shape)?,)),
            None => Ok(array),
        }
    }

    fn conversion(&self, py: Python<'_>, dtype: Option<&Bound<'_, PyAny>>) -> PyResult<Conversion> {
        Ok(match (self.leaves, dtype) {
            (LeafSlice::Int(_) | LeafSlice::BigInt(_), Some(dtype)) => {
                Conversion::Integers(Target::parse(py, dtype)?)
            }
            (LeafSlice::Int(_), None) => Conversion::Integers(Target::I64),
            (LeafSlice::BigInt(_), None) => Conversion::Objects,
            (LeafSlice::Float(_), None) => Conversion::Floats,
            (LeafSlice::Bool(_), None) => Conversion::Bools,
            (LeafSlice::String(_), None) => Conversion::Strings,
            (leaves, Some(_)) => {
                return Err(PyTypeError::new_err(format!(
                    "dtype narrows ints only, and the leaves are {}s",
                    leaves.kind()
                )));
            }
        })
    }

    fn is_present(&self, leaf: usize) -> bool {
        self.mask.is_none_or(|mask| mask[leaf])
    }

    fn first_absent(&self) -> Option<usize> {
        (0..self.leaves.len()).find(|&leaf| !self.is_present(leaf))
    }

    /// The bytes of the integer leaves as `target`, `fill` for an absent
    /// one, or the first leaf that does not fit.
    fn integer_bytes(&self, target: Target, fill: Option<i128>) -> Result<Vec<u8>, usize> {
        let mut out = Vec::with_capacity(self.leaves.len() * target.size());
        for leaf in 0..self.leaves.len() {
            let value = if self.is_present(leaf) {
                self.leaves
                    .integer(leaf)
                    .filter(|&value| target.fits(value))
                    .ok_or(leaf)?
            } else {
                fill.expect("absent leaves have a fill")
            };
            target.write(value, &mut out);
        }
        Ok(out)
    }

    /// The bytes of `values`, `fill` for an absent one.
    fn bytes<T: Copy>(
        &self,
        values: &[T],
        fill: Option<T>,
        write: impl Fn(T, &mut Vec<u8>),
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(std::mem::size_of_val(values));
        for (leaf, &value) in values.iter().enumerate() {
            let value = if self.is_present(leaf) {
                value
            } else {
                fill.expect("absent leaves have a fill")
            };
            write(value, &mut out);
        }
        out
    }
}

/// A fill for integer leaves, which must fit `target` too.
fn fill_integer(fill: &Bound<'_, PyAny>, target: Target) -> PyResult<i128> {
    let value: i128 = fill.extract()?;
    if target.fits(value) {
        Ok(value)
    } else {
        Err(PyValueError::new_err(format!(
            "fill {value} does not fit {}",
            target.name()
        )))
    }
}

/// A numpy array over a copy of `bytes`, of elements of numpy's `dtype`.
fn from_buffer<'py>(
    numpy: &Bound<'py, PyModule>,
    bytes: &[u8],
    dtype: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let arguments = PyDict::new(numpy.py());
    arguments.set_item("dtype", dtype)?;
    let buffer = PyByteArray::new(numpy.py(), bytes);
    numpy.call_method("frombuffer", (buffer,), Some(&arguments))
}

/// A fixed-width integer type that ints narrow to.
#[derive(Clone, Copy)]
pub enum Target {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
}

const IN_RANGE: &str = "the value was checked to fit";

impl Target {
    const ALL: [Self; 8] = [
        Self::I8,
        Self::I16,
        Self::I32,
        Self::I64,
        Self::U8,
        Self::U16,
        Self::U32,
        Self::U64,
    ];

    /// The numpy name of the type.
    fn name(self) -> &'static str {
        match self {
            Self::I8 => "int8",
            Self::I16 => "int16",
            Self::I32 => "int32",
            Self::I64 => "int64",
            Self::U8 => "uint8",
            Self::U16 => "uint16",
            Self::U32 => "uint32",
            Self::U64 => "uint64",
        }
    }

    /// The least and greatest values of the type.
    fn range(self) -> (i128, i128) {
        match self {
            Self::I8 => (i8::MIN.into(), i8::MAX.into()),
            Self::I16 => (i16::MIN.into(), i16::MAX.into()),
            Self::I32 => (i32::MIN.into(), i32::MAX.into()),
            Self::I64 => (i64::MIN.into(), i64::MAX.into()),
            Self::U8 => (0, u8::MAX.into()),
            Self::U16 => (0, u16::MAX.into()),
            Self::U32 => (0, u32::MAX.into()),
            Self::U64 => (0, u64::MAX.into()),
        }
    }

    fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 => 4,
            Self::I64 | Self::U64 => 8,
        }
    }

    pub fn fits(self, value: i128) -> bool {
        let (least, greatest) = self.range();
        (least..=greatest).contains(&value)
    }

    /// Writes `value`, which fits, in the native byte order.
    fn write(self, value: i128, out: &mut Vec<u8>) {
        match self {
            Self::I8 => out.extend(i8::try_from(value).expect(IN_RANGE).to_ne_bytes()),
            Self::I16 => out.extend(i16::try_from(value).expect(IN_RANGE).to_ne_bytes()),
            Self::I32 => out.extend(i32::try_from(value).expect(IN_RANGE).to_ne_bytes()),
            Self::I64 => out.extend(i64::try_from(value).expect(IN_RANGE).to_ne_bytes()),
            Self::U8 => out.extend(u8::try_from(value).expect(IN_RANGE).to_ne_bytes()),
            Self::U16 => out.extend(u16::try_from(value).expect(IN_RANGE).to_ne_bytes()),
            Self::U32 => out.extend(u32::try_from(value).expect(IN_RANGE).to_ne_bytes()),
            Self::U64 => out.extend(u64::try_from(value).expect(IN_RANGE).to_ne_bytes()),
        }
    }

    /// The type that `target` names: one of the names `"int8"` to
    /// `"uint64"`, or anything that `numpy.dtype` takes for one of them.
    pub fn parse(py: Python<'_>, target: &Bound<'_, PyAny>) -> PyResult<Self> {
        let by_name = |name: &str| Self::ALL.into_iter().find(|target| target.name() == name);
        if let Ok(name) = target.cast::<PyString>()
            && let Some(found) = by_name(name.to_str()?)
        {
            return Ok(found);
        }
        let numpy_name = py
            .import("numpy")
            .and_then(|numpy| numpy.call_method1("dtype", (target,)))
            .and_then(|dtype| dtype.getattr("name"))
            .and_then(|name| name.extract::<String>());
        numpy_name
            .ok()
            .and_then(|name| by_name(&name))
            .ok_or_else(|| {
                PyTypeError::new_err(format!(
                    "a narrowing target is an integer type from int8 to uint64, not {}",
                    target
                        .repr()
                        .map_or_else(|_| "this".to_owned(), |text| text.to_string())
                ))
            })
    }
}

/// The `NarrowingError` for the int at `path`, which does not fit `target`.
/// `value` is the exact `int` and its decimal text, which the message
/// abbreviates when long.
pub fn narrowing_error(
    py: Python<'_>,
    path: &[PathElement],
    (value, text): (Bound<'_, PyAny>, &str),
    target: Target,
) -> PyErr {
    static NARROWING_ERROR: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    let (least, greatest) = target.range();
    let built = || -> PyResult<PyErr> {
        let error_type = NARROWING_ERROR.import(py, "gecode_iris._error", "NarrowingError")?;
        let message = format!(
            "{}: {} does not fit {} ({least} to {greatest})",
            path_text(path),
            abbreviated(text),
            target.name()
        );
        let error = error_type.call1((
            message,
            path_tuple(py, path)?,
            &value,
            target.name(),
            least,
            greatest,
        ))?;
        Ok(PyErr::from_value(error))
    };
    built().unwrap_or_else(|error| error)
}

/// Digits a message shows at each end of a long integer.
const SHOWN_DIGITS: usize = 20;

/// The decimal `text` of an integer, with the middle of more than
/// `4 * SHOWN_DIGITS` digits elided and the digit count given, so that a
/// message stays short whatever the value's size.
fn abbreviated(text: &str) -> String {
    let digits = text.trim_start_matches('-');
    if digits.len() <= 4 * SHOWN_DIGITS {
        return text.to_owned();
    }
    let sign = &text[..text.len() - digits.len()];
    format!(
        "{sign}{}…{} ({} digits)",
        &digits[..SHOWN_DIGITS],
        &digits[digits.len() - SHOWN_DIGITS..],
        digits.len()
    )
}

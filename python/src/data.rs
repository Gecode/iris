use gecode_iris::{AccessError, ColumnError, Data, Entry, Value, ValueRef};
use pyo3::{
    IntoPyObjectExt,
    exceptions::{
        PyImportError, PyIndexError, PyKeyError, PyRuntimeError, PyTypeError, PyValueError,
    },
    prelude::*,
    sync::PyOnceLock,
    types::{PyByteArray, PyDict, PyList, PyTuple, PyType},
};

/// The data from one read or catalog.
///
/// Values are copied into Python objects on each access: scalars become
/// `int`, `float` or `str`, and arrays become nested lists.
#[pyclass(name = "Data", module = "gecode_iris", frozen)]
pub struct PyData(Data);

impl From<Data> for PyData {
    fn from(data: Data) -> Self {
        Self(data)
    }
}

#[pymethods]
impl PyData {
    /// The entries, as `gecode_iris.Entry` tuples, in the order their names
    /// were defined.
    #[getter]
    fn entries<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        static ENTRY_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
        let entry_type = ENTRY_TYPE.import(py, "gecode_iris._data", "Entry")?;
        let entries = self.0.entries().iter().map(|entry| {
            let value = entry.value();
            entry_type.call1((entry.name(), value.value_type(), value.depth()))
        });
        PyTuple::new(py, entries.collect::<PyResult<Vec<_>>>()?)
    }

    /// The whole value of an entry, named or given by a builder handle. An
    /// optional handle whose entry is absent gives `None`.
    fn __getitem__<'py>(
        &self,
        py: Python<'py>,
        key: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match Key::extract(key)? {
            Key::Name(name) => to_python(py, whole(self.value(&name)?)),
            Key::Handle(handle) => match self.find(&handle.name) {
                Some(value) => {
                    handle.check(value)?;
                    to_python(py, whole(value))
                }
                None if handle.required => Err(PyKeyError::new_err(handle.name)),
                None => Ok(py.None().into_bound(py)),
            },
        }
    }

    fn __contains__(&self, key: &Bound<'_, PyAny>) -> bool {
        Key::extract(key).is_ok_and(|key| self.find(key.name()).is_some())
    }

    /// The integer row of an entry at a path.
    #[pyo3(signature = (key, /, *indices))]
    fn ints<'py>(
        &self,
        py: Python<'py>,
        key: &Bound<'py, PyAny>,
        indices: Vec<isize>,
    ) -> PyResult<Bound<'py, PyList>> {
        let key = Key::extract(key)?;
        let name = key.name();
        let row = self.row(&key, &indices)?;
        let ints = match row.depth() {
            1 => row.as_ints(),
            0 => Err(AccessError::ExpectedArray),
            depth => {
                return Err(PyTypeError::new_err(format!(
                    "{}: expected a row of integers, but the selection has depth {depth}",
                    location(name, &indices),
                )));
            }
        };
        PyList::new(py, ints.map_err(|e| access_error(name, &indices, e))?)
    }

    /// An array of an entry, or of its row at a path: a `numpy.ndarray` when
    /// numpy is importable and the array is rectangular, and nested lists
    /// otherwise.
    #[pyo3(signature = (key, /, *indices))]
    fn array<'py>(
        &self,
        py: Python<'py>,
        key: &Bound<'py, PyAny>,
        indices: Vec<isize>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let key = Key::extract(key)?;
        let name = key.name();
        let value = self.keyed(&key)?;
        let path = resolve(value, &indices).map_err(|e| access_error(name, &indices, e))?;
        let row = value.select(&path).map_err(internal_error)?;
        if row.depth() == 0 {
            return Err(access_error(name, &indices, AccessError::ExpectedArray));
        }
        if let Some(numpy) = import_numpy(py)?
            && let Some(rectangle) = rectangle(row).map_err(internal_error)?
        {
            return rectangle.into_ndarray(&numpy);
        }
        to_python(py, row)
    }

    /// All entries as a `dict` from name to value, in entry order.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        for entry in self.0.entries() {
            dict.set_item(entry.name(), to_python(py, whole(entry.value()))?)?;
        }
        Ok(dict)
    }

    /// The canonical JSON document, ending in a newline.
    fn to_json(&self, py: Python<'_>) -> PyResult<String> {
        let document = py.detach(|| self.0.to_json()).map_err(rendering_error)?;
        String::from_utf8(document).map_err(rendering_error)
    }

    /// The MiniZinc data text defined in the Specification's appendix B.
    ///
    /// Read data has only Iris names, which appendix B.2 spells. The renderer
    /// quotes any other name that MiniZinc can quote (nonempty, without an
    /// apostrophe, line feed, carriage return, or NUL) and raises
    /// ``RuntimeError`` for the rest.
    fn to_dzn(&self, py: Python<'_>) -> PyResult<String> {
        let document = py.detach(|| self.0.to_dzn()).map_err(|error| {
            // A name dzn cannot spell is the caller's input, so its message
            // stands alone, as in the other implementations.
            if error.kind() == std::io::ErrorKind::InvalidInput {
                PyRuntimeError::new_err(error.to_string())
            } else {
                rendering_error(error)
            }
        })?;
        String::from_utf8(document).map_err(rendering_error)
    }

    fn __repr__(&self) -> String {
        let names: Vec<&str> = self.0.entries().iter().map(|e| e.name()).collect();
        format!("<gecode_iris.Data: {}>", names.join(", "))
    }
}

/// Data with an integer scalar entry `1` for each of `names`, for tests of
/// names that no read gives. Not part of the API.
#[pyfunction(name = "_data_with_names")]
pub fn data_with_names(names: Vec<String>) -> PyResult<PyData> {
    let entries = names
        .into_iter()
        .map(|name| {
            Ok(Entry::new(
                name,
                Value::from_ints(vec![1], vec![]).map_err(value_error)?,
            ))
        })
        .collect::<PyResult<_>>()?;
    Ok(PyData(Data::from_entries(entries).map_err(value_error)?))
}

fn value_error(error: ColumnError) -> PyErr {
    PyValueError::new_err(error.to_string())
}

impl PyData {
    fn find(&self, name: &str) -> Option<&Value> {
        self.0
            .entries()
            .iter()
            .find(|entry| entry.name() == name)
            .map(|entry| entry.value())
    }

    fn value(&self, name: &str) -> PyResult<&Value> {
        self.find(name)
            .ok_or_else(|| PyKeyError::new_err(name.to_owned()))
    }

    /// The value of an entry named by `key`, checked against the promises of
    /// a handle. An absent entry raises `KeyError`, even for an optional
    /// handle, since there is no row to select.
    fn keyed(&self, key: &Key) -> PyResult<&Value> {
        let value = self.value(key.name())?;
        if let Key::Handle(handle) = key {
            handle.check(value)?;
        }
        Ok(value)
    }

    fn row(&self, key: &Key, indices: &[isize]) -> PyResult<ValueRef<'_>> {
        let value = self.keyed(key)?;
        resolve(value, indices)
            .and_then(|path| value.select(&path))
            .map_err(|e| access_error(key.name(), indices, e))
    }
}

/// What `Data` access takes: an entry name, or a builder handle.
enum Key {
    Name(String),
    Handle(HandleKey),
}

/// What a builder handle promises about its entry, as its `_iris_key()`
/// method returns it: the name, the value type (`None` for any), the depth
/// (`None` for any), and whether the entry is always present.
#[derive(FromPyObject)]
struct HandleKey {
    #[pyo3(item(0))]
    name: String,
    #[pyo3(item(1))]
    value_type: Option<String>,
    #[pyo3(item(2))]
    levels: Option<usize>,
    #[pyo3(item(3))]
    required: bool,
}

impl Key {
    fn extract(key: &Bound<'_, PyAny>) -> PyResult<Self> {
        if let Ok(name) = key.extract::<String>() {
            return Ok(Self::Name(name));
        }
        match key.getattr_opt(pyo3::intern!(key.py(), "_iris_key"))? {
            Some(method) => Ok(Self::Handle(method.call0()?.extract()?)),
            None => Err(PyTypeError::new_err(format!(
                "data keys are entry names or builder handles, not {}",
                key.get_type()
                    .name()
                    .map_or_else(|_| "an unknown type".to_owned(), |name| name.to_string()),
            ))),
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Name(name) => name,
            Self::Handle(handle) => &handle.name,
        }
    }
}

impl HandleKey {
    /// Checks that an entry has the value type and depth the handle promises.
    /// It does not when the handle is stale, because a later statement
    /// redefined its name, or when it belongs to another reader spec.
    fn check(&self, value: &Value) -> PyResult<()> {
        let found = value.value_type();
        let type_matches = match self.value_type.as_deref() {
            None => true,
            Some("num") => found == "int" || found == "float",
            Some(expected) => found == expected,
        };
        let depth = value.depth();
        let mismatch = if !type_matches {
            format!(
                "the handle has value type {}, but the entry has {found}",
                self.value_type.as_deref().unwrap_or_default()
            )
        } else if let Some(levels) = self.levels.filter(|&levels| levels != depth) {
            format!("the handle has depth {levels}, but the entry has depth {depth}")
        } else {
            return Ok(());
        };
        Err(PyTypeError::new_err(format!(
            "entry '{}' does not match its handle: {mismatch}; the handle is stale or belongs to another reader spec",
            self.name
        )))
    }
}

/// Turns Python indices, which may count from the end, into a path.
fn resolve(value: &Value, indices: &[isize]) -> Result<Vec<usize>, AccessError> {
    let mut path = Vec::with_capacity(indices.len());
    for &index in indices {
        let size = value.select(&path)?.size()?;
        let resolved = if index < 0 {
            size.checked_add_signed(index)
        } else {
            Some(index.unsigned_abs())
        };
        path.push(
            resolved
                .filter(|&i| i < size)
                .ok_or(AccessError::IndexOutOfBounds)?,
        );
    }
    Ok(path)
}

/// The whole of `value`, as a row to copy.
fn whole(value: &Value) -> ValueRef<'_> {
    value
        .select(&[])
        .expect("the empty path selects the whole value")
}

/// Copies a scalar or an array row into a scalar or nested lists.
///
/// The lists still being filled live in a vector rather than in native stack
/// frames, so an array of any depth converts on any thread.
fn to_python<'py>(py: Python<'py>, row: ValueRef<'_>) -> PyResult<Bound<'py, PyAny>> {
    if let Some(copy) = flat_copy(py, row)? {
        return Ok(copy);
    }
    let mut open = vec![OpenList::new(py, row)];
    loop {
        let innermost = open
            .last_mut()
            .expect("the outermost list returns when filled");
        if let Some(element) = innermost.next_element() {
            match flat_copy(py, element)? {
                Some(copy) => innermost.list.append(copy)?,
                None => open.push(OpenList::new(py, element)),
            }
            continue;
        }
        let filled = open.pop().expect("the loop just read it").list;
        match open.last() {
            Some(outer) => outer.list.append(filled)?,
            None => return Ok(filled.into_any()),
        }
    }
}

/// The copy of a scalar or an integer row, which need no nested lists, or
/// `None` for any other row.
fn flat_copy<'py>(py: Python<'py>, row: ValueRef<'_>) -> PyResult<Option<Bound<'py, PyAny>>> {
    if row.depth() == 0 {
        let scalar = match row.value_type() {
            "int" => row
                .as_int()
                .map_err(internal_error)?
                .into_bound_py_any(py)?,
            "float" => row
                .as_float()
                .map_err(internal_error)?
                .into_bound_py_any(py)?,
            _ => row
                .as_str()
                .map_err(internal_error)?
                .into_bound_py_any(py)?,
        };
        return Ok(Some(scalar));
    }
    if row.depth() == 1
        && let Ok(ints) = row.as_ints()
    {
        return Ok(Some(PyList::new(py, ints)?.into_any()));
    }
    Ok(None)
}

/// A list that receives copies of the elements of `row`, in order.
struct OpenList<'py, 'a> {
    list: Bound<'py, PyList>,
    row: ValueRef<'a>,
    /// The index of the next element to hand out.
    next: usize,
}

impl<'py, 'a> OpenList<'py, 'a> {
    fn new(py: Python<'py>, row: ValueRef<'a>) -> Self {
        Self {
            list: PyList::empty(py),
            row,
            next: 0,
        }
    }

    /// The first element not yet handed out, or `None` when all have been.
    fn next_element(&mut self) -> Option<ValueRef<'a>> {
        let element = self.row.get(self.next)?;
        self.next += 1;
        Some(element)
    }
}

/// numpy, or `None` when it cannot be imported.
fn import_numpy(py: Python<'_>) -> PyResult<Option<Bound<'_, PyModule>>> {
    match py.import("numpy") {
        Ok(numpy) => Ok(Some(numpy)),
        Err(error) if error.is_instance_of::<PyImportError>(py) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The leaves of a rectangular array in row-major order, with its shape.
struct Rectangle<'a> {
    shape: Vec<usize>,
    leaves: Leaves<'a>,
}

enum Leaves<'a> {
    Int(Vec<i64>),
    Float(Vec<f64>),
    String(Vec<&'a str>),
}

/// The array `row` as a rectangle, or `None` when it is ragged.
fn rectangle(row: ValueRef<'_>) -> Result<Option<Rectangle<'_>>, AccessError> {
    // The first row at each level gives the shape; `collect` checks the others.
    let mut shape = Vec::with_capacity(row.depth());
    let mut first = row;
    while first.depth() > 0 {
        shape.push(first.size()?);
        let Some(element) = first.get(0) else {
            shape.resize(row.depth(), 0);
            break;
        };
        first = element;
    }
    let mut leaves = match row.value_type() {
        "int" => Leaves::Int(Vec::new()),
        "float" => Leaves::Float(Vec::new()),
        _ => Leaves::String(Vec::new()),
    };
    let rectangular = collect(row, &shape, &mut leaves)?;
    Ok(rectangular.then_some(Rectangle { shape, leaves }))
}

/// Appends the leaves of the array `row`, in row-major order, if the size of
/// each of its rows matches `shape`.
///
/// The rows still to visit live in a vector rather than in native stack
/// frames, so an array of any depth is checked on any thread.
fn collect<'a>(
    row: ValueRef<'a>,
    shape: &[usize],
    leaves: &mut Leaves<'a>,
) -> Result<bool, AccessError> {
    // Rows are pushed last to first, so they are popped in row-major order.
    let mut pending = vec![row];
    while let Some(row) = pending.pop() {
        let depth = row.depth();
        if depth == 0 {
            match leaves {
                Leaves::Int(v) => v.push(row.as_int()?),
                Leaves::Float(v) => v.push(row.as_float()?),
                Leaves::String(v) => v.push(row.as_str()?),
            }
            continue;
        }
        let width = shape[shape.len() - depth];
        if row.size()? != width {
            return Ok(false);
        }
        if let (Leaves::Int(v), 1) = (&mut *leaves, depth) {
            v.extend_from_slice(row.as_ints()?);
            continue;
        }
        pending.extend((0..width).rev().map(|index| row.row(index)));
    }
    Ok(true)
}

impl Rectangle<'_> {
    fn into_ndarray<'py>(self, numpy: &Bound<'py, PyModule>) -> PyResult<Bound<'py, PyAny>> {
        let py = numpy.py();
        let flat = match self.leaves {
            Leaves::Int(v) => numeric_array(numpy, "int64", &v, i64::to_ne_bytes)?,
            Leaves::Float(v) => numeric_array(numpy, "float64", &v, f64::to_ne_bytes)?,
            Leaves::String(v) => {
                numpy.call_method1("array", (PyList::new(py, v)?, numpy.getattr("str_")?))?
            }
        };
        flat.call_method1("reshape", (PyTuple::new(py, self.shape)?,))
    }
}

/// A flat, writable ndarray over a copy of `values` in a `bytearray`.
fn numeric_array<'py, T: Copy, const N: usize>(
    numpy: &Bound<'py, PyModule>,
    dtype: &str,
    values: &[T],
    to_bytes: fn(T) -> [u8; N],
) -> PyResult<Bound<'py, PyAny>> {
    let buffer = PyByteArray::new_with(numpy.py(), values.len() * N, |bytes| {
        for (chunk, &value) in bytes.as_chunks_mut::<N>().0.iter_mut().zip(values) {
            *chunk = to_bytes(value);
        }
        Ok(())
    })?;
    numpy.call_method1("frombuffer", (buffer, numpy.getattr(dtype)?))
}

/// Builds the exception for an invalid name or path given by the caller.
fn access_error(name: &str, indices: &[isize], error: AccessError) -> PyErr {
    let message = format!("{}: {error}", location(name, indices));
    match error {
        AccessError::UnknownEntry(_) => PyKeyError::new_err(name.to_owned()),
        AccessError::IndexOutOfBounds => PyIndexError::new_err(message),
        _ => PyTypeError::new_err(message),
    }
}

fn location(name: &str, indices: &[isize]) -> String {
    if indices.is_empty() {
        format!("entry '{name}'")
    } else {
        let indices: Vec<String> = indices.iter().map(isize::to_string).collect();
        format!("entry '{name}' at path [{}]", indices.join(", "))
    }
}

/// Reports a failed access that the data's own structure rules out.
fn internal_error(error: AccessError) -> PyErr {
    PyRuntimeError::new_err(format!("inconsistent data: {error}"))
}

fn rendering_error(error: impl std::fmt::Display) -> PyErr {
    PyRuntimeError::new_err(format!("cannot render data: {error}"))
}

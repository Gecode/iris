//! The result of a read: a root record whose values are copied into Python
//! objects on each access.
use gecode_iris::{
    AccessError, Data,
    record::{Matrix, RecordRef, Schema},
};
use pyo3::{
    IntoPyObjectExt,
    exceptions::{PyIndexError, PyKeyError, PyNotImplementedError, PyRuntimeError, PyTypeError},
    prelude::*,
    types::{PyDict, PyList, PyString, PyTuple},
};

/// The data from one read.
///
/// Records become `dict`s in field order, arrays become lists, matrices
/// become lists of rows, each a list of `int`s or `float`s, and scalars
/// become `int`, `float`, `bool` or `str`. A present optional value becomes
/// its value, and an absent one `None`, or no key of its record's `dict`.
/// The copies share nothing with the data, so they stay valid whatever is
/// read next.
#[pyclass(name = "Data", module = "gecode_iris", frozen)]
pub struct PyData(Data);

#[pymethods]
impl PyData {
    /// The value at a field name, or at a path of field names and indices
    /// given as a tuple, as in `data["jobs", 0, "steps"]`. Indices select the
    /// rows and cells of a matrix as of a list of rows.
    fn __getitem__<'py>(
        &self,
        py: Python<'py>,
        key: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let path = path_from_key(key)?;
        match select(self.root(), &path)? {
            Selection::Value(value) => copy(py, value, &[]),
            Selection::Absent => Ok(py.None().into_bound(py)),
            Selection::Row(row) => row.into_bound_py_any(py),
            Selection::Cell(cell) => cell.into_bound_py_any(py),
        }
    }

    /// Whether the root record has a field with this name.
    fn __contains__(&self, name: &Bound<'_, PyAny>) -> bool {
        name.cast::<PyString>()
            .ok()
            .and_then(|name| {
                name.to_str()
                    .ok()
                    .map(|name| self.root().field(name).is_ok())
            })
            .unwrap_or(false)
    }

    /// The values that a path of field names reaches from the root, with one
    /// list for each array on the way: `data.project("jobs", "steps",
    /// "duration")` gives each job's durations.
    #[pyo3(signature = (*names))]
    fn project<'py>(&self, py: Python<'py>, names: Vec<String>) -> PyResult<Bound<'py, PyAny>> {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        // The core checks the whole path against the schema, even beneath
        // empty arrays, before anything is copied.
        self.root()
            .project(&names)
            .map_err(|error| projection_error(&names, error))?;
        copy(py, self.root(), &names)
    }

    /// The root record as a `dict` from field name to value, in field order.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        copy(py, self.root(), &[])
    }

    /// The canonical JSON document, ending in a newline.
    fn to_json(&self, py: Python<'_>) -> PyResult<String> {
        let document = py.detach(|| self.0.to_json()).map_err(rendering_error)?;
        String::from_utf8(document).map_err(rendering_error)
    }

    /// The MiniZinc data text defined in the Specification's appendix B.
    ///
    /// Raises ``NotImplementedError`` until the reader exports records.
    fn to_dzn(&self, py: Python<'_>) -> PyResult<String> {
        let document = py.detach(|| self.0.to_dzn()).map_err(|error| {
            if error.kind() == std::io::ErrorKind::Unsupported {
                PyNotImplementedError::new_err(error.to_string())
            } else {
                rendering_error(error)
            }
        })?;
        String::from_utf8(document).map_err(rendering_error)
    }

    fn __repr__(&self) -> PyResult<String> {
        let names: Vec<&str> = self
            .root()
            .fields()
            .map_err(internal_error)?
            .map(|(field, _)| field.name.as_str())
            .collect();
        Ok(format!("<gecode_iris.Data: {}>", names.join(", ")))
    }
}

impl PyData {
    /// Wraps the result of a read, which always has a root record.
    pub fn new(data: Data) -> PyResult<Self> {
        if data.record().is_none() {
            return Err(PyRuntimeError::new_err("a read result has no root record"));
        }
        Ok(Self(data))
    }

    fn root(&self) -> RecordRef<'_> {
        self.0
            .record()
            .expect("PyData::new admits only data with a root record")
            .root()
    }
}

/// One step of a path: a field of a record, or an index into an array, which
/// counts from the end when negative, as for a list.
#[derive(FromPyObject)]
enum Step {
    Field(String),
    Index(isize),
}

fn path_from_key(key: &Bound<'_, PyAny>) -> PyResult<Vec<Step>> {
    if let Ok(name) = key.cast::<PyString>() {
        return Ok(vec![Step::Field(name.to_str()?.to_owned())]);
    }
    if let Ok(path) = key.cast::<PyTuple>() {
        return path.iter().map(|step| step.extract()).collect();
    }
    Err(PyTypeError::new_err(format!(
        "data keys are field names or tuples of field names and indices, not {}",
        key.get_type()
            .name()
            .map_or_else(|_| "an unknown type".to_owned(), |name| name.to_string()),
    )))
}

/// What a path selects: a value of the data, an absent optional value, or a
/// row or cell of a matrix, which the data does not store as values of
/// their own.
enum Selection<'a> {
    Value(RecordRef<'a>),
    Absent,
    Row(Cells<'a>),
    Cell(Cell),
}

/// The cells of a matrix row.
#[derive(Clone, Copy, IntoPyObject)]
enum Cells<'a> {
    Int(&'a [i64]),
    Float(&'a [f64]),
}

impl Cells<'_> {
    fn cell(self, index: isize) -> Result<Cell, AccessError> {
        Ok(match self {
            Self::Int(cells) => Cell::Int(cells[resolve(index, cells.len())?]),
            Self::Float(cells) => Cell::Float(cells[resolve(index, cells.len())?]),
        })
    }
}

/// One cell of a matrix.
#[derive(IntoPyObject)]
enum Cell {
    Int(i64),
    Float(f64),
}

impl<'a> Selection<'a> {
    /// The selection of `value`, through its optional layers.
    fn of(mut value: RecordRef<'a>) -> Result<Self, AccessError> {
        while let Schema::Optional(_) = value.schema() {
            match value.optional()? {
                Some(present) => value = present,
                None => return Ok(Self::Absent),
            }
        }
        Ok(Self::Value(value))
    }

    fn step(self, step: &Step) -> Result<Self, AccessError> {
        match (self, step) {
            (Self::Value(value), Step::Field(name)) => Self::of(value.field(name)?),
            (Self::Value(value), Step::Index(index)) => match value.schema() {
                Schema::Matrix(element) => Ok(Self::Row(match **element {
                    Schema::Float => Cells::Float(row(value.as_float_matrix()?, *index)?),
                    _ => Cells::Int(row(value.as_int_matrix()?, *index)?),
                })),
                _ => Self::of(value.index(resolve(*index, value.len()?)?)?),
            },
            (Self::Row(cells), Step::Index(index)) => cells.cell(*index).map(Self::Cell),
            (Self::Row(_) | Self::Cell(_), Step::Field(_)) => Err(AccessError::ExpectedRecord),
            (Self::Cell(_), Step::Index(_)) => Err(AccessError::ExpectedArray),
            (Self::Absent, _) => unreachable!("selection stops at an absent value"),
        }
    }
}

fn select<'a>(root: RecordRef<'a>, path: &[Step]) -> PyResult<Selection<'a>> {
    let mut selection = Selection::Value(root);
    for (taken, step) in path.iter().enumerate() {
        if let Selection::Absent = selection {
            return Err(PyKeyError::new_err(format!(
                "{}: the value is absent",
                path_text(&path[..taken])
            )));
        }
        selection = selection
            .step(step)
            .map_err(|error| access_error(&path[..=taken], error))?;
    }
    Ok(selection)
}

fn row<T>(matrix: Matrix<'_, T>, index: isize) -> Result<&[T], AccessError> {
    let (rows, _) = matrix.shape();
    let index = resolve(index, rows)?;
    Ok(matrix.row(index).expect("the index lies within the rows"))
}

/// Resolves an index into a sequence of `len` items, counting from the end
/// when negative.
fn resolve(index: isize, len: usize) -> Result<usize, AccessError> {
    let resolved = if index < 0 {
        len.checked_add_signed(index)
    } else {
        Some(index.unsigned_abs())
    };
    resolved
        .filter(|&index| index < len)
        .ok_or(AccessError::IndexOutOfBounds)
}

/// Copies what `names` reaches from `value`, with one list for each array
/// passed on the way, as the core's projection renders it. With no names this
/// copies `value` itself: a record into a `dict`, an array into a list and a
/// scalar into an `int`, `bool` or `str`.
///
/// The containers still being filled live in a vector rather than in native
/// stack frames, so a value of any depth converts on any thread.
fn copy<'py, 'a>(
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
            // A decimal is an int in its stored units.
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
            Schema::Record(_) => {
                let fields = value.fields().map_err(internal_error)?;
                return Ok(Visit::Opened(Container {
                    object: PyDict::new(py).into_any(),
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
                _ => {
                    let matrix = value.as_int_matrix().map_err(internal_error)?;
                    PyList::new(py, matrix.rows()).map(Bound::into_any)
                }
            },
            Schema::Array(_) | Schema::Optional(_) => {
                unreachable!("arrays and optional values are handled above")
            }
        };
        return copied.map(Visit::Copied);
    }
}

/// Whether `value` is an absent optional value.
fn absent(value: RecordRef<'_>) -> bool {
    matches!(value.optional(), Ok(None))
}

/// Builds the exception for an invalid path given by the caller.
fn access_error(path: &[Step], error: AccessError) -> PyErr {
    let message = format!("{}: {error}", path_text(path));
    match error {
        AccessError::UnknownEntry(name) => PyKeyError::new_err(name),
        AccessError::IndexOutOfBounds => PyIndexError::new_err(message),
        _ => PyTypeError::new_err(message),
    }
}

fn projection_error(names: &[&str], error: AccessError) -> PyErr {
    match error {
        AccessError::UnknownEntry(name) => PyKeyError::new_err(name),
        _ => PyTypeError::new_err(format!("projection {}: {error}", names.join("."))),
    }
}

/// A path as the reader's errors write it, such as `jobs[0].steps`.
fn path_text(path: &[Step]) -> String {
    let mut text = String::new();
    for step in path {
        match step {
            Step::Field(name) if text.is_empty() => text.push_str(name),
            Step::Field(name) => {
                text.push('.');
                text.push_str(name);
            }
            Step::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    text
}

/// Reports a failed access that the schema of the data rules out.
fn internal_error(error: AccessError) -> PyErr {
    PyRuntimeError::new_err(format!("inconsistent data: {error}"))
}

fn rendering_error(error: impl std::fmt::Display) -> PyErr {
    PyRuntimeError::new_err(format!("cannot render data: {error}"))
}

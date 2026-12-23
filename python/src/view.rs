//! Views of a result: records, arrays and matrices that share the result of
//! their read and convert a value to Python when it is accessed.
//!
//! A view holds its result and a cursor, the steps from the root record to
//! its value. The core has no detached cursor, so each access walks those
//! steps again from the root.
use crate::{
    bulk::{self, PyColumn, Target},
    data::{PyData, bigint, copy, scalar},
    schema,
};
use gecode_iris::{
    AccessError, BigInt, Data, Instances, PathElement,
    record::{Field, Matrix, RecordRef, Schema},
};
use pyo3::{
    IntoPyObjectExt,
    exceptions::{PyAttributeError, PyIndexError, PyKeyError, PyRuntimeError, PyTypeError},
    intern,
    prelude::*,
    types::{PyInt, PyList, PySlice, PyString, PyTuple},
};
use std::sync::Arc;

/// The result that views share: the data of one read, or one instance of a
/// `read_all`.
pub enum Held {
    Read(Data),
    Instance(Arc<Instances>, usize),
}

impl Held {
    pub fn data(&self) -> &Data {
        match self {
            Self::Read(data) => data,
            Self::Instance(instances, index) => instances
                .get(*index)
                .expect("a result holds the index of one of its instances"),
        }
    }

    fn root(&self) -> RecordRef<'_> {
        self.data()
            .record()
            .expect("a result has a root record")
            .root()
    }
}

/// One step from a value to a value inside it: the field at a position of a
/// record or of a variant's selected arm, or an element of an array. Steps
/// pass through optional layers, which a view's value always has present.
#[derive(Clone, Copy)]
enum Step {
    Field(usize),
    Element(usize),
}

/// Where a view's value lies: the result that owns it and the steps from
/// the result's root record.
#[derive(Clone)]
pub struct Cursor {
    owner: Arc<Held>,
    steps: Vec<Step>,
}

impl Cursor {
    pub fn root(owner: Arc<Held>) -> Self {
        Self {
            owner,
            steps: Vec::new(),
        }
    }

    pub fn owner(&self) -> &Held {
        &self.owner
    }

    /// The value, which is present by construction.
    pub fn value(&self) -> RecordRef<'_> {
        self.steps
            .iter()
            .fold(self.owner.root(), |value, &step| follow(value, step).1)
    }

    /// The path from the root record to the value.
    pub fn path(&self) -> Vec<PathElement> {
        let mut value = self.owner.root();
        let mut path = Vec::with_capacity(self.steps.len());
        for &step in &self.steps {
            let (field, child) = follow(value, step);
            path.push(match (step, field) {
                (_, Some(field)) => PathElement::Field(field.name.clone()),
                (Step::Element(index), None) => PathElement::Index(index),
                (Step::Field(_), None) => unreachable!("a field step reaches a field"),
            });
            value = child;
        }
        path
    }

    fn extended(&self, steps: &[Step]) -> Self {
        Self {
            owner: Arc::clone(&self.owner),
            steps: [&self.steps, steps].concat(),
        }
    }
}

/// The value that `step` reaches from `value`, through its optional layers,
/// and the field it passes for a field step.
fn follow(value: RecordRef<'_>, step: Step) -> (Option<&Field>, RecordRef<'_>) {
    let (field, child) = match step {
        Step::Field(position) => {
            let (field, child) = value
                .fields()
                .ok()
                .and_then(|mut fields| fields.nth(position))
                .expect("a field step names a field of its record");
            (Some(field), child)
        }
        Step::Element(index) => (
            None,
            value
                .index(index)
                .expect("an element step names an element of its array"),
        ),
    };
    let child = present(child).expect("a view's steps reach present values");
    (field, child)
}

/// `value` through its optional layers, or `None` when it is absent.
pub fn present(mut value: RecordRef<'_>) -> Option<RecordRef<'_>> {
    while let Schema::Optional(_) = value.schema() {
        value = value
            .optional()
            .expect("an optional schema has optional storage")?;
    }
    Some(value)
}

/// A record or a variant: its fields are attributes and its mapping keys.
///
/// The class has no public members of its own, so that every field name is
/// reachable as an attribute. The module functions `fields`, `tag`,
/// `schema_of`, `to_python` and `narrow` inspect it instead.
#[pyclass(name = "Record", module = "gecode_iris", frozen, subclass, mapping)]
pub struct PyRecord {
    pub cursor: Cursor,
}

#[pymethods]
impl PyRecord {
    /// The value of a field, `None` for an absent optional field.
    fn __getattr__<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let value = self.cursor.value();
        // Probes such as numpy's and copy's look up special names.
        let found = (!name.starts_with("__"))
            .then(|| field_position(value, name))
            .flatten();
        let Some((position, child)) = found else {
            let message = match value.field(name) {
                Err(error @ AccessError::UnselectedArm(_)) => error.to_string(),
                _ => format!("the record has no field '{name}'"),
            };
            return Err(PyAttributeError::new_err(message));
        };
        match present(child) {
            Some(child) => {
                python_value(py, child, || self.cursor.extended(&[Step::Field(position)]))
            }
            None => Ok(py.None().into_bound(py)),
        }
    }

    /// The value at a field name, or at a path of names and indices given
    /// as a tuple; `"$tag"` names the tag of a variant's selected arm. The
    /// `Data` of a read also takes a typed handle of `gecode_iris`, or of
    /// `gecode_iris.build`, which reads its field.
    fn __getitem__<'py>(
        slf: &Bound<'py, Self>,
        key: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        if slf.is_instance_of::<PyData>()
            && !(key.is_instance_of::<PyString>()
                || key.is_instance_of::<PyTuple>()
                || key.is_instance_of::<PyInt>())
            && let Ok(read) = key.getattr(intern!(py, "_iris_read"))
        {
            return read.call1((slf,));
        }
        item(py, &slf.get().cursor, key)
    }

    /// Whether the record has a present field with this name.
    fn __contains__(&self, name: &Bound<'_, PyAny>) -> bool {
        let Ok(name) = name.cast::<PyString>() else {
            return false;
        };
        let Ok(name) = name.to_str() else {
            return false;
        };
        field_position(self.cursor.value(), name).is_some_and(|(_, child)| present(child).is_some())
    }

    /// The names of the present fields, in field order.
    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let names = present_names(self.cursor.value());
        Ok(PyList::new(py, names)?.try_iter()?.into_any())
    }

    /// The number of present fields.
    fn __len__(&self) -> usize {
        present_names(self.cursor.value()).len()
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let value = slf.get().cursor.value();
        let kind = slf.get_type().name()?;
        let names = present_names(value).join(", ");
        Ok(match value.arm() {
            Ok(arm) => format!("<gecode_iris.{kind} {}: {names}>", arm.tag),
            Err(_) => format!("<gecode_iris.{kind}: {names}>"),
        })
    }
}

/// The position and value of the field `name` of a record or of a
/// variant's selected arm.
fn field_position<'a>(value: RecordRef<'a>, name: &str) -> Option<(usize, RecordRef<'a>)> {
    value
        .fields()
        .ok()?
        .enumerate()
        .find(|(_, (field, _))| field.name == name)
        .map(|(position, (_, child))| (position, child))
}

fn present_names(value: RecordRef<'_>) -> Vec<&str> {
    value
        .fields()
        .map(|fields| {
            fields
                .filter(|(_, child)| present(*child).is_some())
                .map(|(field, _)| field.name.as_str())
                .collect()
        })
        .unwrap_or_default()
}

/// An array: a sequence of values, `None` for an absent element.
#[pyclass(name = "Array", module = "gecode_iris", frozen, sequence, generic)]
pub struct PyArray {
    cursor: Cursor,
}

#[pymethods]
impl PyArray {
    fn __len__(&self) -> usize {
        array_len(self.cursor.value())
    }

    /// The element at an index, which counts from the end when negative, a
    /// list of the elements of a slice, or the value at a path given as a
    /// tuple.
    fn __getitem__<'py>(
        &self,
        py: Python<'py>,
        key: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let Ok(slice) = key.cast::<PySlice>() else {
            return item(py, &self.cursor, key);
        };
        let array = self.cursor.value();
        let length = isize::try_from(array_len(array)).expect("an array length fits isize");
        let bounds = slice.indices(length)?;
        let elements = (0..bounds.slicelength).map(|taken| {
            let at = bounds.start + bounds.step * isize::try_from(taken).expect("within isize");
            element(py, &self.cursor, array, at.unsigned_abs())
        });
        Ok(PyList::new(py, elements.collect::<PyResult<Vec<_>>>()?)?.into_any())
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let array = self.cursor.value();
        let elements = (0..array_len(array)).map(|at| element(py, &self.cursor, array, at));
        let list = PyList::new(py, elements.collect::<PyResult<Vec<_>>>()?)?;
        Ok(list.try_iter()?.into_any())
    }

    /// A copy of the array as nested lists, `dict`s and scalars.
    fn to_list<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        copy(py, self.cursor.value(), &[])
    }

    /// The leaves that `names` reach from each element, gathered at once.
    #[pyo3(signature = (*names))]
    fn column(&self, py: Python<'_>, names: Vec<String>) -> PyResult<PyColumn> {
        bulk::column(py, &self.cursor, names)
    }

    /// The array's scalar leaves as a numpy array: `self.column()`'s.
    #[pyo3(signature = (dtype = None, *, fill = None))]
    fn to_numpy<'py>(
        &self,
        py: Python<'py>,
        dtype: Option<&Bound<'py, PyAny>>,
        fill: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        bulk::column(py, &self.cursor, Vec::new())?.to_numpy(py, dtype, fill)
    }

    fn __repr__(&self) -> String {
        format!(
            "<gecode_iris.Array: {} items>",
            array_len(self.cursor.value())
        )
    }
}

fn array_len(array: RecordRef<'_>) -> usize {
    array.len().expect("an array view holds an array")
}

/// The Python value of element `index` of `array`, whose cursor is
/// `cursor`.
fn element<'py>(
    py: Python<'py>,
    cursor: &Cursor,
    array: RecordRef<'_>,
    index: usize,
) -> PyResult<Bound<'py, PyAny>> {
    let child = array.index(index).map_err(internal_error)?;
    match present(child) {
        Some(child) => python_value(py, child, || cursor.extended(&[Step::Element(index)])),
        None => Ok(py.None().into_bound(py)),
    }
}

/// A matrix of int, decimal, bigint or float cells: a sequence of rows,
/// each a list, with its shape kept when it has no rows.
#[pyclass(name = "Matrix", module = "gecode_iris", frozen, sequence, generic)]
pub struct PyMatrix {
    cursor: Cursor,
}

#[pymethods]
impl PyMatrix {
    /// `(rows, columns)`.
    #[getter]
    fn shape(&self) -> (usize, usize) {
        cells(self.cursor.value()).shape()
    }

    /// The steps between consecutive rows and columns, in cells.
    #[getter]
    fn strides(&self) -> (usize, usize) {
        let (_, columns) = self.shape();
        (columns, 1)
    }

    fn __len__(&self) -> usize {
        self.shape().0
    }

    /// The row at an index as a list, a list of the rows of a slice, as an
    /// `Array` gives its elements, or the cell at `(row, column)`.
    fn __getitem__<'py>(
        &self,
        py: Python<'py>,
        key: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let Ok(slice) = key.cast::<PySlice>() else {
            return item(py, &self.cursor, key);
        };
        let rows = isize::try_from(self.shape().0).expect("a row count fits isize");
        let bounds = slice.indices(rows)?;
        let rows = (0..bounds.slicelength).map(|taken| {
            let at = bounds.start + bounds.step * isize::try_from(taken).expect("within isize");
            item(py, &self.cursor, &at.into_pyobject(py)?.into_any())
        });
        Ok(PyList::new(py, rows.collect::<PyResult<Vec<_>>>()?)?.into_any())
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(self.to_list(py)?.try_iter()?.into_any())
    }

    /// The rows, each a list.
    fn to_list<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        copy(py, self.cursor.value(), &[])
    }

    /// The cells as a numpy array of this shape, `int64` for ints and
    /// decimals, `float64` for floats and `object` for bigints unless
    /// `dtype` names an integer type to narrow to.
    #[pyo3(signature = (dtype = None))]
    fn to_numpy<'py>(
        &self,
        py: Python<'py>,
        dtype: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let matrix = cells(self.cursor.value());
        let (rows, columns) = matrix.shape();
        let transfer = bulk::Transfer {
            leaves: matrix.leaves(),
            mask: None,
            shape: Some(vec![rows, columns]),
            paths: &bulk::Paths::Matrix {
                prefix: self.cursor.path(),
                columns,
            },
        };
        transfer.to_numpy(py, dtype, None)
    }

    fn __repr__(&self) -> String {
        let (rows, columns) = self.shape();
        format!("<gecode_iris.Matrix: {rows}x{columns}>")
    }
}

/// The cells of a matrix, as typed slices.
#[derive(Clone, Copy)]
enum Cells<'a> {
    Int(Matrix<'a, i64>),
    Float(Matrix<'a, f64>),
    BigInt(Matrix<'a, BigInt>),
}

fn cells(matrix: RecordRef<'_>) -> Cells<'_> {
    let Schema::Matrix(element) = matrix.schema() else {
        unreachable!("a matrix view holds a matrix")
    };
    let cells = match **element {
        Schema::Float => matrix.as_float_matrix().map(Cells::Float),
        Schema::BigInt => matrix.as_bigint_matrix().map(Cells::BigInt),
        _ => matrix.as_int_matrix().map(Cells::Int),
    };
    cells.expect("a matrix stores the cells of its element schema")
}

impl<'a> Cells<'a> {
    fn shape(self) -> (usize, usize) {
        match self {
            Self::Int(matrix) => matrix.shape(),
            Self::Float(matrix) => matrix.shape(),
            Self::BigInt(matrix) => matrix.shape(),
        }
    }

    fn leaves(self) -> bulk::LeafSlice<'a> {
        match self {
            Self::Int(matrix) => bulk::LeafSlice::Int(matrix.cells()),
            Self::Float(matrix) => bulk::LeafSlice::Float(matrix.cells()),
            Self::BigInt(matrix) => bulk::LeafSlice::BigInt(matrix.cells()),
        }
    }

    /// Row `at`, which lies within the rows.
    fn row(self, at: usize) -> Row<'a> {
        let row = match self {
            Self::Int(matrix) => matrix.row(at).map(Row::Int),
            Self::Float(matrix) => matrix.row(at).map(Row::Float),
            Self::BigInt(matrix) => matrix.row(at).map(Row::BigInt),
        };
        row.expect("the index lies within the rows")
    }
}

/// The cells of one matrix row.
#[derive(Clone, Copy)]
enum Row<'a> {
    Int(&'a [i64]),
    Float(&'a [f64]),
    BigInt(&'a [BigInt]),
}

impl<'a> Row<'a> {
    fn len(self) -> usize {
        match self {
            Self::Int(cells) => cells.len(),
            Self::Float(cells) => cells.len(),
            Self::BigInt(cells) => cells.len(),
        }
    }

    /// Cell `at`, which lies within the row.
    fn cell(self, at: usize) -> Cell<'a> {
        match self {
            Self::Int(cells) => Cell::Int(cells[at]),
            Self::Float(cells) => Cell::Float(cells[at]),
            Self::BigInt(cells) => Cell::BigInt(&cells[at]),
        }
    }

    fn into_py(self, py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
        match self {
            Self::Int(cells) => cells.into_bound_py_any(py),
            Self::Float(cells) => cells.into_bound_py_any(py),
            Self::BigInt(cells) => {
                let list = PyList::empty(py);
                for cell in cells {
                    list.append(bigint(py, cell)?)?;
                }
                Ok(list.into_any())
            }
        }
    }
}

/// One matrix cell.
enum Cell<'a> {
    Int(i64),
    Float(f64),
    BigInt(&'a BigInt),
}

impl Cell<'_> {
    fn into_py(self, py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
        match self {
            Self::Int(cell) => cell.into_bound_py_any(py),
            Self::Float(cell) => cell.into_bound_py_any(py),
            Self::BigInt(cell) => bigint(py, cell),
        }
    }
}

/// The Python value of the present `value`: a scalar, or a view at the
/// cursor that `cursor` gives, sharing its result.
fn python_value<'py>(
    py: Python<'py>,
    value: RecordRef<'_>,
    cursor: impl FnOnce() -> Cursor,
) -> PyResult<Bound<'py, PyAny>> {
    match value.schema() {
        Schema::Record(_) | Schema::Variant(_) => {
            Ok(Bound::new(py, PyRecord { cursor: cursor() })?.into_any())
        }
        Schema::Array(_) => Ok(Bound::new(py, PyArray { cursor: cursor() })?.into_any()),
        Schema::Matrix(_) => Ok(Bound::new(py, PyMatrix { cursor: cursor() })?.into_any()),
        _ => scalar(py, value),
    }
}

/// The values of the field at `path` of `data`, as a typed handle of
/// `gecode_iris` reads them: one list for each array on the way and
/// below the field, crossing the selected arm of each variant, with `None`
/// where an optional value is absent or the selected arm lacks the next
/// field. A record, matrix or array beneath no further path is a view, and a
/// scalar a Python value. The handle checks `path` against the schema first.
#[pyfunction]
pub fn _handle_values<'py>(
    data: &Bound<'py, PyData>,
    path: Vec<String>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = data.py();
    let cursor = &data.as_super().get().cursor;
    gather(py, cursor, cursor.value(), Vec::new(), &path)
}

/// The values below the present `value`, which `steps` reach from the root.
fn gather<'py>(
    py: Python<'py>,
    cursor: &Cursor,
    value: RecordRef<'_>,
    steps: Vec<Step>,
    path: &[String],
) -> PyResult<Bound<'py, PyAny>> {
    match value.schema() {
        Schema::Array(_) => {
            let list = PyList::empty(py);
            for index in 0..array_len(value) {
                let child = value.index(index).map_err(internal_error)?;
                let item = match present(child) {
                    Some(child) => {
                        let mut deeper = steps.clone();
                        deeper.push(Step::Element(index));
                        gather(py, cursor, child, deeper, path)?
                    }
                    None => py.None().into_bound(py),
                };
                list.append(item)?;
            }
            Ok(list.into_any())
        }
        _ => {
            let Some((name, rest)) = path.split_first() else {
                return python_value(py, value, || cursor.extended(&steps));
            };
            let found = field_position(value, name)
                .and_then(|(position, child)| present(child).map(|child| (position, child)));
            match found {
                Some((position, child)) => {
                    let mut deeper = steps;
                    deeper.push(Step::Field(position));
                    gather(py, cursor, child, deeper, rest)
                }
                None => Ok(py.None().into_bound(py)),
            }
        }
    }
}

/// One step of a key: a field name, or an index that counts from the end
/// when negative.
#[derive(FromPyObject)]
enum KeyStep {
    Name(String),
    Index(isize),
}

/// The steps of a key: a name, an index, or a tuple of names and indices.
fn key_steps(key: &Bound<'_, PyAny>) -> PyResult<Vec<KeyStep>> {
    let wrong = |what: &Bound<'_, PyAny>| {
        if what.is_instance_of::<PyInt>() {
            return PyIndexError::new_err(format!("index {what} is out of range"));
        }
        PyTypeError::new_err(format!(
            "keys are field names, indices or tuples of them, not {}",
            crate::spec::type_name(what)
        ))
    };
    if let Ok(path) = key.cast::<PyTuple>() {
        return path
            .iter()
            .map(|step| step.extract().map_err(|_| wrong(&step)))
            .collect();
    }
    key.extract().map(|step| vec![step]).map_err(|_| wrong(key))
}

/// The Python value at `key` from the view at `cursor`. An absent value is
/// `None` when an index reaches it and a `KeyError` when a name does.
fn item<'py>(
    py: Python<'py>,
    cursor: &Cursor,
    key: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let keys = key_steps(key)?;
    let walk = walk(cursor.value(), &keys)?;
    match walk.selection {
        Selection::Value(value) => python_value(py, value, || cursor.extended(&walk.steps)),
        Selection::Absent => match keys.last() {
            Some(KeyStep::Name(_)) => Err(PyKeyError::new_err(format!(
                "{}: the field is absent",
                path_text(&walk.path)
            ))),
            _ => Ok(py.None().into_bound(py)),
        },
        Selection::Row(row) => row.into_py(py),
        Selection::Cell(cell) => cell.into_py(py),
        Selection::Tag(tag) => tag.into_bound_py_any(py),
    }
}

/// What a key selects: a present value, an absent optional value, a row or
/// cell of a matrix, which the data does not store as values of their own,
/// or the tag of a variant's selected arm.
enum Selection<'a> {
    Value(RecordRef<'a>),
    Absent,
    Row(Row<'a>),
    Cell(Cell<'a>),
    Tag(&'a str),
}

/// A followed key: its selection, the cursor steps to a selected value and
/// the path of the key with its indices resolved.
struct Walk<'a> {
    selection: Selection<'a>,
    steps: Vec<Step>,
    path: Vec<PathElement>,
}

/// The key "$tag" and the path step to a variant's tag.
const TAG: &str = "$tag";

fn walk<'a>(start: RecordRef<'a>, keys: &[KeyStep]) -> PyResult<Walk<'a>> {
    let mut walk = Walk {
        selection: Selection::Value(start),
        steps: Vec::new(),
        path: Vec::new(),
    };
    for (taken, key) in keys.iter().enumerate() {
        if let Selection::Absent = walk.selection {
            return Err(PyKeyError::new_err(format!(
                "{}: the value is absent",
                key_text(&keys[..taken])
            )));
        }
        walk.step(key)
            .map_err(|error| access_error(&keys[..=taken], error))?;
    }
    Ok(walk)
}

impl Walk<'_> {
    fn step(&mut self, key: &KeyStep) -> Result<(), AccessError> {
        let selection = match (&self.selection, key) {
            (Selection::Absent, _) => unreachable!("a walk stops at an absent value"),
            (Selection::Value(value), KeyStep::Name(name))
                if name == TAG && matches!(value.schema(), Schema::Variant(_)) =>
            {
                Selection::Tag(&value.arm()?.tag)
            }
            (Selection::Value(value), KeyStep::Name(name)) => {
                let Some((position, child)) = field_position(*value, name) else {
                    return Err(value
                        .field(name)
                        .err()
                        .unwrap_or(AccessError::ExpectedRecord));
                };
                self.steps.push(Step::Field(position));
                self.path.push(PathElement::Field(name.clone()));
                present(child).map_or(Selection::Absent, Selection::Value)
            }
            (Selection::Value(value), KeyStep::Index(index)) => {
                if let Schema::Matrix(_) = value.schema() {
                    let cells = cells(*value);
                    let at = resolve(*index, cells.shape().0)?;
                    self.path.push(PathElement::Index(at));
                    Selection::Row(cells.row(at))
                } else {
                    let at = resolve(*index, value.len()?)?;
                    self.steps.push(Step::Element(at));
                    self.path.push(PathElement::Index(at));
                    present(value.index(at)?).map_or(Selection::Absent, Selection::Value)
                }
            }
            (Selection::Row(row), KeyStep::Index(index)) => {
                let at = resolve(*index, row.len())?;
                self.path.push(PathElement::Index(at));
                Selection::Cell(row.cell(at))
            }
            (Selection::Row(_) | Selection::Cell(_) | Selection::Tag(_), KeyStep::Name(_)) => {
                return Err(AccessError::ExpectedRecord);
            }
            (Selection::Cell(_) | Selection::Tag(_), KeyStep::Index(_)) => {
                return Err(AccessError::ExpectedArray);
            }
        };
        self.selection = selection;
        Ok(())
    }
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

/// Builds the exception for a key that does not fit the value.
fn access_error(keys: &[KeyStep], error: AccessError) -> PyErr {
    let message = format!("{}: {error}", key_text(keys));
    match error {
        AccessError::UnknownEntry(name) => PyKeyError::new_err(name),
        AccessError::UnselectedArm(_) => PyKeyError::new_err(message),
        AccessError::IndexOutOfBounds => PyIndexError::new_err(message),
        _ => PyTypeError::new_err(message),
    }
}

/// A key as given, such as `jobs[0].steps[-1]`.
fn key_text(keys: &[KeyStep]) -> String {
    let mut text = String::new();
    for key in keys {
        match key {
            KeyStep::Name(name) => push_name(&mut text, name),
            KeyStep::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    text
}

/// A path as the reader's errors write it, such as `jobs[0].steps`.
pub fn path_text(path: &[PathElement]) -> String {
    let mut text = String::new();
    for step in path {
        match step {
            PathElement::Field(name) => push_name(&mut text, name),
            PathElement::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    text
}

fn push_name(text: &mut String, name: &str) {
    if !text.is_empty() {
        text.push('.');
    }
    text.push_str(name);
}

/// A path as a tuple of field names and indices.
pub fn path_tuple<'py>(py: Python<'py>, path: &[PathElement]) -> PyResult<Bound<'py, PyTuple>> {
    let steps = path.iter().map(|step| match step {
        PathElement::Field(name) => name.into_bound_py_any(py),
        PathElement::Index(index) => index.into_bound_py_any(py),
    });
    PyTuple::new(py, steps.collect::<PyResult<Vec<_>>>()?)
}

/// Reports a failed access that the schema of the data rules out.
pub fn internal_error(error: AccessError) -> PyErr {
    PyRuntimeError::new_err(format!("inconsistent data: {error}"))
}

/// A record, an array or a matrix, as the module functions take them.
#[derive(FromPyObject)]
pub enum View<'py> {
    Record(Bound<'py, PyRecord>),
    Array(Bound<'py, PyArray>),
    Matrix(Bound<'py, PyMatrix>),
}

impl View<'_> {
    fn cursor(&self) -> &Cursor {
        match self {
            Self::Record(record) => &record.get().cursor,
            Self::Array(array) => &array.get().cursor,
            Self::Matrix(matrix) => &matrix.get().cursor,
        }
    }
}

/// The names of the fields of a record, or of a variant's selected arm, in
/// declaration order, absent ones included.
#[pyfunction]
#[pyo3(signature = (record, /))]
pub fn fields<'py>(
    py: Python<'py>,
    record: &Bound<'py, PyRecord>,
) -> PyResult<Bound<'py, PyTuple>> {
    let value = record.get().cursor.value();
    let names = value
        .fields()
        .map_err(internal_error)?
        .map(|(field, _)| field.name.as_str());
    PyTuple::new(py, names)
}

/// The tag of a variant's selected arm, or `None` for a plain record.
#[pyfunction]
#[pyo3(signature = (record, /))]
pub fn tag(record: &Bound<'_, PyRecord>) -> Option<String> {
    let value = record.get().cursor.value();
    value.arm().ok().map(|arm| arm.tag.clone())
}

/// The schema of a view's value.
#[pyfunction]
#[pyo3(signature = (value, /))]
pub fn schema_of<'py>(py: Python<'py>, value: View<'py>) -> PyResult<Bound<'py, PyAny>> {
    schema::schema_object(py, value.cursor().value().schema())
}

/// A copy of a value as `dict`s, lists and scalars, as in plain JSON but
/// with a variant's tag at `"$tag"` first; a scalar is returned as it is.
#[pyfunction]
#[pyo3(signature = (value, /))]
pub fn to_python<'py>(value: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    match value.extract::<View<'py>>() {
        Ok(view) => copy(value.py(), view.cursor().value(), &[]),
        Err(_) => Ok(value.clone()),
    }
}

/// The int at `key` from `container`, checked to fit the integer `target`,
/// such as `"int32"` or a numpy integer dtype.
#[pyfunction]
#[pyo3(signature = (container, key, target, /))]
pub fn narrow<'py>(
    py: Python<'py>,
    container: View<'py>,
    key: &Bound<'py, PyAny>,
    target: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let target = Target::parse(py, target)?;
    let cursor = container.cursor();
    let walk = walk(cursor.value(), &key_steps(key)?)?;
    let mut path = cursor.path();
    path.extend(walk.path);
    let (integer, value, text) = match walk.selection {
        Selection::Value(value) => match value.schema() {
            Schema::Int | Schema::Decimal { .. } => {
                let int = value.as_int().map_err(internal_error)?;
                (
                    Some(i128::from(int)),
                    int.into_bound_py_any(py)?,
                    int.to_string(),
                )
            }
            Schema::BigInt => {
                let int = value.as_bigint().map_err(internal_error)?;
                let text = int.as_str().to_owned();
                (text.parse().ok(), bigint(py, int)?, text)
            }
            _ => return Err(not_an_int(&path)),
        },
        Selection::Cell(Cell::Int(int)) => (
            Some(i128::from(int)),
            int.into_bound_py_any(py)?,
            int.to_string(),
        ),
        Selection::Cell(Cell::BigInt(int)) => {
            let text = int.as_str().to_owned();
            (text.parse().ok(), bigint(py, int)?, text)
        }
        Selection::Absent => {
            return Err(PyKeyError::new_err(format!(
                "{}: the value is absent",
                path_text(&path)
            )));
        }
        _ => return Err(not_an_int(&path)),
    };
    match integer {
        Some(integer) if target.fits(integer) => Ok(value),
        _ => Err(bulk::narrowing_error(py, &path, (value, &text), target)),
    }
}

fn not_an_int(path: &[PathElement]) -> PyErr {
    PyTypeError::new_err(format!("{}: narrow converts ints only", path_text(path)))
}

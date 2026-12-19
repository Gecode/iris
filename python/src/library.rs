//! Host libraries: named tables of constants that reader specs use through
//! qualified names such as `Gecode.max_int` (ADR 0024).
use crate::{data::bigint, error, spec::SourceText};
use gecode_iris::{BigInt, Error, Library, LibraryValue};
use pyo3::{
    IntoPyObjectExt,
    exceptions::{PyOverflowError, PyTypeError},
    prelude::*,
    pybacked::PyBackedStr,
    sync::PyOnceLock,
    types::{PyBool, PyDict, PyFloat, PyInt, PyMapping, PyString, PyType},
};

/// A library: its namespace and its constants in declaration order.
///
/// `Library(namespace, constants)` builds a typed table from a mapping or
/// pairs of names and values: a `bool`, an `int` within the signed 64-bit
/// range, a `BigInt`, a finite `float` or a `str`. `Library.parse` reads
/// a portable declaration. Every library has a declaration, which the
/// command line and conformance drivers take too.
#[pyclass(name = "Library", module = "gecode_iris", frozen)]
pub struct PyLibrary {
    pub library: Library,
}

#[pymethods]
impl PyLibrary {
    #[new]
    fn new(py: Python<'_>, namespace: &str, constants: &Bound<'_, PyAny>) -> PyResult<Self> {
        let pairs = match constants.cast::<PyMapping>() {
            Ok(mapping) => mapping.items()?.into_any(),
            Err(_) => constants.clone(),
        };
        let constants = pairs
            .try_iter()?
            .map(|pair| {
                let (name, value): (PyBackedStr, Bound<'_, PyAny>) = pair?.extract()?;
                Ok((name.to_string(), constant(&name, &value)?))
            })
            .collect::<PyResult<Vec<_>>>()?;
        Library::new(namespace, constants)
            .map(|library| Self { library })
            .map_err(|failure| {
                error::failure_to_err(py, Error::from_spec(&failure).into(), None, None)
            })
    }

    /// Parses a portable declaration given as `str` or `bytes`; `origin`
    /// names it in errors.
    #[staticmethod]
    #[pyo3(signature = (text, origin = "<library>".to_owned()))]
    fn parse(py: Python<'_>, text: SourceText, origin: String) -> PyResult<Self> {
        Library::parse(text.bytes(), &origin)
            .map(|library| Self { library })
            .map_err(|failure| {
                error::failure_to_err(py, Error::from_spec(&failure).into(), None, None)
            })
    }

    #[getter]
    fn namespace(&self) -> &str {
        self.library.namespace()
    }

    /// The name of the declaration in errors: the origin given to `parse`,
    /// or `<library NAME>` for a typed table.
    #[getter]
    fn origin(&self) -> &str {
        self.library.origin()
    }

    /// The portable declaration, which `Library.parse` reads back as this
    /// library.
    #[getter]
    fn declaration(&self) -> &str {
        self.library.declaration()
    }

    /// The constants in declaration order, with bigints as `BigInt`.
    #[getter]
    fn constants<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let constants = PyDict::new(py);
        for (name, value) in self.library.constants() {
            constants.set_item(name, constant_object(py, value)?)?;
        }
        Ok(constants)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .cast::<Self>()
            .is_ok_and(|other| other.get().library == self.library)
    }

    fn __repr__(&self) -> String {
        format!(
            "<gecode_iris.Library {}: {} constants>",
            self.library.namespace(),
            self.library.constants().len()
        )
    }
}

/// The typed value of the constant `name`. A `bool` is checked before an
/// `int`, of which it is a subclass.
fn constant(name: &str, value: &Bound<'_, PyAny>) -> PyResult<LibraryValue> {
    if let Ok(value) = value.cast::<PyBool>() {
        return Ok(LibraryValue::Bool(value.is_true()));
    }
    if value.is_instance_of::<PyInt>() {
        return value.extract().map(LibraryValue::Int).map_err(|_| {
            PyOverflowError::new_err(format!(
                "constant '{name}' is outside the signed 64-bit range; pass a BigInt"
            ))
        });
    }
    if value.is_instance(big_int_type(value.py())?)? {
        let digits: String = decimal_text(value.py())?
            .call1((value.getattr("value")?,))?
            .extract()?;
        let parsed: BigInt = digits.parse().expect("an int's decimal digits");
        return Ok(LibraryValue::BigInt(parsed));
    }
    if let Ok(value) = value.cast::<PyFloat>() {
        return Ok(LibraryValue::Float(value.value()));
    }
    if let Ok(value) = value.cast::<PyString>() {
        return Ok(LibraryValue::String(value.to_str()?.to_owned()));
    }
    Err(PyTypeError::new_err(format!(
        "constant '{name}' must be a bool, int, BigInt, float or str, not {}",
        crate::spec::type_name(value)
    )))
}

fn constant_object<'py>(py: Python<'py>, value: &LibraryValue) -> PyResult<Bound<'py, PyAny>> {
    match value {
        LibraryValue::Int(value) => value.into_bound_py_any(py),
        LibraryValue::BigInt(value) => big_int_type(py)?.call1((bigint(py, value)?,)),
        LibraryValue::Float(value) => value.into_bound_py_any(py),
        LibraryValue::String(value) => value.into_bound_py_any(py),
        LibraryValue::Bool(value) => value.into_bound_py_any(py),
    }
}

/// The package's conversion of an `int` to decimal text of any length, which
/// `str` refuses beyond Python's digit limit.
fn decimal_text(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static DECIMAL_TEXT: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    DECIMAL_TEXT.import(py, "gecode_iris._data", "_decimal_text")
}

fn big_int_type(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    static BIG_INT_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    BIG_INT_TYPE.import(py, "gecode_iris._data", "BigInt")
}

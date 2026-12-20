use crate::{
    data::PyData,
    error,
    instances::{PyCatalog, PyInstances},
    library::PyLibrary,
    limits::{self, PyCancellationToken},
    schema,
    view::Held,
};
use gecode_iris::{
    Failure, HostError, InstanceKey, Library, Params, Selector, Spec, record::Schema,
};
use pyo3::{
    exceptions::{PyTypeError, PyValueError},
    prelude::*,
    pybacked::{PyBackedBytes, PyBackedStr},
    types::{PyBool, PyInt, PyMapping, PyString, PyTuple},
};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
};

/// A parsed and checked reader spec.
///
/// `gecode_iris::Spec` holds syntax nodes that must stay on one thread, so a
/// `PySpec` keeps the source bytes instead and parses them again for each
/// operation, on the calling thread. Parsing takes microseconds, and one
/// `PySpec` can then be shared between Python threads.
#[pyclass(name = "Spec", module = "gecode_iris", frozen)]
pub struct PySpec {
    source: Box<[u8]>,
    origin: String,
    /// The host libraries, registered in order before each parse.
    libraries: Vec<Library>,
    /// The `Library` objects the spec was parsed with, as a tuple.
    library_objects: Py<PyTuple>,
    /// The `gecode_iris.Schema` of the result record.
    schema: Py<PyAny>,
    /// The `gecode_iris.Schema` of an instance key, or `None`.
    key_schema: Option<Py<PyAny>>,
    /// The call sites of a built spec's statements, an object whose
    /// `at(offset)` returns the call site of the statement holding a byte, or
    /// `None` for a spec parsed from text.
    call_sites: Option<Py<PyAny>>,
}

/// Reader spec or library text: a `str` is encoded as UTF-8, and `bytes`
/// are used as given, so invalid UTF-8 is a language error.
#[derive(FromPyObject)]
pub enum SourceText {
    Text(PyBackedStr),
    Bytes(PyBackedBytes),
}

/// The `source` argument of `read`, `read_all` and `catalog`: input bytes, or a path given
/// as `str` or `os.PathLike`. A `str` is never input text.
#[derive(FromPyObject)]
enum SourceArgument {
    Bytes(PyBackedBytes),
    Path(PathBuf),
}

/// Input as the reader takes it.
enum Source {
    Bytes {
        bytes: PyBackedBytes,
        origin: String,
    },
    Path(PathBuf),
}

#[pymethods]
impl PySpec {
    /// Parses and checks a reader spec given as `str` or `bytes`, whose
    /// qualified names may use the constants of `libraries`, registered in
    /// order.
    #[staticmethod]
    #[pyo3(signature = (text, origin = "<string>".to_owned(), *, libraries = None))]
    fn parse(
        py: Python<'_>,
        text: SourceText,
        origin: String,
        libraries: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let libraries = library_tuple(py, libraries)?;
        Self::checked(py, text.bytes().into(), origin, libraries, None)
    }

    /// Parses the text of a built spec, whose errors name the call sites that
    /// `call_sites` maps statements to, with `libraries` as for `parse`.
    /// `gecode_iris.build` calls this; it is internal, as every name with a
    /// leading underscore is.
    #[staticmethod]
    #[pyo3(signature = (text, origin, call_sites, libraries = None))]
    fn _parse_built(
        py: Python<'_>,
        text: PyBackedStr,
        origin: String,
        call_sites: Py<PyAny>,
        libraries: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let libraries = library_tuple(py, libraries)?;
        Self::checked(
            py,
            text.as_bytes().into(),
            origin,
            libraries,
            Some(call_sites),
        )
    }

    /// The call sites of a built spec, or `None`.
    #[getter]
    fn _call_sites(&self, py: Python<'_>) -> Option<Py<PyAny>> {
        self.call_sites.as_ref().map(|sites| sites.clone_ref(py))
    }

    /// Reads and parses a reader spec file, with `libraries` as for
    /// `parse`; the path is the error origin.
    #[staticmethod]
    #[pyo3(signature = (path, *, libraries = None))]
    fn load(py: Python<'_>, path: PathBuf, libraries: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let libraries = library_tuple(py, libraries)?;
        let source = py
            .detach(|| std::fs::read(&path))
            .map_err(|e| error::io_error(py, e, Some(&path)))?;
        Self::checked(
            py,
            source.into(),
            path.to_string_lossy().into_owned(),
            libraries,
            None,
        )
    }

    /// The libraries the spec was parsed with, in order.
    #[getter]
    fn libraries<'py>(&self, py: Python<'py>) -> Bound<'py, PyTuple> {
        self.library_objects.bind(py).clone()
    }

    /// The schema of the record that a read returns.
    #[getter]
    fn schema(&self, py: Python<'_>) -> Py<PyAny> {
        self.schema.clone_ref(py)
    }

    /// The schema of an instance key, an int or a string that may be
    /// optional, or `None` when instances have no key.
    #[getter]
    fn key_schema(&self, py: Python<'_>) -> Option<Py<PyAny>> {
        self.key_schema.as_ref().map(|schema| schema.clone_ref(py))
    }

    /// Reads one instance from input bytes or from a path: the one at the
    /// zero-based `index`, the one whose key is `key`, or else the only one.
    #[pyo3(signature = (
        source, params = None, *, origin = None, index = None, key = None,
        max_work = None, cancellation = None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn read<'py>(
        &self,
        py: Python<'py>,
        source: SourceArgument,
        params: Option<&Bound<'_, PyAny>>,
        origin: Option<String>,
        index: Option<&Bound<'_, PyAny>>,
        key: Option<&Bound<'_, PyAny>>,
        max_work: Option<&Bound<'_, PyAny>>,
        cancellation: Option<PyRef<'_, PyCancellationToken>>,
    ) -> PyResult<Bound<'py, PyData>> {
        let selector = selector(index, key)?;
        let options = limits::read_options(max_work, cancellation.as_deref())?;
        let data =
            self.run(
                py,
                source,
                params,
                origin,
                |spec, input, origin, params| match &selector {
                    Some(selector) => spec.read_instance(input, origin, params, selector, &options),
                    None => spec.read_with_options(input, origin, params, &options),
                },
            )?;
        PyData::new(py, Held::Read(data))
    }

    /// Reads every instance of the input, with the same arguments as `read`
    /// but no selector.
    #[pyo3(signature = (
        source, params = None, *, origin = None, max_work = None, cancellation = None,
    ))]
    fn read_all(
        &self,
        py: Python<'_>,
        source: SourceArgument,
        params: Option<&Bound<'_, PyAny>>,
        origin: Option<String>,
        max_work: Option<&Bound<'_, PyAny>>,
        cancellation: Option<PyRef<'_, PyCancellationToken>>,
    ) -> PyResult<PyInstances> {
        let options = limits::read_options(max_work, cancellation.as_deref())?;
        self.run(py, source, params, origin, |spec, input, origin, params| {
            spec.read_all_with_options(input, origin, params, &options)
        })
        .map(PyInstances::new)
    }

    /// Lists the instances in the input, with the same arguments as
    /// `read_all`.
    #[pyo3(signature = (
        source, params = None, *, origin = None, max_work = None, cancellation = None,
    ))]
    fn catalog(
        &self,
        py: Python<'_>,
        source: SourceArgument,
        params: Option<&Bound<'_, PyAny>>,
        origin: Option<String>,
        max_work: Option<&Bound<'_, PyAny>>,
        cancellation: Option<PyRef<'_, PyCancellationToken>>,
    ) -> PyResult<PyCatalog> {
        let options = limits::read_options(max_work, cancellation.as_deref())?;
        let catalog = self.run(py, source, params, origin, |spec, input, origin, params| {
            spec.catalog_with_options(input, origin, params, &options)
        })?;
        PyCatalog::new(py, catalog, self.call_sites.as_ref())
    }
}

impl PySpec {
    /// Parses once so that errors surface now and the schemas are known;
    /// operations parse again.
    fn checked(
        py: Python<'_>,
        source: Box<[u8]>,
        origin: String,
        library_objects: Bound<'_, PyTuple>,
        call_sites: Option<Py<PyAny>>,
    ) -> PyResult<Self> {
        let libraries: Vec<Library> = library_objects
            .iter()
            .map(|library| Ok(library.cast::<PyLibrary>()?.get().library.clone()))
            .collect::<PyResult<_>>()?;
        // The parsed spec cannot leave this thread, so it is dropped here
        // and only its schemas are kept.
        let (record, key): (Schema, Option<Schema>) = py
            .detach(|| {
                Spec::parse_with_libraries(&source, &origin, &libraries)
                    .map(|spec| (spec.schema().clone(), spec.key_schema().cloned()))
            })
            .map_err(|failure| error::failure_to_err(py, failure, None, call_sites.as_ref()))?;
        Ok(Self {
            source,
            origin,
            libraries,
            library_objects: library_objects.unbind(),
            schema: schema::schema_object(py, &record)?.unbind(),
            key_schema: key
                .map(|key| schema::schema_object(py, &key).map(Bound::unbind))
                .transpose()?,
            call_sites,
        })
    }

    /// Runs `operation` on a freshly parsed spec and the input, without the
    /// GIL.
    fn run<T: Send>(
        &self,
        py: Python<'_>,
        source: SourceArgument,
        params: Option<&Bound<'_, PyAny>>,
        origin: Option<String>,
        operation: impl FnOnce(&Spec, &[u8], &str, &Params) -> Result<T, Failure> + Send,
    ) -> PyResult<T> {
        let source = Source::new(source, origin)?;
        let params = params
            .map(params_from_mapping)
            .transpose()?
            .unwrap_or_default();
        py.detach(|| {
            let spec = Spec::parse_with_libraries(&self.source, &self.origin, &self.libraries)?;
            let (input, origin) = source.input()?;
            operation(&spec, &input, &origin, &params)
        })
        .map_err(|failure| {
            error::failure_to_err(py, failure, source.path(), self.call_sites.as_ref())
        })
    }
}

/// The `libraries` argument as a tuple of `Library` objects, in order.
fn library_tuple<'py>(
    py: Python<'py>,
    libraries: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyTuple>> {
    let Some(libraries) = libraries else {
        return Ok(PyTuple::empty(py));
    };
    let libraries = libraries
        .try_iter()
        .map_err(|_| PyTypeError::new_err("libraries must be an iterable of Library"))?
        .map(|library| {
            let library = library?;
            if library.is_instance_of::<PyLibrary>() {
                Ok(library)
            } else {
                Err(PyTypeError::new_err(format!(
                    "libraries must be Library objects, not {}",
                    type_name(&library)
                )))
            }
        })
        .collect::<PyResult<Vec<_>>>()?;
    PyTuple::new(py, libraries)
}

impl SourceText {
    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Text(text) => text.as_bytes(),
            Self::Bytes(bytes) => bytes.as_ref(),
        }
    }
}

impl Source {
    fn new(argument: SourceArgument, origin: Option<String>) -> PyResult<Self> {
        match argument {
            SourceArgument::Bytes(bytes) => Ok(Self::Bytes {
                bytes,
                origin: origin.unwrap_or_else(|| "<input>".to_owned()),
            }),
            SourceArgument::Path(path) if origin.is_none() => Ok(Self::Path(path)),
            SourceArgument::Path(_) => Err(PyTypeError::new_err(
                "origin applies only to bytes input; a path is its own origin",
            )),
        }
    }

    /// The input bytes and their origin; a path is read now and is its own
    /// origin, and a file that cannot be read fails with its path.
    fn input(&self) -> Result<(Cow<'_, [u8]>, Cow<'_, str>), Failure> {
        match self {
            Self::Bytes { bytes, origin } => Ok((Cow::Borrowed(bytes), Cow::Borrowed(origin))),
            Self::Path(path) => {
                let bytes = std::fs::read(path).map_err(|error| HostError::File {
                    path: path.clone(),
                    error,
                })?;
                Ok((Cow::Owned(bytes), path.to_string_lossy()))
            }
        }
    }

    fn path(&self) -> Option<&Path> {
        match self {
            Self::Bytes { .. } => None,
            Self::Path(path) => Some(path),
        }
    }
}

/// A selector from the `index` and `key` arguments of `read`: at most one,
/// an index a nonnegative `int` and a key an `int` or a `str`, never a
/// `bool`.
fn selector(
    index: Option<&Bound<'_, PyAny>>,
    key: Option<&Bound<'_, PyAny>>,
) -> PyResult<Option<Selector>> {
    let is_int = |value: &Bound<'_, PyAny>| {
        value.is_instance_of::<PyInt>() && !value.is_instance_of::<PyBool>()
    };
    match (index, key) {
        (None, None) => Ok(None),
        (Some(_), Some(_)) => Err(PyTypeError::new_err(
            "read takes an index or a key, not both",
        )),
        (Some(index), None) if is_int(index) => {
            let at: i64 = index.extract().map_err(|_| out_of_range("index"))?;
            u64::try_from(at)
                .map(|at| Some(Selector::Index(at)))
                .map_err(|_| PyValueError::new_err("an instance index must not be negative"))
        }
        (Some(index), None) => Err(PyTypeError::new_err(format!(
            "an instance index must be an int, not {}",
            type_name(index)
        ))),
        (None, Some(key)) if is_int(key) => {
            let value: i64 = key.extract().map_err(|_| out_of_range("key"))?;
            Ok(Some(Selector::Key(InstanceKey::Int(value))))
        }
        (None, Some(key)) => match key.cast::<PyString>() {
            Ok(text) => Ok(Some(Selector::Key(InstanceKey::String(
                text.to_str()?.to_owned(),
            )))),
            Err(_) => Err(PyTypeError::new_err(format!(
                "an instance key must be an int or a str, not {}",
                type_name(key)
            ))),
        },
    }
}

fn out_of_range(what: &str) -> PyErr {
    PyValueError::new_err(format!(
        "an instance {what} must be within the signed 64-bit range"
    ))
}

/// Parameter values are strings (Specification §9.1), so keys and values must
/// be `str`; nothing is converted with `str()`.
fn params_from_mapping(mapping: &Bound<'_, PyAny>) -> PyResult<Params> {
    let mapping = mapping
        .cast::<PyMapping>()
        .map_err(|_| PyTypeError::new_err("params must be a mapping of str to str"))?;
    let mut params = Params::new();
    for item in mapping.items()?.iter() {
        let (name, value): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item.extract()?;
        let name = name.cast::<PyString>().map_err(|_| {
            PyTypeError::new_err(format!(
                "parameter names must be str, not {}",
                type_name(&name)
            ))
        })?;
        let value = value.cast::<PyString>().map_err(|_| {
            PyTypeError::new_err(format!(
                "parameter '{name}' must be a str, not {}",
                type_name(&value)
            ))
        })?;
        params.set(name.to_str()?, value.to_str()?);
    }
    Ok(params)
}

pub fn type_name(object: &Bound<'_, PyAny>) -> String {
    object
        .get_type()
        .name()
        .map_or_else(|_| "an unknown type".to_owned(), |name| name.to_string())
}

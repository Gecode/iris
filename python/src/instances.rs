//! The whole-file results: every instance of a file, and the catalog of its
//! instances.
use crate::{data::PyData, error, schema, view::Held};
use gecode_iris::{Catalog, CatalogEntry, InstanceKey, Instances};
use pyo3::{
    IntoPyObjectExt,
    exceptions::{PyIndexError, PyRuntimeError},
    prelude::*,
    sync::PyOnceLock,
    types::{PyIterator, PyList},
};
use std::sync::Arc;

/// Every instance of an input, in input order, as `Spec.read_all` returns
/// them: a sequence of `Data`, each a complete record with the shared
/// prefix fields.
#[pyclass(name = "Instances", module = "gecode_iris", frozen, sequence)]
pub struct PyInstances(Arc<Instances>);

#[pymethods]
impl PyInstances {
    fn __len__(&self) -> usize {
        self.0.len()
    }

    /// The instance at an index, which counts from the end when negative.
    fn __getitem__<'py>(&self, py: Python<'py>, index: isize) -> PyResult<Bound<'py, PyData>> {
        let at = position(index, self.0.len(), "instance")?;
        self.instance(py, at)
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        let items = (0..self.0.len()).map(|at| self.instance(py, at));
        PyList::new(py, items.collect::<PyResult<Vec<_>>>()?)?.try_iter()
    }

    /// The record schema of each instance.
    #[getter]
    fn schema<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        schema::schema_object(py, self.0.schema())
    }

    /// The canonical JSON document of every instance, ending in a newline.
    fn to_json(&self, py: Python<'_>) -> PyResult<String> {
        let document = py.detach(|| self.0.to_json()).map_err(rendering_error)?;
        String::from_utf8(document).map_err(rendering_error)
    }

    fn __repr__(&self) -> String {
        format!("<gecode_iris.Instances: {}>", self.0.len())
    }
}

impl PyInstances {
    pub fn new(instances: Instances) -> Self {
        Self(Arc::new(instances))
    }

    /// Instance `at`, a `Data` that shares the instances.
    fn instance<'py>(&self, py: Python<'py>, at: usize) -> PyResult<Bound<'py, PyData>> {
        PyData::new(py, Held::Instance(Arc::clone(&self.0), at))
    }
}

/// The instances of an input in input order, with their keys and first
/// failed checks, as `Spec.catalog` lists them: a sequence of
/// `CatalogEntry`. It holds no instance data.
#[pyclass(name = "Catalog", module = "gecode_iris", frozen, sequence)]
pub struct PyCatalog {
    catalog: Arc<Catalog>,
    entries: Vec<Py<PyCatalogEntry>>,
}

#[pymethods]
impl PyCatalog {
    fn __len__(&self) -> usize {
        self.entries.len()
    }

    /// The entry at an index, which counts from the end when negative.
    fn __getitem__(&self, py: Python<'_>, index: isize) -> PyResult<Py<PyCatalogEntry>> {
        let at = position(index, self.entries.len(), "catalog entry")?;
        Ok(self.entries[at].clone_ref(py))
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        PyList::new(py, &self.entries)?.try_iter()
    }

    /// The canonical JSON catalog document, ending in a newline.
    fn to_json(&self) -> PyResult<String> {
        let document = self.catalog.to_json().map_err(rendering_error)?;
        String::from_utf8(document).map_err(rendering_error)
    }

    fn __repr__(&self) -> String {
        format!("<gecode_iris.Catalog: {}>", self.entries.len())
    }
}

impl PyCatalog {
    /// The entries of `catalog`, whose rejections have the call sites that
    /// `call_sites` names for a built spec.
    pub fn new(py: Python<'_>, catalog: Catalog, call_sites: Option<&Py<PyAny>>) -> PyResult<Self> {
        let catalog = Arc::new(catalog);
        let entries = (0..catalog.len())
            .map(|at| {
                let entry = PyCatalogEntry {
                    catalog: Arc::clone(&catalog),
                    at,
                    call_sites: call_sites.map(|sites| sites.clone_ref(py)),
                    rejection: PyOnceLock::new(),
                };
                Py::new(py, entry)
            })
            .collect::<PyResult<_>>()?;
        Ok(Self { catalog, entries })
    }
}

/// One instance of a `Catalog`.
#[pyclass(name = "CatalogEntry", module = "gecode_iris", frozen)]
pub struct PyCatalogEntry {
    /// The catalog that holds the entry, at `at`.
    catalog: Arc<Catalog>,
    at: usize,
    call_sites: Option<Py<PyAny>>,
    /// The error object, built when it is first asked for.
    rejection: PyOnceLock<Py<PyAny>>,
}

impl PyCatalogEntry {
    fn entry(&self) -> &CatalogEntry {
        &self.catalog.entries()[self.at]
    }
}

#[pymethods]
impl PyCatalogEntry {
    /// The zero-based index of the instance in the input.
    #[getter]
    fn index(&self) -> u64 {
        self.entry().index()
    }

    /// The instance's key, an `int` or a `str`, or `None` without a key
    /// path or when the key's optional value is absent.
    #[getter]
    fn key(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.entry()
            .key()
            .map(|key| match key {
                InstanceKey::Int(value) => value.into_py_any(py),
                InstanceKey::String(value) => value.into_py_any(py),
            })
            .transpose()
    }

    /// The instance's first failed check as a `gecode_iris.Error`, or `None`
    /// when every check held.
    #[getter]
    fn rejection(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        let Some(rejection) = self.entry().rejection() else {
            return Ok(None);
        };
        self.rejection
            .get_or_try_init(py, || {
                error::error_object(py, rejection, self.call_sites.as_ref()).map(Bound::unbind)
            })
            .map(|rejection| Some(rejection.clone_ref(py)))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let key = self.key(py)?.into_bound_py_any(py)?.repr()?.to_string();
        let code = self.entry().rejection().map(|error| error.code.as_str());
        let rejection = code.into_bound_py_any(py)?.repr()?;
        Ok(format!(
            "<gecode_iris.CatalogEntry: index={}, key={key}, rejection={rejection}>",
            self.entry().index()
        ))
    }
}

/// The position of a list index into `len` items.
fn position(index: isize, len: usize, what: &str) -> PyResult<usize> {
    let at = if index < 0 {
        len.checked_sub(index.unsigned_abs())
    } else {
        Some(index.unsigned_abs()).filter(|&at| at < len)
    };
    at.ok_or_else(|| PyIndexError::new_err(format!("{what} index {index} out of range")))
}

fn rendering_error(error: impl std::fmt::Display) -> PyErr {
    PyRuntimeError::new_err(format!("cannot render the document: {error}"))
}

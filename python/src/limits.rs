//! Opt-in resource limits of an operation: a work budget and cooperative
//! cancellation.
use gecode_iris::{CancellationToken, ReadOptions};
use pyo3::{
    exceptions::{PyTypeError, PyValueError},
    prelude::*,
    types::{PyBool, PyInt},
};

/// A token that stops the operations it is passed to, from any thread.
///
/// An operation checks the token as it works and raises `ResourceStop`
/// with the reason `"cancelled"` once it is cancelled.
#[pyclass(name = "CancellationToken", module = "gecode_iris", frozen)]
pub struct PyCancellationToken(CancellationToken);

#[pymethods]
impl PyCancellationToken {
    #[new]
    fn new() -> Self {
        Self(CancellationToken::default())
    }

    /// Cancels every operation that has the token, now and later.
    fn cancel(&self) {
        self.0.cancel();
    }

    /// Whether `cancel` has been called.
    #[getter]
    fn cancelled(&self) -> bool {
        self.0.is_cancelled()
    }

    fn __repr__(&self) -> String {
        format!(
            "<gecode_iris.CancellationToken: cancelled={}>",
            if self.0.is_cancelled() {
                "True"
            } else {
                "False"
            }
        )
    }
}

/// The options of an operation with the work budget `max_work`, a
/// nonnegative `int` that is not a `bool`, and the token `cancellation`.
pub fn read_options(
    max_work: Option<&Bound<'_, PyAny>>,
    cancellation: Option<&PyCancellationToken>,
) -> PyResult<ReadOptions> {
    let max_work = max_work
        .map(|max_work| {
            if max_work.is_instance_of::<PyBool>() || !max_work.is_instance_of::<PyInt>() {
                return Err(PyTypeError::new_err("max_work must be an int"));
            }
            max_work.extract::<u64>().map_err(|_| {
                PyValueError::new_err("max_work must be a nonnegative int within 64 bits")
            })
        })
        .transpose()?;
    let mut options = ReadOptions::default();
    options.max_work = max_work;
    options.cancellation = cancellation.map(|token| token.0.clone());
    Ok(options)
}

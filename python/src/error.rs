//! Maps reader failures to Python exceptions. Only language errors become
//! `gecode_iris.Error`; a stop at a resource limit is a
//! `gecode_iris.ResourceStop`, and other host failures use Python's built-in
//! exceptions. Neither carries an error code.
use crate::view::path_tuple;
use gecode_iris::{ContextWitness, Error, Failure, HostError, Location};
use pyo3::{
    exceptions::{PyNotImplementedError, PyOSError, PyRuntimeError},
    prelude::*,
    sync::PyOnceLock,
    types::{PyDict, PyRange, PyTuple, PyType},
};
use std::{io, ops::Range, path::Path};

/// The line a built spec's error adds after its location and context.
const CALL_SITE: &str = "\ncall site: ";
/// The line that starts the summary of an earlier rejected candidate, which
/// comes after the call site.
const EARLIER_REJECTION: &str = "\n  after an earlier error in the instance: ";

/// Converts a failure; `path` is the file being read, when there is one, and
/// `call_sites` maps the statements of a built spec to their call sites.
pub fn failure_to_err(
    py: Python<'_>,
    failure: Failure,
    path: Option<&Path>,
    call_sites: Option<&Py<PyAny>>,
) -> PyErr {
    match failure {
        Failure::Language(error) => {
            language_error(py, &error, call_sites).unwrap_or_else(|err| err)
        }
        Failure::Host(HostError::Io(error)) => io_error(py, error, path),
        Failure::Host(HostError::File { path: file, error }) => {
            io_error(py, error, Some(path.unwrap_or(&file)))
        }
        Failure::Host(error @ HostError::Cancelled) => resource_stop(py, &error, "cancelled"),
        Failure::Host(error @ HostError::ResourceLimit) => resource_stop(py, &error, "work"),
        Failure::Host(error @ HostError::Nesting(_)) => resource_stop(py, &error, "nesting"),
        Failure::Host(error @ HostError::SourceTooLarge { .. }) => {
            resource_stop(py, &error, "size")
        }
        Failure::Unsupported(feature) => PyNotImplementedError::new_err(feature.to_string()),
        other => PyRuntimeError::new_err(other.to_string()),
    }
}

/// A `gecode_iris.ResourceStop` for `error`, with its `reason`.
fn resource_stop(py: Python<'_>, error: &HostError, reason: &str) -> PyErr {
    static RESOURCE_STOP: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    RESOURCE_STOP
        .import(py, "gecode_iris._error", "ResourceStop")
        .and_then(|stop_type| stop_type.call1((error.to_string(), reason)))
        .map_or_else(|failure| failure, PyErr::from_value)
}

/// Builds `OSError(errno, strerror, filename)`, from which CPython picks the
/// subclass, such as `FileNotFoundError`.
pub fn io_error(py: Python<'_>, error: io::Error, path: Option<&Path>) -> PyErr {
    let Some(code) = error.raw_os_error() else {
        return PyOSError::new_err(error.to_string());
    };
    let filename = path.map(|path| path.as_os_str().to_owned());
    #[cfg(not(windows))]
    let arguments = (
        code,
        strerror(py, code).unwrap_or_else(|| error.to_string()),
        filename,
    );
    // On Windows the code is a Windows error, which OSError takes as `winerror`.
    #[cfg(windows)]
    let arguments = (py.None(), error.to_string(), filename, code);
    PyOSError::new_err(arguments)
}

/// Python's own text for an errno, so messages match those of `open`.
#[cfg(not(windows))]
fn strerror(py: Python<'_>, code: i32) -> Option<String> {
    py.import("os")
        .and_then(|os| os.call_method1("strerror", (code,)))
        .and_then(|text| text.extract())
        .ok()
}

fn language_error(
    py: Python<'_>,
    error: &Error,
    call_sites: Option<&Py<PyAny>>,
) -> PyResult<PyErr> {
    Ok(PyErr::from_value(error_object(py, error, call_sites)?))
}

/// The `gecode_iris.Error` for a language error, as an object rather than a
/// raised exception, as a catalog entry carries its rejection.
pub fn error_object<'py>(
    py: Python<'py>,
    error: &Error,
    call_sites: Option<&Py<PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    static ERROR_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    let error_type = ERROR_TYPE.import(py, "gecode_iris._error", "Error")?;
    // Display, the canonical error document and the conformance projection
    // all report the input location when there is one.
    let location = error.input_location().or(error.spec_location());
    let document = error
        .to_json()
        .map_err(|e| PyRuntimeError::new_err(format!("cannot render error: {e}")))?;
    let fields = PyDict::new(py);
    fields.set_item("code", error.code.as_str())?;
    fields.set_item("message", error.message())?;
    fields.set_item("line", location.and_then(|l| l.line))?;
    fields.set_item("column", location.and_then(|l| l.column))?;
    fields.set_item(
        "path",
        error.path().map(|path| path_tuple(py, path)).transpose()?,
    )?;
    let input_span = error.input_span().map(|span| span.bytes.clone());
    fields.set_item("input_span", byte_range(py, input_span)?)?;
    let spec_span = error
        .spec_span()
        .map(|span| usize::from(span.start())..usize::from(span.end()));
    fields.set_item("spec_span", byte_range(py, spec_span)?)?;
    fields.set_item("origin", location.and_then(|l| l.origin.as_deref()))?;
    fields.set_item(
        "input_location",
        python_location(py, error.input_location())?,
    )?;
    fields.set_item("spec_location", python_location(py, error.spec_location())?)?;
    fields.set_item("context", witnesses(py, error.context_witnesses())?)?;
    fields.set_item("instance", error.instance())?;
    fields.set_item("document", String::from_utf8_lossy(&document))?;
    let mut text = error.to_string();
    if let Some(site) = call_site(py, error, call_sites)? {
        // The core error shows its call site where `CallSites::locate` puts
        // it: before the summary of an earlier rejected candidate.
        let line = format!("{CALL_SITE}{}", safe_text(&site.str()?.to_cow()?));
        let at = text.find(EARLIER_REJECTION).unwrap_or(text.len());
        text.insert_str(at, &line);
        fields.set_item("call_site", site)?;
    }
    error_type.call((text,), Some(&fields))
}

/// The values around a failed check's witness, outermost first, as a
/// tuple of `gecode_iris.Witness`.
fn witnesses<'py>(py: Python<'py>, witnesses: &[ContextWitness]) -> PyResult<Bound<'py, PyTuple>> {
    static WITNESS_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    let witness_type = WITNESS_TYPE.import(py, "gecode_iris._error", "Witness")?;
    let witnesses = witnesses
        .iter()
        .map(|witness| {
            let input_span = witness.input_span.as_ref().map(|span| span.bytes.clone());
            witness_type.call1((
                path_tuple(py, &witness.path)?,
                byte_range(py, input_span)?,
                python_location(py, witness.input_location.as_ref())?,
            ))
        })
        .collect::<PyResult<Vec<_>>>()?;
    PyTuple::new(py, witnesses)
}

/// A `range` of byte offsets, or `None`.
fn byte_range(py: Python<'_>, bytes: Option<Range<usize>>) -> PyResult<Option<Bound<'_, PyRange>>> {
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let offset = |offset: usize| {
        isize::try_from(offset).map_err(|_| PyRuntimeError::new_err("byte offset exceeds isize"))
    };
    Ok(Some(PyRange::new(
        py,
        offset(bytes.start)?,
        offset(bytes.end)?,
    )?))
}

/// A `gecode_iris.Location` for `location`, or `None`.
fn python_location<'py>(
    py: Python<'py>,
    location: Option<&Location>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    static LOCATION_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    let Some(location) = location else {
        return Ok(None);
    };
    let location_type = LOCATION_TYPE.import(py, "gecode_iris._error", "Location")?;
    let fields = (location.origin.as_deref(), location.line, location.column);
    location_type.call1(fields).map(Some)
}

/// The call site of the statement an error belongs to, by the rule of
/// `CallSites::locate`: the statement that owns the error, or else the one
/// its spec span starts in.
fn call_site<'py>(
    py: Python<'py>,
    error: &Error,
    call_sites: Option<&Py<PyAny>>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let (Some(call_sites), Some(offset)) = (
        call_sites,
        error.owner().or_else(|| Some(error.spec_span()?.start())),
    ) else {
        return Ok(None);
    };
    let site = call_sites
        .bind(py)
        .call_method1("at", (u32::from(offset),))?;
    Ok((!site.is_none()).then_some(site))
}

/// Escapes control characters as the core error's text does.
fn safe_text(text: &str) -> String {
    let mut escaped = String::new();
    for character in text.chars() {
        if character.is_control() {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

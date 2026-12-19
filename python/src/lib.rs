//! The `gecode_iris._native` extension module. The `gecode_iris` package
//! re-exports its classes and functions; the Rust reader in `rust/gecode-iris`
//! does all the parsing, reading and rendering.
mod bulk;
mod cli;
mod data;
mod error;
mod instances;
mod library;
mod limits;
mod schema;
mod spec;
mod view;

use pyo3::prelude::*;

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add(
        "LANGUAGE_VERSION",
        gecode_iris::LanguageVersion::SUPPORTED.as_str(),
    )?;
    module.add_class::<spec::PySpec>()?;
    module.add_class::<library::PyLibrary>()?;
    module.add_class::<limits::PyCancellationToken>()?;
    module.add_class::<view::PyRecord>()?;
    module.add_class::<data::PyData>()?;
    module.add_class::<view::PyArray>()?;
    module.add_class::<view::PyMatrix>()?;
    module.add_class::<bulk::PyColumn>()?;
    module.add_class::<instances::PyInstances>()?;
    module.add_class::<instances::PyCatalog>()?;
    module.add_class::<instances::PyCatalogEntry>()?;
    module.add_function(wrap_pyfunction!(view::fields, module)?)?;
    module.add_function(wrap_pyfunction!(view::tag, module)?)?;
    module.add_function(wrap_pyfunction!(view::schema_of, module)?)?;
    module.add_function(wrap_pyfunction!(view::to_python, module)?)?;
    module.add_function(wrap_pyfunction!(view::narrow, module)?)?;
    module.add_function(wrap_pyfunction!(view::_handle_values, module)?)?;
    module.add_function(wrap_pyfunction!(cli::run_cli, module)?)?;
    Ok(())
}

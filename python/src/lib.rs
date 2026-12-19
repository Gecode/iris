//! The `gecode_iris._native` extension module. The `gecode_iris` package
//! re-exports its classes; the Rust reader in `rust/gecode-iris` does all the
//! parsing, reading and rendering.
mod cli;
mod data;
mod error;
mod instances;
mod spec;

use pyo3::prelude::*;

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add(
        "LANGUAGE_VERSION",
        gecode_iris::LanguageVersion::SUPPORTED.as_str(),
    )?;
    module.add_class::<spec::PySpec>()?;
    module.add_class::<data::PyData>()?;
    module.add_class::<instances::PyInstances>()?;
    module.add_class::<instances::PyCatalog>()?;
    module.add_class::<instances::PyCatalogEntry>()?;
    module.add_function(wrap_pyfunction!(cli::run_cli, module)?)?;
    Ok(())
}

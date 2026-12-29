//! The `gecode_iris.Schema` of a result schema.
use gecode_iris::record::{Field, Schema};
use pyo3::{
    prelude::*,
    sync::PyOnceLock,
    types::{IntoPyDict, PyDict, PyTuple, PyType},
};

/// The `gecode_iris.Schema` of `schema`.
///
/// The children of a schema are built before it from a stack of pending
/// schemas, so a schema of any depth converts on any thread.
pub fn schema_object<'py>(py: Python<'py>, schema: &Schema) -> PyResult<Bound<'py, PyAny>> {
    static SCHEMA_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    let schema_type = SCHEMA_TYPE.import(py, "gecode_iris._schema", "Schema")?;
    let mut pending = vec![Visit::Enter(schema)];
    let mut built: Vec<Bound<'py, PyAny>> = Vec::new();
    while let Some(visit) = pending.pop() {
        match visit {
            Visit::Enter(schema) => {
                pending.push(Visit::Build(schema));
                pending.extend(children(schema).into_iter().rev().map(Visit::Enter));
            }
            Visit::Build(schema) => {
                let children = built.split_off(built.len() - children(schema).len());
                built.push(build(schema_type, schema, children)?);
            }
        }
    }
    Ok(built.pop().expect("the root schema is built last"))
}

/// A schema whose children are still to be built, or whose children are
/// the last ones built.
enum Visit<'a> {
    Enter(&'a Schema),
    Build(&'a Schema),
}

/// The schemas a schema contains, in order: its element, its fields, or the
/// fields of each arm in turn.
fn children(schema: &Schema) -> Vec<&Schema> {
    match schema {
        Schema::Array(element) | Schema::Matrix(element) | Schema::Optional(element) => {
            vec![element]
        }
        Schema::Record(fields) => fields.iter().map(|field| &field.schema).collect(),
        Schema::Variant(arms) => arms
            .iter()
            .flat_map(|arm| arm.fields.iter().map(|field| &field.schema))
            .collect(),
        _ => Vec::new(),
    }
}

/// The `Schema` object of `schema`, whose children are already built.
fn build<'py>(
    schema_type: &Bound<'py, PyType>,
    schema: &Schema,
    children: Vec<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = schema_type.py();
    let arguments = PyDict::new(py);
    let mut children = children.into_iter();
    let kind = match schema {
        Schema::Int => "int",
        Schema::BigInt => "bigint",
        Schema::Float => "float",
        Schema::Bool => "bool",
        Schema::String => "string",
        Schema::Decimal { places } => {
            arguments.set_item("places", places)?;
            "int"
        }
        Schema::Array(_) | Schema::Matrix(_) | Schema::Optional(_) => {
            arguments.set_item("element", children.next())?;
            match schema {
                Schema::Array(_) => "array",
                Schema::Matrix(_) => "matrix",
                _ => "optional",
            }
        }
        Schema::Record(fields) => {
            arguments.set_item("fields", named(py, fields, &mut children)?)?;
            "record"
        }
        Schema::Variant(arms) => {
            let arms = arms
                .iter()
                .map(|arm| {
                    let fields = named(py, &arm.fields, &mut children)?;
                    let record = schema_type
                        .call(("record",), Some(&[("fields", fields)].into_py_dict(py)?))?;
                    PyTuple::new(py, [arm.tag.as_str().into_pyobject(py)?.into_any(), record])
                })
                .collect::<PyResult<Vec<_>>>()?;
            arguments.set_item("arms", PyTuple::new(py, arms)?)?;
            "variant"
        }
        _ => unreachable!("a schema that this crate does not know"),
    };
    schema_type.call((kind,), Some(&arguments))
}

/// The `(name, Schema)` pairs of `fields`, whose schemas are the next
/// `children`.
fn named<'py>(
    py: Python<'py>,
    fields: &[Field],
    children: &mut impl Iterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyTuple>> {
    let pairs = fields
        .iter()
        .map(|field| {
            let schema = children.next().expect("one built child per field");
            PyTuple::new(
                py,
                [field.name.as_str().into_pyobject(py)?.into_any(), schema],
            )
        })
        .collect::<PyResult<Vec<_>>>()?;
    PyTuple::new(py, pairs)
}

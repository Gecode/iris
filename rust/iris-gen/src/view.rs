//! The authoritative ordered result schema, shared with execution, and the
//! typed handles it gives.
use crate::ViewError;
use crate::program::{Cell, Value};
use gecode_iris_sema::{
    Analysis,
    prepare::{Field, Schema},
};

pub struct View<'a> {
    pub schema: &'a Schema,
}

pub fn view(analysis: &Analysis) -> Result<View<'_>, ViewError> {
    if let Some(error) = analysis.first_error() {
        return Err(error.clone().into());
    }
    Ok(View {
        schema: &analysis
            .prepared
            .as_ref()
            .expect("valid analysis has a prepared reader")
            .schema,
    })
}

/// The deepest handle with a static depth; deeper ones are dynamic.
pub const DEEPEST_STATIC: usize = 8;

/// A typed handle to one field of a successful read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandleSpec {
    /// The result path joined with `_`, as dzn names it; each language
    /// makes an identifier of it.
    pub name: String,
    /// The field names from the root record.
    pub path: Vec<String>,
    /// The value type; [`Value::Dyn`] when variant arms disagree or the
    /// depth is not static.
    pub value: Value,
    /// The arrays the path crosses, or `None` when that is not static.
    pub depth: Option<usize>,
    /// Whether a position can be absent after a successful read.
    pub maybe: bool,
}

/// One field of a record, or the fields of one name across variant arms.
struct Member<'a> {
    name: &'a str,
    /// The field's schema, or `None` when variant arms disagree about it.
    schema: Option<&'a Schema>,
    /// Whether some arm lacks the field.
    partial: bool,
}

/// The members of a record or a variant, in order of first appearance.
fn members(schema: &Schema) -> Vec<Member<'_>> {
    match schema {
        Schema::Record(fields) => fields
            .iter()
            .map(|field| Member {
                name: &field.name,
                schema: Some(&field.schema),
                partial: false,
            })
            .collect(),
        Schema::Variant(arms) => {
            let mut members: Vec<Member<'_>> = Vec::new();
            let all: Vec<&Field> = arms.iter().flat_map(|arm| &arm.fields).collect();
            for field in all {
                if members.iter().any(|member| member.name == field.name) {
                    continue;
                }
                let found: Vec<&Schema> = arms
                    .iter()
                    .filter_map(|arm| arm.fields.iter().find(|f| f.name == field.name))
                    .map(|f| &f.schema)
                    .collect();
                let agree = found.iter().all(|schema| **schema == field.schema);
                members.push(Member {
                    name: &field.name,
                    schema: agree.then_some(&field.schema),
                    partial: found.len() < arms.len(),
                });
            }
            members
        }
        _ => Vec::new(),
    }
}

/// The value type below arrays and optional wrappers, the arrays crossed
/// and whether a wrapper is optional.
fn leaf(mut schema: &Schema) -> (&Schema, Value, usize, bool) {
    let mut arrays = 0;
    let mut maybe = false;
    loop {
        match schema {
            Schema::Optional(inner) => {
                maybe = true;
                schema = inner;
            }
            Schema::Array(element) => {
                arrays += 1;
                schema = element;
            }
            _ => break,
        }
    }
    let value = match schema {
        Schema::Int | Schema::Decimal { .. } => Value::Int,
        Schema::BigInt => Value::BigInt,
        Schema::Float => Value::Float,
        Schema::Bool => Value::Bool,
        Schema::String => Value::Str,
        Schema::Matrix(cell) => Value::Matrix(match **cell {
            Schema::Float => Cell::Float,
            Schema::BigInt => Cell::BigInt,
            _ => Cell::Int,
        }),
        Schema::Record(_) | Schema::Variant(_) => Value::Record,
        Schema::Array(_) | Schema::Optional(_) => unreachable!("wrappers are stripped"),
    };
    (schema, value, arrays, maybe)
}

/// Every field of the success schema as a handle: the fields of a record in
/// order, then the fields of each of its records in the same way.
pub fn handles(schema: &Schema) -> Vec<HandleSpec> {
    let mut handles = Vec::new();
    // Records still to visit, last first: the schema, its path, the arrays
    // above it and whether it can be absent.
    let mut pending: Vec<(&Schema, Vec<String>, usize, bool)> =
        vec![(schema, Vec::new(), 0, false)];
    while let Some((record, path, arrays, maybe)) = pending.pop() {
        let mut children = Vec::new();
        for member in members(record) {
            let mut path = path.clone();
            path.push(member.name.to_owned());
            let name = path.join("_");
            let Some(schema) = member.schema else {
                handles.push(HandleSpec {
                    name,
                    path,
                    value: Value::Dyn,
                    depth: None,
                    maybe: true,
                });
                continue;
            };
            let (inner, value, own, optional) = leaf(schema);
            let depth = arrays + own;
            let maybe = maybe || member.partial || optional;
            let fixed = depth <= DEEPEST_STATIC;
            handles.push(HandleSpec {
                name,
                path: path.clone(),
                value: if fixed { value } else { Value::Dyn },
                depth: fixed.then_some(depth),
                maybe,
            });
            if value == Value::Record {
                children.push((inner, path, depth, maybe));
            }
        }
        pending.extend(children.into_iter().rev());
    }
    handles
}

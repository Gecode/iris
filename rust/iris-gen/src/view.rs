//! The authoritative ordered result schema, shared with execution, and the
//! typed handles it gives.
use crate::ViewError;
use crate::program::{Cell, Value};
use gecode_iris_sema::{
    Analysis,
    prepare::{Field, Schema},
};
use std::collections::HashMap;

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
    /// The value type; [`Value::Dyn`] when variant arms disagree about
    /// it or the depth is not static.
    pub value: Value,
    /// The arrays the path crosses, or `None` when that is not static.
    pub depth: Option<usize>,
    /// Whether a position can be absent after a successful read.
    pub maybe: bool,
    /// Whether an element of an array on the path can be absent, or something
    /// below it. A field that is only `maybe` is absent as a whole.
    pub maybe_below: bool,
    /// What the values of a [`Value::Record`] handle are.
    pub records: Option<Records>,
}

/// What the values of a record handle are, for a language that gives the
/// two different types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Records {
    Record,
    /// What a choice reads.
    Variant,
    /// A record in one arm of a choice above and a variant in another.
    Either,
}

/// The fields of one name in the records that one path reaches.
struct Member<'a> {
    name: &'a str,
    /// The field's schemas, one for each record that has the field.
    schemas: Vec<&'a Schema>,
    /// Whether some record lacks the field.
    partial: bool,
}

/// The members of the records and variant arms in `schemas`, in order of
/// first appearance. Several schemas are those of one path through different
/// arms of a variant above it.
fn members<'a>(schemas: &[&'a Schema]) -> Vec<Member<'a>> {
    let mut records: Vec<&'a [Field]> = Vec::new();
    for schema in schemas {
        match schema {
            Schema::Record(fields) => records.push(fields),
            Schema::Variant(arms) => records.extend(arms.iter().map(|arm| arm.fields.as_slice())),
            _ => {}
        }
    }
    let mut members: Vec<Member<'a>> = Vec::new();
    let mut positions: HashMap<&str, usize> = HashMap::new();
    for field in records.iter().copied().flatten() {
        let position = *positions.entry(&field.name).or_insert(members.len());
        if position == members.len() {
            members.push(Member {
                name: &field.name,
                schemas: Vec::new(),
                partial: false,
            });
        }
        members[position].schemas.push(&field.schema);
    }
    for member in &mut members {
        member.partial = member.schemas.len() < records.len();
    }
    members
}

/// What the schemas of one member agree on.
struct Shape<'a> {
    /// The schemas below arrays and optional wrappers.
    leaves: Vec<&'a Schema>,
    value: Value,
    arrays: usize,
    /// Whether one of the wrappers is optional.
    maybe: bool,
    /// Whether one of them is below an array.
    maybe_below: bool,
}

/// The shape of `schemas`, or `None` when they disagree about the value type
/// or the arrays. Records agree whatever their fields are, since a record
/// view reads the fields of the arm that was selected.
fn shape<'a>(schemas: &[&'a Schema]) -> Option<Shape<'a>> {
    let mut shape: Option<Shape<'a>> = None;
    for schema in schemas {
        let Leaf {
            schema: inner,
            value,
            arrays,
            maybe,
            maybe_below,
        } = leaf(schema);
        let Some(shape) = &mut shape else {
            shape = Some(Shape {
                leaves: vec![inner],
                value,
                arrays,
                maybe,
                maybe_below,
            });
            continue;
        };
        let agree = value == shape.value
            && arrays == shape.arrays
            && (value == Value::Record || *inner == *shape.leaves[0]);
        if !agree {
            return None;
        }
        shape.leaves.push(inner);
        shape.maybe |= maybe;
        shape.maybe_below |= maybe_below;
    }
    shape
}

/// What the record values with the schemas `leaves` are.
fn records_of(leaves: &[&Schema]) -> Records {
    let variants = leaves
        .iter()
        .filter(|leaf| matches!(leaf, Schema::Variant(_)));
    match variants.count() {
        0 => Records::Record,
        count if count == leaves.len() => Records::Variant,
        _ => Records::Either,
    }
}

/// What is below the arrays and optional wrappers of one schema.
struct Leaf<'a> {
    schema: &'a Schema,
    value: Value,
    /// The arrays crossed.
    arrays: usize,
    /// Whether a wrapper is optional.
    maybe: bool,
    /// Whether one below an array is.
    maybe_below: bool,
}

fn leaf(mut schema: &Schema) -> Leaf<'_> {
    let mut arrays = 0;
    let mut maybe = false;
    let mut maybe_below = false;
    loop {
        match schema {
            Schema::Optional(inner) => {
                maybe = true;
                maybe_below |= arrays > 0;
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
        _ => unreachable!("a schema that this crate does not know"),
    };
    Leaf {
        schema,
        value,
        arrays,
        maybe,
        maybe_below,
    }
}

/// Records that `handles` still has to visit.
struct Pending<'a> {
    schemas: Vec<&'a Schema>,
    path: Vec<String>,
    /// The arrays above them.
    arrays: usize,
    /// Whether they can be absent.
    maybe: bool,
    /// Whether they can be absent below one of the arrays.
    maybe_below: bool,
}

/// Every field of the success schema as a handle: the fields of a record in
/// order, then the fields of each of its records in the same way. Records
/// that one path reaches through different arms of a variant are merged.
pub fn handles(schema: &Schema) -> Vec<HandleSpec> {
    let mut handles = Vec::new();
    // Records still to visit, last first.
    let mut pending = vec![Pending {
        schemas: vec![schema],
        path: Vec::new(),
        arrays: 0,
        maybe: false,
        maybe_below: false,
    }];
    while let Some(records) = pending.pop() {
        let mut children = Vec::new();
        for member in members(&records.schemas) {
            let mut path = records.path.clone();
            path.push(member.name.to_owned());
            let name = path.join("_");
            let Some(shape) = shape(&member.schemas) else {
                handles.push(HandleSpec {
                    name,
                    path,
                    value: Value::Dyn,
                    depth: None,
                    maybe: true,
                    maybe_below: true,
                    records: None,
                });
                continue;
            };
            let depth = records.arrays + shape.arrays;
            let absent = member.partial || shape.maybe;
            let maybe = records.maybe || absent;
            let maybe_below =
                records.maybe_below || shape.maybe_below || (records.arrays > 0 && absent);
            let fixed = depth <= DEEPEST_STATIC;
            handles.push(HandleSpec {
                name,
                path: path.clone(),
                value: if fixed { shape.value } else { Value::Dyn },
                depth: fixed.then_some(depth),
                maybe,
                maybe_below,
                records: (fixed && shape.value == Value::Record).then(|| records_of(&shape.leaves)),
            });
            if shape.value == Value::Record {
                children.push(Pending {
                    schemas: shape.leaves,
                    path,
                    arrays: depth,
                    maybe,
                    maybe_below,
                });
            }
        }
        pending.extend(children.into_iter().rev());
    }
    handles
}

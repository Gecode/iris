//! JSON of read data, written from the columns as it goes: no tree of the
//! document is built. Object members are in the order of their names.
use crate::record::{Column, Field, RecordRef, Rows, Schema};
use serde::ser::{Serialize, SerializeMap, SerializeStruct, Serializer};

/// How a JSON document writes values whose plain and canonical forms
/// differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Encoding {
    /// Matrices as their rows.
    Plain,
    /// Matrices with their shape, which survives zero rows.
    Canonical,
}
/// The order in which the fields of a schema's records are written, found
/// once for all the values of a document.
pub(crate) enum Order {
    /// No record.
    None,
    /// The elements of an array or the value of an optional.
    Element(Box<Order>),
    /// The members of a record.
    Record(Vec<Member>),
    /// The members of each arm of a variant.
    Variant(Vec<Vec<Member>>),
}
/// The position of a field in its record, and the order within its value.
pub(crate) struct Member {
    position: usize,
    order: Order,
}
impl Order {
    pub(crate) fn new(schema: &Schema) -> Self {
        match schema {
            Schema::Array(element) | Schema::Optional(element) => match Self::new(element) {
                Self::None => Self::None,
                order => Self::Element(Box::new(order)),
            },
            Schema::Record(fields) => Self::Record(members(fields)),
            Schema::Variant(arms) => {
                Self::Variant(arms.iter().map(|arm| members(&arm.fields)).collect())
            }
            _ => Self::None,
        }
    }
    fn element(&self) -> &Self {
        match self {
            Self::Element(order) => order,
            _ => &Self::None,
        }
    }
}
fn members(fields: &[Field]) -> Vec<Member> {
    let mut members: Vec<_> = fields
        .iter()
        .enumerate()
        .map(|(position, field)| Member {
            position,
            order: Order::new(&field.schema),
        })
        .collect();
    members.sort_by_key(|member| &fields[member.position].name);
    members
}
/// A value of a document, written in the `order` of its schema.
pub(crate) struct Rendered<'a> {
    pub(crate) value: RecordRef<'a>,
    pub(crate) order: &'a Order,
    pub(crate) encoding: Encoding,
}
impl Rendered<'_> {
    fn object<S: Serializer>(
        &self,
        serializer: S,
        tag: Option<&str>,
        members: &[Member],
    ) -> Result<S::Ok, S::Error> {
        let (fields, columns, row) = self.value.members().expect("a record schema");
        let mut object = serializer.serialize_map(None)?;
        // No name of a field sorts before `$tag`.
        if let Some(tag) = tag {
            object.serialize_entry("$tag", tag)?;
        }
        for Member { position, order } in members {
            let field = &fields[*position];
            let value = self.value.at(&field.schema, columns[*position], row);
            // An absent field has no member.
            if let Some(value) = value.present() {
                let order = match field.schema {
                    Schema::Optional(_) => order.element(),
                    _ => order,
                };
                object.serialize_entry(
                    &field.name,
                    &Rendered {
                        value,
                        order,
                        encoding: self.encoding,
                    },
                )?;
            }
        }
        object.end()
    }
}
impl Serialize for Rendered<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self {
            value,
            order,
            encoding,
        } = *self;
        let row = value.row();
        match (value.schema(), value.column(), order) {
            (Schema::Int | Schema::Decimal { .. }, Column::Int(v), _) => {
                serializer.serialize_i64(v[row])
            }
            (Schema::BigInt, Column::BigInt(v), _) => serializer.serialize_str(v[row].as_str()),
            (Schema::Float, Column::Float(v), _) => serializer.serialize_f64(v[row]),
            (Schema::Bool, Column::Bool(v), _) => serializer.serialize_bool(v[row]),
            (Schema::String, Column::String(v), _) => serializer.serialize_str(&v[row]),
            (Schema::Record(_), _, Order::Record(members)) => {
                self.object(serializer, None, members)
            }
            (Schema::Variant(_), _, Order::Variant(arms)) => {
                let (arm, index) = value.selected_arm().expect("a variant schema");
                self.object(serializer, Some(&arm.tag), &arms[index])
            }
            (Schema::Optional(_), ..) => match value.optional().expect("an optional schema") {
                Some(value) => Self {
                    value,
                    order: order.element(),
                    encoding,
                }
                .serialize(serializer),
                None => serializer.serialize_unit(),
            },
            (Schema::Array(_), ..) => {
                let elements = Rows::one(value).elements().expect("an array schema");
                if let Some(ints) = elements.ints() {
                    return serializer.collect_seq(ints);
                }
                serializer.collect_seq(elements.iter().map(|value| Self {
                    value,
                    order: order.element(),
                    encoding,
                }))
            }
            (Schema::Matrix(element), ..) => match **element {
                Schema::Float => matrix(
                    value.as_float_matrix().expect("a float matrix"),
                    |cell| *cell,
                    encoding,
                    serializer,
                ),
                Schema::BigInt => matrix(
                    value.as_bigint_matrix().expect("a bigint matrix"),
                    |cell| cell.as_str(),
                    encoding,
                    serializer,
                ),
                _ => matrix(
                    value.as_int_matrix().expect("an int matrix"),
                    |cell| *cell,
                    encoding,
                    serializer,
                ),
            },
            _ => unreachable!("column storage is constructed from its schema"),
        }
    }
}
/// Write `matrix`, with `cell` what each cell is written as: its rows, and
/// its shape in canonical JSON.
fn matrix<'a, T, C: Serialize, S: Serializer>(
    matrix: crate::record::Matrix<'a, T>,
    cell: impl Fn(&'a T) -> C + Copy,
    encoding: Encoding,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let rows = Sequence(|| {
        matrix
            .rows()
            .map(move |row| Sequence(move || row.iter().map(cell)))
    });
    match encoding {
        Encoding::Plain => rows.serialize(serializer),
        Encoding::Canonical => {
            let mut object = serializer.serialize_struct("Matrix", 2)?;
            object.serialize_field("rows", &rows)?;
            object.serialize_field("shape", &matrix.shape())?;
            object.end()
        }
    }
}
/// The array of the items of the iterator that `0` returns.
pub(crate) struct Sequence<F>(pub(crate) F);
impl<I, F> Serialize for Sequence<F>
where
    I: Iterator<Item: Serialize>,
    F: Fn() -> I,
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq((self.0)())
    }
}
/// The document of `data`, whose schema has the JSON `schema`.
#[derive(serde::Serialize)]
pub(crate) struct Document<D> {
    pub(crate) data: D,
    pub(crate) iris: &'static str,
    pub(crate) schema: serde_json::Value,
}

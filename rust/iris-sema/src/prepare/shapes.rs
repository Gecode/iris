//! The schemas of paths: each step below a schema resolves once, so that
//! many paths through one large record or variant share their schemas and
//! neither copy nor scan it.
use super::{Layer, Member, Schema};
use std::{collections::HashMap, sync::Arc};

/// The steps resolved below each schema.
#[derive(Default)]
pub(super) struct Shapes(HashMap<usize, Shape>);
/// The names and the resolved steps of one schema.
struct Shape {
    /// The schema, whose address is its key while it is kept here.
    schema: Arc<Schema>,
    names: Names,
    /// The selection of each name in each arm, or in all of them.
    selections: HashMap<(Option<usize>, String), Selection>,
    element: Option<Arc<Schema>>,
    flattened: Option<(Layer, Arc<Schema>)>,
}
/// The names of the record or variant that a schema projects to.
enum Names {
    /// The slot of each field.
    Record(HashMap<String, usize>),
    Variant {
        /// The arm of each tag.
        tags: HashMap<String, usize>,
        /// The arms that have each field, with its slot there.
        members: HashMap<String, Vec<(usize, usize)>>,
    },
    None,
}
/// How a field expression selects its value, and the value's schema.
#[derive(Clone)]
pub(super) struct Selection {
    pub selector: Selector,
    pub schema: Arc<Schema>,
}
#[derive(Clone)]
pub(super) enum Selector {
    /// A slot of a record.
    Field(usize),
    /// A member of the arms of a variant.
    Member(Arc<Member>),
}
/// Why a name selects no field.
#[derive(Clone, Copy)]
pub(super) enum SelectionError {
    UnknownField,
    NoRecord,
    NoArm,
    Disagree,
}
impl Names {
    fn of(schema: &Schema) -> Self {
        match schema {
            Schema::Array(inner) | Schema::Optional(inner) => Self::of(inner),
            Schema::Record(fields) => {
                Self::Record(fields.iter().map(|f| f.name.clone()).zip(0..).collect())
            }
            Schema::Variant(arms) => {
                let mut members: HashMap<_, Vec<_>> = HashMap::new();
                for (index, arm) in arms.iter().enumerate() {
                    for (slot, field) in arm.fields.iter().enumerate() {
                        let arms = members.entry(field.name.clone()).or_default();
                        arms.push((index, slot));
                    }
                }
                Self::Variant {
                    tags: arms.iter().map(|arm| arm.tag.clone()).zip(0..).collect(),
                    members,
                }
            }
            _ => Self::None,
        }
    }
}
impl Shapes {
    fn shape(&mut self, schema: &Arc<Schema>) -> &mut Shape {
        self.0
            .entry(Arc::as_ptr(schema).addr())
            .or_insert_with(|| Shape {
                names: Names::of(schema),
                schema: schema.clone(),
                selections: HashMap::new(),
                element: None,
                flattened: None,
            })
    }
    /// The arm of the variant `schema`, possibly optional, with `tag`.
    pub fn arm(&mut self, schema: &Arc<Schema>, tag: &str) -> Option<usize> {
        match &self.shape(schema).names {
            Names::Variant { tags, .. } => tags.get(tag).copied(),
            _ => None,
        }
    }
    /// The schema of an element of `schema`, possibly optional: of an array,
    /// or a row of a matrix, which is an array of its cells.
    pub fn element(&mut self, schema: &Arc<Schema>) -> Option<Arc<Schema>> {
        let shape = self.shape(schema);
        if shape.element.is_none() {
            shape.element = match shape.schema.required() {
                Schema::Array(element) => Some(Arc::new((**element).clone())),
                Schema::Matrix(cell) => Some(Arc::new(Schema::Array(cell.clone()))),
                _ => None,
            };
        }
        shape.element.clone()
    }
    /// The layer that `flatten` drops from `schema`, possibly optional, and
    /// the schema without it. A matrix is an array of its rows.
    pub fn flattened(&mut self, schema: &Arc<Schema>) -> Option<(Layer, Arc<Schema>)> {
        let shape = self.shape(schema);
        if shape.flattened.is_none() {
            let (layer, inner) = match shape.schema.required() {
                Schema::Array(element) => match &**element {
                    Schema::Optional(inner) => (Layer::Optional, inner),
                    Schema::Array(inner) => (Layer::Array, inner),
                    _ => return None,
                },
                Schema::Matrix(cell) => (Layer::Array, cell),
                _ => return None,
            };
            shape.flattened = Some((layer, Arc::new(Schema::Array(inner.clone()))));
        }
        shape.flattened.clone()
    }
    /// The field `name` of values of `schema`, projected through arrays, or
    /// the member of a variant. A variant with the `known` tag has that arm
    /// alone.
    pub fn select(
        &mut self,
        schema: &Arc<Schema>,
        name: &str,
        known: Option<&str>,
    ) -> Result<Selection, SelectionError> {
        let known = known.and_then(|tag| self.arm(schema, tag));
        let shape = self.shape(schema);
        let key = (known, name.to_owned());
        if let Some(selection) = shape.selections.get(&key) {
            return Ok(selection.clone());
        }
        let (selector, selected) = shape.names.select(&shape.schema, name, known)?;
        let selection = Selection {
            selector,
            schema: Arc::new(selected),
        };
        shape.selections.insert(key, selection.clone());
        Ok(selection)
    }
}
impl Names {
    fn select(
        &self,
        schema: &Schema,
        name: &str,
        known: Option<usize>,
    ) -> Result<(Selector, Schema), SelectionError> {
        match (schema, self) {
            (Schema::Record(fields), Self::Record(slots)) => {
                let slot = *slots.get(name).ok_or(SelectionError::UnknownField)?;
                Ok((Selector::Field(slot), fields[slot].schema.clone()))
            }
            (Schema::Array(element), _) => {
                let (selector, schema) = self.select(element, name, None)?;
                Ok((selector, Schema::Array(Box::new(schema))))
            }
            (Schema::Optional(inner), _) => {
                let (selector, schema) = self.select(inner, name, known)?;
                Ok((selector, schema.optional()))
            }
            (Schema::Variant(arms), Self::Variant { members, .. }) => {
                let slots = members.get(name).map_or(&[][..], Vec::as_slice);
                let slots = match known {
                    // The arms ascend.
                    Some(arm) => match slots.binary_search_by_key(&arm, |(arm, _)| *arm) {
                        Ok(at) => &slots[at..=at],
                        Err(_) => &[],
                    },
                    None => slots,
                };
                // The member is required when every arm has it required, and
                // optional otherwise. Its arms must agree on its underlying
                // schema.
                let mut schemas = slots
                    .iter()
                    .map(|(arm, slot)| &arms[*arm].fields[*slot].schema);
                let first = schemas.next().ok_or(SelectionError::NoArm)?;
                let mut required = !matches!(first, Schema::Optional(_))
                    && (known.is_some() || slots.len() == arms.len());
                for schema in schemas {
                    if schema.required() != first.required() {
                        return Err(SelectionError::Disagree);
                    }
                    required &= !matches!(schema, Schema::Optional(_));
                }
                let schema = first.required().clone();
                let member = Member {
                    name: name.into(),
                    slots: slots.to_vec(),
                };
                Ok((
                    Selector::Member(Arc::new(member)),
                    if required { schema } else { schema.optional() },
                ))
            }
            _ => Err(SelectionError::NoRecord),
        }
    }
}
